//! Windows DXGI shared-handle external texture registration for Flutter.
//!
//! `irondash_texture 0.5.0` defines `BoxedTextureDescriptor<DxgiSharedHandle>` and
//! `TextureInfoProvider`, but omits the `PlatformTextureWithProvider` trait impl on
//! Windows. This module uses `irondash_engine_context` to obtain the active
//! `FlutterDesktopTextureRegistrarRef` and registers the DXGI shared handle directly
//! against `flutter_windows.dll`.

#[cfg(windows)]
mod imp {
    use std::ffi::{c_char, c_void};
    use std::mem::ManuallyDrop;
    use std::sync::{Arc, Mutex, OnceLock};

    use irondash_engine_context::EngineContext;
    use irondash_texture::PixelFormat;
    use thiserror::Error;

    const FLUTTER_DESKTOP_TEXTURE_TYPE_GPU_SURFACE: u32 = 1;
    const FLUTTER_DESKTOP_GPU_SURFACE_TYPE_DXGI_SHARED_HANDLE: u32 = 1;
    const FLUTTER_DESKTOP_PIXEL_FORMAT_RGBA8888: u32 = 1;
    const FLUTTER_DESKTOP_PIXEL_FORMAT_BGRA8888: u32 = 2;

    #[repr(C)]
    struct FlutterDesktopGpuSurfaceDescriptor {
        struct_size: usize,
        handle: *mut c_void,
        width: usize,
        height: usize,
        visible_width: usize,
        visible_height: usize,
        format: u32,
        release_callback: Option<unsafe extern "C" fn(release_context: *mut c_void)>,
        release_context: *mut c_void,
    }

    type GpuSurfaceCallback = Option<
        unsafe extern "C" fn(
            width: usize,
            height: usize,
            user_data: *mut c_void,
        ) -> *const FlutterDesktopGpuSurfaceDescriptor,
    >;

    #[repr(C)]
    struct FlutterDesktopGpuSurfaceTextureConfig {
        struct_size: usize,
        type_: u32,
        callback: GpuSurfaceCallback,
        user_data: *mut c_void,
    }

    #[repr(C)]
    union TextureInfoUnion {
        gpu_surface_config: std::mem::ManuallyDrop<FlutterDesktopGpuSurfaceTextureConfig>,
        _pixel_buffer_padding: [*mut c_void; 2],
    }

    #[repr(C)]
    struct FlutterDesktopTextureInfo {
        type_: u32,
        config: TextureInfoUnion,
    }

