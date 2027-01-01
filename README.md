# Ets2 Save Edit Tool

Open-source 3D save editor for **Euro Truck Simulator 2** built with **Flutter (Windows Desktop)** and **Rust (`wgpu` / DirectX 12)**.

> **Status:** Phase 5.5 — Service-bay studio lighting & anthracite backdrop, PMD v4 wheel variant & `.add.env` opacity fixes, high-detail interactive `Interior` cabin mode (10 interior slot pins), 2D in-game `.dds` catalog part icons (LRU cached), and clean catalog names (`scripts/build_release.ps1`).

## Goals

- Browse and edit ETS2 `game.sii` truck and trailer configurations with an interactive real-time 3D preview.
- Read game assets strictly from the user's own local ETS2 installation (no SCS Software assets are ever distributed in this repository).
- Keep memory usage minimal with native Rust rendering, zero-copy DX12/D3D11 GPU texture sharing, and no WebView/Chromium overhead.
- Protect saves with Steam Cloud detection, lossless SII editing, and automatic backups before every write.

## Repository Structure

```text
.
├── app/                     # Flutter Windows Desktop frontend (flutter_bloc / Cubit)
│   └── lib/
│       ├── bridge/          # flutter_rust_bridge v2 generated bindings
│       ├── core/            # Constants and theme
│       └── features/        # Feature modules (cubit, data, presentation)
├── rust/                    # Modular Rust workspace
│   └── crates/
│       ├── bridge_api/      # flutter_rust_bridge v2 + irondash_texture FFI crate
│       ├── renderer_wgpu/   # wgpu (DX12) 3D renderer, hierarchical assembly, eut2.truckpaint WGSL & camera
│       ├── scs_archive/     # HashFS v1/v2 (GDeflate/DDS) + ZIP reader & SQLite catalog indexer
│       ├── scs_model/       # Native PMD/PMG/MAT/TOBJ/DDS BCn parser & memory-budgeted LRU cache
│       └── sii_codec/       # ScsC/BSII/3nK SII codec, lossless AST & backup manager
└── .github/workflows/       # CI pipeline (cargo test, flutter analyze, flutter test)
```

## Installation (For Users)

> **No Flutter, Rust, or Visual Studio installation is required to use this app.**

1. Download the latest Windows release archive/installer from the **GitHub Releases** page (available once the first user-facing release is published).
2. Extract and run `ets2_save_editor.exe`.
3. Requirements: **Windows 10/11 (64-bit)** with a **DirectX 12**-capable GPU and a local **Euro Truck Simulator 2** installation.

## Building from Source (For Developers)

The tools below are **only needed if you want to compile from source or contribute**:

- **Flutter** stable (3.44.x or newer) with Windows desktop support enabled
- **Rust** stable (`x86_64-pc-windows-msvc`, 1.101.x or newer)
- **Visual Studio Build Tools 2022** with the **Desktop development with C++** workload and Windows 10/11 SDK
- **`flutter_rust_bridge_codegen`** v2 (only required when regenerating FFI bindings)

### Rust Backend

```powershell
cd rust
cargo test --workspace
cargo build -p bridge_api --release
```

### Flutter Frontend

```powershell
cd app
flutter pub get
flutter analyze
flutter test
flutter run -d windows
```

### Regenerate `flutter_rust_bridge` Bindings

```powershell
flutter_rust_bridge_codegen generate
```

## Copyright & Assets Notice

This repository contains **no** Euro Truck Simulator 2 game files, `.scs` archives, models, textures, or personal save files. Users must supply their own legal copy of ETS2 for features that read local game data.

## License

Licensed under the [GNU General Public License v3.0](LICENSE).