    type RegisterExternalTextureFn =
        unsafe extern "C" fn(*mut c_void, *const FlutterDesktopTextureInfo) -> i64;
    type UnregisterExternalTextureFn =
        unsafe extern "C" fn(*mut c_void, i64, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
    type MarkFrameAvailableFn = unsafe extern "C" fn(*mut c_void, i64) -> bool;

    struct FlutterTextureFunctions {
        register: RegisterExternalTextureFn,
        unregister: UnregisterExternalTextureFn,
        mark_frame_available: MarkFrameAvailableFn,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(lp_module_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
    }

    static FUNCTIONS: OnceLock<Result<FlutterTextureFunctions, TextureError>> = OnceLock::new();

    #[derive(Debug, Error)]
    pub enum TextureError {
        #[error("engine context error: {0}")]
        EngineContext(#[from] irondash_engine_context::Error),

        #[error("flutter_windows.dll is not loaded")]
        ModuleNotFound,

        #[error("missing Flutter texture registrar symbol: {0}")]
        MissingSymbol(&'static str),

        #[error("Flutter failed to register external texture")]
        RegistrationFailed,
    }

    #[derive(Debug, Clone, Copy)]
    struct SurfaceSnapshot {
        handle: *mut c_void,
        width: usize,
        height: usize,
        format: u32,
    }

    // SAFETY: The raw DXGI handle is valid for the lifetime of the owning renderer
    // and only read by Flutter's rasterizer under the mutex below.
    unsafe impl Send for SurfaceSnapshot {}
    unsafe impl Sync for SurfaceSnapshot {}

    struct SharedState {
        snapshot: SurfaceSnapshot,
    }

    struct DescriptorHolder {
        descriptor: FlutterDesktopGpuSurfaceDescriptor,
    }

    /// Registered zero-copy DXGI shared texture owned by the bridge.
    pub struct DxgiFlutterTexture {
        engine_handle: i64,
        texture_id: i64,
        state: Arc<Mutex<SharedState>>,
        state_raw: *const Mutex<SharedState>,
    }

    // SAFETY: Mutation is serialized via the bridge mutex; Flutter callbacks read
    // the internal `Arc<Mutex<SharedState>>`.
    unsafe impl Send for DxgiFlutterTexture {}
    unsafe impl Sync for DxgiFlutterTexture {}

    impl DxgiFlutterTexture {
        /// Registers a new DXGI shared handle texture with the given Flutter engine.
        pub fn new(
            engine_handle: i64,
            handle: *mut c_void,
            width: u32,
            height: u32,
            pixel_format: PixelFormat,
        ) -> Result<Self, TextureError> {
            let functions = load_functions()?;
            let registrar = EngineContext::get()?.get_texture_registry(engine_handle)?;

            let format = match pixel_format {
                PixelFormat::BGRA => FLUTTER_DESKTOP_PIXEL_FORMAT_BGRA8888,
                PixelFormat::RGBA => FLUTTER_DESKTOP_PIXEL_FORMAT_RGBA8888,
            };

            let state = Arc::new(Mutex::new(SharedState {
                snapshot: SurfaceSnapshot {
                    handle,
                    width: width as usize,
                    height: height as usize,
                    format,
                },
            }));
            let state_raw = Arc::into_raw(state.clone());

            let info = FlutterDesktopTextureInfo {
                type_: FLUTTER_DESKTOP_TEXTURE_TYPE_GPU_SURFACE,
                config: TextureInfoUnion {
                    gpu_surface_config: ManuallyDrop::new(FlutterDesktopGpuSurfaceTextureConfig {
                        struct_size: std::mem::size_of::<FlutterDesktopGpuSurfaceTextureConfig>(),
                        type_: FLUTTER_DESKTOP_GPU_SURFACE_TYPE_DXGI_SHARED_HANDLE,
                        callback: Some(dxgi_surface_callback),
                        user_data: state_raw as *mut c_void,
                    }),
                },
            };

            // SAFETY: `registrar` is obtained from the live Flutter engine context.
            let texture_id = unsafe { (functions.register)(registrar as *mut c_void, &info) };
            if texture_id < 0 {
                // SAFETY: Reclaim the extra reference since registration failed.
                unsafe { drop(Arc::from_raw(state_raw)) };
                return Err(TextureError::RegistrationFailed);
            }

            Ok(Self {
                engine_handle,
                texture_id,
                state,
                state_raw,
            })
        }

        /// Returns the Flutter texture ID to pass to `Texture(textureId: ...)`.
        pub fn id(&self) -> i64 {
            self.texture_id
        }

        /// Updates the active DXGI shared handle and dimensions after a resize.
        pub fn update_handle(&self, handle: *mut c_void, width: u32, height: u32) {
            if let Ok(mut guard) = self.state.lock() {
                guard.snapshot.handle = handle;
                guard.snapshot.width = width as usize;
                guard.snapshot.height = height as usize;
            }
        }

        /// Notifies Flutter's compositor that a new GPU frame is ready.
        pub fn mark_frame_available(&self) -> Result<(), TextureError> {
            let functions = load_functions()?;
            let registrar = EngineContext::get()?.get_texture_registry(self.engine_handle)?;
            // SAFETY: `registrar` and `texture_id` are valid until `Drop`.
            unsafe {
                (functions.mark_frame_available)(registrar as *mut c_void, self.texture_id);
            }
            Ok(())
        }
    }

    impl Drop for DxgiFlutterTexture {
        fn drop(&mut self) {
            let Ok(functions) = load_functions() else {
                return;
            };
            let Ok(context) = EngineContext::get() else {
                return;
            };
            let Ok(registrar) = context.get_texture_registry(self.engine_handle) else {
                return;
            };
            // SAFETY: Flutter invokes `release_state` after unregistering the texture.
            unsafe {
                (functions.unregister)(
                    registrar as *mut c_void,
                    self.texture_id,
                    Some(release_state),
                    self.state_raw as *mut c_void,
                );
            }
        }
    }

    unsafe extern "C" fn release_state(user_data: *mut c_void) {
        if !user_data.is_null() {
            // SAFETY: Matches `Arc::into_raw` performed in `DxgiFlutterTexture::new`.
            unsafe { drop(Arc::from_raw(user_data as *const Mutex<SharedState>)) };
        }
    }

    unsafe extern "C" fn release_descriptor(release_context: *mut c_void) {
        if !release_context.is_null() {
            // SAFETY: Matches `Box::into_raw` performed in `dxgi_surface_callback`.
            unsafe { drop(Box::from_raw(release_context as *mut DescriptorHolder)) };
        }
    }

    unsafe extern "C" fn dxgi_surface_callback(
        _width: usize,
        _height: usize,
        user_data: *mut c_void,
    ) -> *const FlutterDesktopGpuSurfaceDescriptor {
        if user_data.is_null() {
            return std::ptr::null();
        }
        // SAFETY: `user_data` stays valid until Flutter calls `release_state`.
        let state = ManuallyDrop::new(unsafe {
            Arc::from_raw(user_data as *const Mutex<SharedState>)
        });
        let Ok(guard) = state.lock() else {
            return std::ptr::null();
        };
        let snapshot = guard.snapshot;
        if snapshot.handle.is_null() {
            return std::ptr::null();
        }

        let holder = Box::new(DescriptorHolder {
            descriptor: FlutterDesktopGpuSurfaceDescriptor {
                struct_size: std::mem::size_of::<FlutterDesktopGpuSurfaceDescriptor>(),
                handle: snapshot.handle,
                width: snapshot.width,
                height: snapshot.height,
                visible_width: snapshot.width,
                visible_height: snapshot.height,
                format: snapshot.format,
                release_callback: Some(release_descriptor),
                release_context: std::ptr::null_mut(),
            },
        });
        let raw = Box::into_raw(holder);
        // SAFETY: `raw` was just allocated and is non-null.
        unsafe {
            (*raw).descriptor.release_context = raw as *mut c_void;
            &(*raw).descriptor as *const FlutterDesktopGpuSurfaceDescriptor
        }
    }

    fn load_functions() -> Result<&'static FlutterTextureFunctions, TextureError> {
        let result = FUNCTIONS.get_or_init(|| unsafe {
            let module = GetModuleHandleA(c"flutter_windows.dll".as_ptr());
            if module.is_null() {
                return Err(TextureError::ModuleNotFound);
            }

            let register_ptr = GetProcAddress(
                module,
                c"FlutterDesktopTextureRegistrarRegisterExternalTexture".as_ptr(),
            );
            if register_ptr.is_null() {
                return Err(TextureError::MissingSymbol(
                    "FlutterDesktopTextureRegistrarRegisterExternalTexture",
                ));
            }

            let unregister_ptr = GetProcAddress(
                module,
                c"FlutterDesktopTextureRegistrarUnregisterExternalTexture".as_ptr(),
            );
            if unregister_ptr.is_null() {
                return Err(TextureError::MissingSymbol(
                    "FlutterDesktopTextureRegistrarUnregisterExternalTexture",
                ));
            }

            let mark_ptr = GetProcAddress(
                module,
                c"FlutterDesktopTextureRegistrarMarkExternalTextureFrameAvailable".as_ptr(),
            );
            if mark_ptr.is_null() {
                return Err(TextureError::MissingSymbol(
                    "FlutterDesktopTextureRegistrarMarkExternalTextureFrameAvailable",
                ));
            }

            Ok(FlutterTextureFunctions {
                register: std::mem::transmute::<*mut c_void, RegisterExternalTextureFn>(
                    register_ptr,
                ),
                unregister: std::mem::transmute::<*mut c_void, UnregisterExternalTextureFn>(
                    unregister_ptr,
                ),
                mark_frame_available: std::mem::transmute::<*mut c_void, MarkFrameAvailableFn>(
                    mark_ptr,
                ),
            })
        });

        match result {
            Ok(fns) => Ok(fns),
            Err(TextureError::ModuleNotFound) => Err(TextureError::ModuleNotFound),
            Err(TextureError::MissingSymbol(sym)) => Err(TextureError::MissingSymbol(sym)),
            Err(TextureError::RegistrationFailed) => Err(TextureError::RegistrationFailed),
            Err(TextureError::EngineContext(_)) => Err(TextureError::RegistrationFailed),
        }
    }
}

#[cfg(windows)]
pub use imp::DxgiFlutterTexture;
