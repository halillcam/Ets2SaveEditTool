//! Native Rust reader for SCS HashFS v1, HashFS v2 (ETS2 1.50+), and ZIP archives.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;
use zip::ZipArchive;

use crate::cityhash::{hash_scs_path, normalize_scs_path};
use crate::error::ArchiveError;
use crate::gdeflate::decompress_gdeflate;
use crate::steam::Ets2Installation;

/// Identifies the container format of a mounted `.scs` or `.zip` archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashFsVersion {
    V1,
    V2,
    Zip,
}

impl HashFsVersion {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "hashfs_v1",
            Self::V2 => "hashfs_v2",
            Self::Zip => "zip",
        }
    }
}

/// Directory listing extracted from a single archive mount.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirListing {
    pub subdirs: Vec<String>,
    pub files: Vec<String>,
}

/// Open SCS archive reader supporting HashFS v1, HashFS v2, and ZIP.
pub struct ScsArchive {
    name: String,
    path: PathBuf,
    kind: ArchiveInner,
}

enum ArchiveInner {
    HashFsV1(HashFsV1Reader),
    HashFsV2(HashFsV2Reader),
    Zip(ZipReader),
}

impl ScsArchive {
    /// Opens an `.scs` or `.zip` archive and detects its container format from magic bytes.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ArchiveError> {
        let path = path.as_ref().to_path_buf();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());

        let mut file = File::open(&path).map_err(|source| ArchiveError::Io {
            path: path.clone(),
            source,
        })?;
        let mut magic = [0u8; 6];
        let read_len = file.read(&mut magic).map_err(|source| ArchiveError::Io {
            path: path.clone(),
            source,
        })?;
        if read_len < 4 {
            return Err(ArchiveError::InvalidArchive {
                path,
                reason: "file shorter than 4 bytes".to_owned(),
            });
        }

        if &magic[0..4] == b"SCS#" {
            if read_len < 6 {
                return Err(ArchiveError::InvalidArchive {
                    path,
                    reason: "truncated SCS# header".to_owned(),
                });
            }
            let version = u16::from_le_bytes([magic[4], magic[5]]);
            let kind = match version {
                1 => ArchiveInner::HashFsV1(HashFsV1Reader::open(file, &path)?),
                2 => ArchiveInner::HashFsV2(HashFsV2Reader::open(file, &path)?),
                other => {
                    return Err(ArchiveError::UnsupportedHashFsVersion {
                        path,
                        version: other,
                    });
                }
            };
            Ok(Self { name, path, kind })
        } else if magic[0] == b'P' && magic[1] == b'K' {
            file.seek(SeekFrom::Start(0))
                .map_err(|source| ArchiveError::Io {
                    path: path.clone(),
                    source,
                })?;
            Ok(Self {
                name,
                path: path.clone(),
                kind: ArchiveInner::Zip(ZipReader::open(file, &path)?),
            })
        } else {
            Err(ArchiveError::InvalidArchive {
                path,
                reason: format!(
                    "unknown archive magic {:02X} {:02X} {:02X} {:02X}",
                    magic[0], magic[1], magic[2], magic[3]
                ),
            })
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn version(&self) -> HashFsVersion {
        match self.kind {
            ArchiveInner::HashFsV1(_) => HashFsVersion::V1,
            ArchiveInner::HashFsV2(_) => HashFsVersion::V2,
            ArchiveInner::Zip(_) => HashFsVersion::Zip,
        }
    }

    pub fn entry_count(&self) -> usize {
        match &self.kind {
            ArchiveInner::HashFsV1(r) => r.entries.len(),
            ArchiveInner::HashFsV2(r) => r.entries.len(),
            ArchiveInner::Zip(r) => r.files.len(),
        }
    }

    /// Reads raw bytes for a virtual file path (returns `Ok(None)` if not present).
    pub fn read_file(&mut self, virtual_path: &str) -> Result<Option<Vec<u8>>, ArchiveError> {
        let norm = normalize_scs_path(virtual_path);
        match &mut self.kind {
            ArchiveInner::HashFsV1(r) => r.read_file(&norm, &self.path),
            ArchiveInner::HashFsV2(r) => r.read_file(&norm, &self.path),
            ArchiveInner::Zip(r) => r.read_file(&norm, &self.path),
        }
    }

    /// Checks whether a virtual file path exists in this archive without reading its payload.
    pub fn contains_file(&self, virtual_path: &str) -> bool {
        let norm = normalize_scs_path(virtual_path);
        match &self.kind {
            ArchiveInner::HashFsV1(r) => r.contains_file(&norm),
            ArchiveInner::HashFsV2(r) => r.contains_file(&norm),
            ArchiveInner::Zip(r) => r.files.contains_key(&norm),
        }
    }

    /// Lists subdirectories and files directly under `virtual_dir` (returns `Ok(None)` if missing).
    pub fn list_dir(&mut self, virtual_dir: &str) -> Result<Option<DirListing>, ArchiveError> {
        let norm = normalize_scs_path(virtual_dir);
        match &mut self.kind {
            ArchiveInner::HashFsV1(r) => r.list_dir(&norm, &self.path),
            ArchiveInner::HashFsV2(r) => r.list_dir(&norm, &self.path),
            ArchiveInner::Zip(r) => Ok(r.list_dir(&norm)),
        }
    }
}

struct LazyMount {
    path: PathBuf,
    archive: Option<ScsArchive>,
}

impl LazyMount {
    fn open_mut(&mut self) -> Result<&mut ScsArchive, ArchiveError> {
        if self.archive.is_none() {
            self.archive = Some(ScsArchive::open(&self.path)?);
        }
        self.archive.as_mut().ok_or_else(|| ArchiveError::InvalidArchive {
            path: self.path.clone(),
            reason: "lazy mount failed to initialize".to_owned(),
        })
    }
}

/// Layered virtual filesystem combining base game archives, DLCs, and mods.
///
/// Later mounted archives take priority over earlier ones when resolving files.
/// Supports both eager mounts (`mount`) and on-demand lazy mounts (`mount_lazy`,
/// `from_installation_lazy`) that keep only lightweight archive headers/indices
/// in RAM and stream individual files directly from disk.
pub struct ScsVfs {
    mounts: Vec<ScsArchive>,
    lazy_mounts: Vec<LazyMount>,
}

impl ScsVfs {
    pub fn new() -> Self {
        Self {
            mounts: Vec::new(),
            lazy_mounts: Vec::new(),
        }
    }

    /// Creates a lazy VFS over all archives in an ETS2 installation in SCS override order
    /// (`base` < `base_share` < `base_vehicle` < `def` < `dlc_*` < mods) without opening
    /// any archive handles until files are requested.
    pub fn from_installation_lazy(install: &Ets2Installation) -> Self {
        let mut vfs = Self::new();
        for desc in install.index_archives() {
            vfs.mount_lazy(&desc.path);
        }
        vfs
    }

    pub fn mount(&mut self, archive: ScsArchive) {
        self.mounts.push(archive);
    }

    /// Registers an archive path for on-demand (lazy) opening without reading it yet.
    pub fn mount_lazy(&mut self, path: impl AsRef<Path>) {
        self.lazy_mounts.push(LazyMount {
            path: path.as_ref().to_path_buf(),
            archive: None,
        });
    }

    pub fn mounts(&self) -> &[ScsArchive] {
        &self.mounts
    }

    pub fn mounts_mut(&mut self) -> &mut [ScsArchive] {
        &mut self.mounts
    }

    /// Total number of lazily registered archive paths.
    pub fn lazy_mount_count(&self) -> usize {
        self.lazy_mounts.len()
    }

    /// Number of lazy archives currently holding open file handles / index tables.
    pub fn open_lazy_count(&self) -> usize {
        self.lazy_mounts
            .iter()
            .filter(|m| m.archive.is_some())
            .count()
    }

    /// Drops all opened lazy archive handles and their in-memory index tables to reclaim RAM.
    pub fn evict_lazy_archives(&mut self) {
        for m in &mut self.lazy_mounts {
            m.archive = None;
        }
    }

    /// Checks whether `virtual_path` exists in any eager or lazy mount without reading its payload.
    pub fn contains_file(&mut self, virtual_path: &str) -> Result<bool, ArchiveError> {
        let norm = normalize_scs_path(virtual_path);
        for mount in self.mounts.iter().rev() {
            if mount.contains_file(&norm) {
                return Ok(true);
            }
        }
        for lazy in self.lazy_mounts.iter_mut().rev() {
            if lazy.open_mut()?.contains_file(&norm) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Reads a file from the highest-priority mounted archive, returning `(archive_name, bytes)`.
    pub fn read_file_with_source(
        &mut self,
        virtual_path: &str,
    ) -> Result<Option<(String, Vec<u8>)>, ArchiveError> {
        let norm = normalize_scs_path(virtual_path);
        for mount in self.mounts.iter_mut().rev() {
            if let Some(bytes) = mount.read_file(&norm)? {
                return Ok(Some((mount.name().to_owned(), bytes)));
            }
        }
        for lazy in self.lazy_mounts.iter_mut().rev() {
            let archive = lazy.open_mut()?;
            if let Some(bytes) = archive.read_file(&norm)? {
                return Ok(Some((archive.name().to_owned(), bytes)));
            }
        }
        Ok(None)
    }

    /// Reads a file from the highest-priority mounted archive containing `virtual_path`.
    pub fn read_file(&mut self, virtual_path: &str) -> Result<Option<Vec<u8>>, ArchiveError> {
        Ok(self.read_file_with_source(virtual_path)?.map(|(_, b)| b))
    }

    /// Merges directory listings across all mounts, preserving uniqueness.
    pub fn list_dir(&mut self, virtual_dir: &str) -> Result<DirListing, ArchiveError> {
        let norm = normalize_scs_path(virtual_dir);
        let mut subdirs = BTreeSet::new();
        let mut files = BTreeSet::new();

        for mount in self.mounts.iter_mut() {
            if let Some(listing) = mount.list_dir(&norm)? {
                for s in listing.subdirs {
                    subdirs.insert(s);
                }
                for f in listing.files {
                    files.insert(f);
                }
            }
        }
        for lazy in self.lazy_mounts.iter_mut() {
            if let Some(listing) = lazy.open_mut()?.list_dir(&norm)? {
                for s in listing.subdirs {
                    subdirs.insert(s);
                }
                for f in listing.files {
                    files.insert(f);
                }
            }
        }

        Ok(DirListing {
            subdirs: subdirs.into_iter().collect(),
            files: files.into_iter().collect(),
        })
    }

    /// Reads a file directly from a specific mount index (useful for per-archive scanning).
    pub fn read_from_mount(
        &mut self,
        mount_idx: usize,
        virtual_path: &str,
    ) -> Result<Option<Vec<u8>>, ArchiveError> {
        match self.mounts.get_mut(mount_idx) {
            Some(m) => m.read_file(virtual_path),
            None => Ok(None),
        }
    }

    /// Lists a directory inside a specific mount index.
    pub fn list_dir_in_mount(
        &mut self,
        mount_idx: usize,
        virtual_dir: &str,
    ) -> Result<Option<DirListing>, ArchiveError> {
        match self.mounts.get_mut(mount_idx) {
            Some(m) => m.list_dir(virtual_dir),
            None => Ok(None),
        }
    }
}

impl Default for ScsVfs {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// HashFS v1
// ---------------------------------------------------------------------------

const V1_FLAG_DIRECTORY: u32 = 1 << 0;
const V1_FLAG_COMPRESSED: u32 = 1 << 1;

struct HashFsV1Entry {
    hash: u64,
    offset: u64,
    flags: u32,
    size: u32,
    zsize: u32,
}

struct HashFsV1Reader {
    file: File,
    salt: u16,
    entries: Vec<HashFsV1Entry>,
}

impl HashFsV1Reader {
    fn open(mut file: File, path: &Path) -> Result<Self, ArchiveError> {
        file.seek(SeekFrom::Start(0))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let mut hdr = [0u8; 32];
        file.read_exact(&mut hdr)
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;

        let salt = u16::from_le_bytes([hdr[6], hdr[7]]);
        let hash_method = &hdr[8..12];
        if hash_method != b"CITY" {
            return Err(ArchiveError::InvalidArchive {
                path: path.to_path_buf(),
                reason: format!("unsupported HashFS v1 hash method {:?}", hash_method),
            });
        }
        let entry_count = u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]) as usize;
        let start_offset = u64::from_le_bytes([
            hdr[16], hdr[17], hdr[18], hdr[19], hdr[20], hdr[21], hdr[22], hdr[23],
        ]);

        let table_bytes_len =
            entry_count
                .checked_mul(32)
                .ok_or_else(|| ArchiveError::InvalidArchive {
                    path: path.to_path_buf(),
                    reason: "HashFS v1 entry table size overflow".to_owned(),
                })?;

        file.seek(SeekFrom::Start(start_offset))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let mut raw_table = vec![0u8; table_bytes_len];
        file.read_exact(&mut raw_table)
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;

        let mut entries = Vec::with_capacity(entry_count);
        for chunk in raw_table.chunks_exact(32) {
            entries.push(HashFsV1Entry {
                hash: u64::from_le_bytes(chunk[0..8].try_into().unwrap_or([0; 8])),
                offset: u64::from_le_bytes(chunk[8..16].try_into().unwrap_or([0; 8])),
                flags: u32::from_le_bytes(chunk[16..20].try_into().unwrap_or([0; 4])),
                // [20..24] is CRC32
                size: u32::from_le_bytes(chunk[24..28].try_into().unwrap_or([0; 4])),
                zsize: u32::from_le_bytes(chunk[28..32].try_into().unwrap_or([0; 4])),
            });
        }
        entries.sort_unstable_by_key(|e| e.hash);

        Ok(Self {
            file,
            salt,
            entries,
        })
    }

    fn find_entry(&self, norm_path: &str) -> Option<&HashFsV1Entry> {
        let target = hash_scs_path(norm_path, self.salt);
        let idx = self.entries.binary_search_by_key(&target, |e| e.hash).ok()?;
        self.entries.get(idx)
    }

    fn read_payload(&mut self, offset: u64, size: u32, zsize: u32, compressed: bool, path: &Path) -> Result<Vec<u8>, ArchiveError> {
        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if compressed {
            let mut raw = vec![0u8; zsize as usize];
            self.file
                .read_exact(&mut raw)
                .map_err(|source| ArchiveError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
            inflate_zlib(&raw, size as usize, path)
        } else {
            let mut raw = vec![0u8; size as usize];
            self.file
                .read_exact(&mut raw)
                .map_err(|source| ArchiveError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
            Ok(raw)
        }
    }

    fn contains_file(&self, norm_path: &str) -> bool {
        self.find_entry(norm_path)
            .is_some_and(|e| (e.flags & V1_FLAG_DIRECTORY) == 0)
    }

    fn read_file(&mut self, norm_path: &str, path: &Path) -> Result<Option<Vec<u8>>, ArchiveError> {
        let Some(entry) = self.find_entry(norm_path) else {
            return Ok(None);
        };
        if (entry.flags & V1_FLAG_DIRECTORY) != 0 {
            return Ok(None);
        }
        let (offset, size, zsize, compressed) = (
            entry.offset,
            entry.size,
            entry.zsize,
            (entry.flags & V1_FLAG_COMPRESSED) != 0,
        );
        self.read_payload(offset, size, zsize, compressed, path)
            .map(Some)
    }

    fn list_dir(&mut self, norm_dir: &str, path: &Path) -> Result<Option<DirListing>, ArchiveError> {
        let Some(entry) = self.find_entry(norm_dir) else {
            return Ok(None);
        };
        if (entry.flags & V1_FLAG_DIRECTORY) == 0 {
            return Ok(None);
        }
        let (offset, size, zsize, compressed) = (
            entry.offset,
            entry.size,
            entry.zsize,
            (entry.flags & V1_FLAG_COMPRESSED) != 0,
        );
        let data = self.read_payload(offset, size, zsize, compressed, path)?;
        let text = String::from_utf8_lossy(&data);
        let mut subdirs = Vec::new();
        let mut files = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(sub) = trimmed.strip_prefix('*') {
                subdirs.push(sub.to_owned());
            } else {
                files.push(trimmed.to_owned());
            }
        }
        Ok(Some(DirListing { subdirs, files }))
    }
}

// ---------------------------------------------------------------------------
// HashFS v2 (ETS2 / ATS 1.50+)
// ---------------------------------------------------------------------------

const V2_META_IMAGE: u8 = 0x01;
const V2_META_SAMPLER: u8 = 0x02;
const V2_META_PLAIN: u8 = 0x80;
const V2_META_DIRECTORY: u8 = 0x81;
const V2_META_MIP_TAIL: u8 = 0x82;
const V2_META_MIP_STREAM: u8 = 0x83;
const V2_META_TEXTURE: u8 = 0x84;

/// Decoded HashFS v2 `0x01` + `0x02` image/texture metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HashFsV2ImageMeta {
    width: u32,
    height: u32,
    mipmap_count: u32,
    dxgi_format: u32,
    is_cube: bool,
    sampler_word: u32,
    payload: (u8, u32, u32, u64),
}

struct HashFsV2Entry {
    hash: u64,
    meta_index: u32,
    meta_count: u16,
    flags: u16,
}

struct HashFsV2Reader {
    file: File,
    salt: u16,
    entries: Vec<HashFsV2Entry>,
    meta_words: Vec<u32>,
}

impl HashFsV2Reader {
    fn open(mut file: File, path: &Path) -> Result<Self, ArchiveError> {
        file.seek(SeekFrom::Start(0))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let mut hdr = [0u8; 52];
        file.read_exact(&mut hdr)
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;

        let salt = u16::from_le_bytes([hdr[6], hdr[7]]);
        if &hdr[8..12] != b"CITY" {
            return Err(ArchiveError::InvalidArchive {
                path: path.to_path_buf(),
                reason: format!("unsupported HashFS v2 hash method {:?}", &hdr[8..12]),
            });
        }

        let entry_count = u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]) as usize;
        let entry_comp_size = u32::from_le_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]) as usize;
        let meta_word_count = u32::from_le_bytes([hdr[20], hdr[21], hdr[22], hdr[23]]) as usize;
        let meta_comp_size = u32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]) as usize;
        let entry_table_start = u64::from_le_bytes(hdr[28..36].try_into().unwrap_or([0; 8]));
        let meta_table_start = u64::from_le_bytes(hdr[36..44].try_into().unwrap_or([0; 8]));

        // Read & decompress Index 1 (entry table).
        file.seek(SeekFrom::Start(entry_table_start))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let mut entry_comp = vec![0u8; entry_comp_size];
        file.read_exact(&mut entry_comp)
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let entry_raw = inflate_zlib(&entry_comp, entry_count.saturating_mul(16), path)?;
        if entry_raw.len() < entry_count.saturating_mul(16) {
            return Err(ArchiveError::InvalidArchive {
                path: path.to_path_buf(),
                reason: format!(
                    "HashFS v2 entry table too short: got {}, expected {}",
                    entry_raw.len(),
                    entry_count.saturating_mul(16)
                ),
            });
        }

        let mut entries = Vec::with_capacity(entry_count);
        for chunk in entry_raw[..entry_count * 16].chunks_exact(16) {
            entries.push(HashFsV2Entry {
                hash: u64::from_le_bytes(chunk[0..8].try_into().unwrap_or([0; 8])),
                meta_index: u32::from_le_bytes(chunk[8..12].try_into().unwrap_or([0; 4])),
                meta_count: u16::from_le_bytes(chunk[12..14].try_into().unwrap_or([0; 2])),
                flags: u16::from_le_bytes(chunk[14..16].try_into().unwrap_or([0; 2])),
            });
        }
        entries.sort_unstable_by_key(|e| e.hash);

        // Read & decompress Index 2 (metadata u32 words).
        file.seek(SeekFrom::Start(meta_table_start))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let mut meta_comp = vec![0u8; meta_comp_size];
        file.read_exact(&mut meta_comp)
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        let meta_raw = inflate_zlib(&meta_comp, meta_word_count.saturating_mul(4), path)?;
        if meta_raw.len() < meta_word_count.saturating_mul(4) {
            return Err(ArchiveError::InvalidArchive {
                path: path.to_path_buf(),
                reason: format!(
                    "HashFS v2 metadata table too short: got {}, expected {}",
                    meta_raw.len(),
                    meta_word_count.saturating_mul(4)
                ),
            });
        }

        let mut meta_words = Vec::with_capacity(meta_word_count);
        for chunk in meta_raw[..meta_word_count * 4].chunks_exact(4) {
            meta_words.push(u32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])));
        }

        Ok(Self {
            file,
            salt,
            entries,
            meta_words,
        })
    }

    fn find_entry(&self, norm_path: &str) -> Option<&HashFsV2Entry> {
        let target = hash_scs_path(norm_path, self.salt);
        let idx = self.entries.binary_search_by_key(&target, |e| e.hash).ok()?;
        self.entries.get(idx)
    }

    fn locate_payload(&self, entry: &HashFsV2Entry, expected_type: u8) -> Option<(u8, u32, u32, u64)> {
        let base = entry.meta_index as usize;
        for i in 0..entry.meta_count as usize {
            let w0 = *self.meta_words.get(base + i)?;
            let meta_type = (w0 >> 24) as u8;
            if meta_type != expected_type {
                continue;
            }
            let payload_idx = (w0 & 0x00FF_FFFF) as usize;
            let w1 = *self.meta_words.get(payload_idx)?;
            let w2 = *self.meta_words.get(payload_idx + 1)?;
            // w3 is reserved/flags (0 in observed ETS2 1.5x archives).
            let w4 = *self.meta_words.get(payload_idx + 3)?;

            let compression = (w1 >> 28) as u8;
            let comp_size = w1 & 0x0FFF_FFFF;
            let uncomp_size = w2 & 0x0FFF_FFFF;
            let offset = (w4 as u64) * 16;
            return Some((compression, comp_size, uncomp_size, offset));
        }
        None
    }

    fn locate_image_meta(&self, entry: &HashFsV2Entry) -> Option<HashFsV2ImageMeta> {
        let base = entry.meta_index as usize;
        let mut img_words: Option<(u32, u32)> = None;
        let mut sampler_word = 0u32;
        let mut payload: Option<(u8, u32, u32, u64)> = None;

        for i in 0..entry.meta_count as usize {
            let w0 = *self.meta_words.get(base + i)?;
            let meta_type = (w0 >> 24) as u8;
            let pidx = (w0 & 0x00FF_FFFF) as usize;
            match meta_type {
                V2_META_IMAGE => {
                    let iw0 = *self.meta_words.get(pidx)?;
                    let iw1 = *self.meta_words.get(pidx + 1)?;
                    img_words = Some((iw0, iw1));
                }
                V2_META_SAMPLER => {
                    sampler_word = *self.meta_words.get(pidx)?;
                }
                V2_META_TEXTURE | V2_META_MIP_TAIL | V2_META_MIP_STREAM => {
                    if payload.is_none() || meta_type == V2_META_TEXTURE {
                        let w1 = *self.meta_words.get(pidx)?;
                        let w2 = *self.meta_words.get(pidx + 1)?;
                        let w4 = *self.meta_words.get(pidx + 3)?;
                        let compression = (w1 >> 28) as u8;
                        let comp_size = w1 & 0x0FFF_FFFF;
                        let uncomp_size = w2 & 0x0FFF_FFFF;
                        let offset = (w4 as u64) * 16;
                        payload = Some((compression, comp_size, uncomp_size, offset));
                    }
                }
                _ => {}
            }
        }

        let (iw0, iw1) = img_words?;
        let payload = payload?;
        let width = (iw0 & 0xFFFF) + 1;
        let height = ((iw0 >> 16) & 0xFFFF) + 1;
        let mipmap_count = (iw1 & 0x0F) + 1;
        let dxgi_format = (iw1 >> 4) & 0xFF;
        let is_cube = ((iw1 >> 12) & 0x0F) == 1;

        Some(HashFsV2ImageMeta {
            width,
            height,
            mipmap_count,
            dxgi_format,
            is_cube,
            sampler_word,
            payload,
        })
    }

    fn read_payload(
        &mut self,
        compression: u8,
        comp_size: u32,
        uncomp_size: u32,
        offset: u64,
        path: &Path,
    ) -> Result<Vec<u8>, ArchiveError> {
        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        match compression {
            0 => {
                let mut raw = vec![0u8; comp_size as usize];
                self.file
                    .read_exact(&mut raw)
                    .map_err(|source| ArchiveError::Io {
                        path: path.to_path_buf(),
                        source,
                    })?;
                Ok(raw)
            }
            1 => {
                let mut raw = vec![0u8; comp_size as usize];
                self.file
                    .read_exact(&mut raw)
                    .map_err(|source| ArchiveError::Io {
                        path: path.to_path_buf(),
                        source,
                    })?;
                inflate_zlib(&raw, uncomp_size as usize, path)
            }
            2 | 3 => {
                let mut raw = vec![0u8; comp_size as usize];
                self.file
                    .read_exact(&mut raw)
                    .map_err(|source| ArchiveError::Io {
                        path: path.to_path_buf(),
                        source,
                    })?;
                decompress_gdeflate(&raw, uncomp_size as usize, path)
            }
            other => Err(ArchiveError::UnsupportedCompression {
                path: path.to_path_buf(),
                compression: other,
            }),
        }
    }

    fn contains_file(&self, norm_path: &str) -> bool {
        if let Some(entry) = self.find_entry(norm_path) {
            if (entry.flags & 1) == 0
                && (self.locate_payload(entry, V2_META_PLAIN).is_some()
                    || self.locate_image_meta(entry).is_some())
            {
                return true;
            }
        }
        if let Some(stem) = norm_path.strip_suffix(".dds") {
            let tobj_path = format!("{stem}.tobj");
            if let Some(entry) = self.find_entry(&tobj_path) {
                if (entry.flags & 1) == 0 && self.locate_image_meta(entry).is_some() {
                    return true;
                }
            }
        }
        false
    }

    fn read_file(&mut self, norm_path: &str, path: &Path) -> Result<Option<Vec<u8>>, ArchiveError> {
        if let Some(entry) = self.find_entry(norm_path) {
            if (entry.flags & 1) != 0 {
                return Ok(None);
            }
            if let Some((compression, comp_size, uncomp_size, offset)) =
                self.locate_payload(entry, V2_META_PLAIN)
            {
                return self
                    .read_payload(compression, comp_size, uncomp_size, offset, path)
                    .map(Some);
            }
            if let Some(meta) = self.locate_image_meta(entry) {
                return Ok(Some(synthesize_v2_tobj(norm_path, &meta)));
            }
        }

        // In ETS2 1.50+ HashFS v2, `.dds` payloads are bundled inside their companion `.tobj`
        // entry (`0x01` image metadata + `0x84`/`0x82`/`0x83` mipmap stream). Reconstruct a
        // standard DX10 `.dds` file transparently on demand.
        if let Some(stem) = norm_path.strip_suffix(".dds") {
            let tobj_path = format!("{stem}.tobj");
            if let Some(entry) = self.find_entry(&tobj_path) {
                if (entry.flags & 1) == 0 {
                    if let Some(meta) = self.locate_image_meta(entry) {
                        let (compression, comp_size, uncomp_size, offset) = meta.payload;
                        let raw_mips =
                            self.read_payload(compression, comp_size, uncomp_size, offset, path)?;
                        return Ok(Some(reconstruct_v2_dds(&meta, &raw_mips)));
                    }
                }
            }
        }

        Ok(None)
    }

    fn list_dir(&mut self, norm_dir: &str, path: &Path) -> Result<Option<DirListing>, ArchiveError> {
        let Some(entry) = self.find_entry(norm_dir) else {
            return Ok(None);
        };
        let Some((compression, comp_size, uncomp_size, offset)) =
            self.locate_payload(entry, V2_META_DIRECTORY)
        else {
            return Ok(None);
        };
        let data = self.read_payload(compression, comp_size, uncomp_size, offset, path)?;
        parse_v2_dir_listing(&data, path).map(Some)
    }
}

fn parse_v2_dir_listing(data: &[u8], path: &Path) -> Result<DirListing, ArchiveError> {
    if data.len() < 4 {
        return Err(ArchiveError::InvalidArchive {
            path: path.to_path_buf(),
            reason: "HashFS v2 directory listing shorter than 4 bytes".to_owned(),
        });
    }
    let count = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let lengths_end = 4usize.checked_add(count).ok_or_else(|| ArchiveError::InvalidArchive {
        path: path.to_path_buf(),
        reason: "HashFS v2 directory count overflow".to_owned(),
    })?;
    if data.len() < lengths_end {
        return Err(ArchiveError::InvalidArchive {
            path: path.to_path_buf(),
            reason: "HashFS v2 directory lengths truncated".to_owned(),
        });
    }

    let mut pos = lengths_end;
    let mut subdirs = Vec::new();
    let mut files = Vec::new();
    for &name_len in &data[4..lengths_end] {
        let end = pos + name_len as usize;
        if end > data.len() {
            return Err(ArchiveError::InvalidArchive {
                path: path.to_path_buf(),
                reason: "HashFS v2 directory entry name truncated".to_owned(),
            });
        }
        let raw_name = String::from_utf8_lossy(&data[pos..end]);
        pos = end;
        if let Some(sub) = raw_name.strip_prefix('/') {
            subdirs.push(sub.to_owned());
        } else {
            files.push(raw_name.into_owned());
        }
    }
    Ok(DirListing { subdirs, files })
}

/// Synthesizes a standard text `.tobj` descriptor from HashFS v2 `0x01`/`0x02` metadata
/// so downstream material/texture loaders work uniformly across HashFS v1, v2, and ZIP mods.
fn synthesize_v2_tobj(norm_tobj_path: &str, meta: &HashFsV2ImageMeta) -> Vec<u8> {
    let dds_path = if let Some(stem) = norm_tobj_path.strip_suffix(".tobj") {
        format!("/{stem}.dds")
    } else {
        format!("/{norm_tobj_path}.dds")
    };

    // Sampler word low bits encode addressing/filtering; default to repeat when unset.
    let addr_u = decode_v2_sampler_addr((meta.sampler_word >> 6) & 0x07);
    let addr_v = decode_v2_sampler_addr((meta.sampler_word >> 9) & 0x07);
    let is_srgb = is_dxgi_srgb(meta.dxgi_format);

    let mut text = String::with_capacity(dds_path.len() + 64);
    if meta.is_cube {
        text.push_str("map cube\n");
        for _ in 0..6 {
            text.push('\t');
            text.push_str(&dds_path);
            text.push('\n');
        }
    } else {
        text.push_str("map 2d\n\t");
        text.push_str(&dds_path);
        text.push('\n');
    }
    text.push_str("addr\n\t");
    text.push_str(addr_u);
    text.push_str("\n\t");
    text.push_str(addr_v);
    text.push('\n');
    if meta.mipmap_count <= 1 {
        text.push_str("nomips\n");
    }
    if !is_srgb {
        text.push_str("color_space linear\n");
    }
    text.into_bytes()
}

fn decode_v2_sampler_addr(bits: u32) -> &'static str {
    match bits {
        1 => "clamp_to_edge",
        2 => "clamp_to_border",
        3 => "mirror",
        _ => "repeat",
    }
}

fn is_dxgi_srgb(dxgi_format: u32) -> bool {
    matches!(dxgi_format, 29 | 72 | 75 | 78 | 91 | 93 | 99)
}

/// Returns `(is_block_compressed, block_or_pixel_bytes)` for a DXGI format code.
fn dxgi_format_layout(dxgi_format: u32) -> (bool, usize) {
    match dxgi_format {
        // BC1 (70..=72), BC4 (79..=81): 4x4 blocks, 8 bytes/block.
        70..=72 | 79..=81 => (true, 8),
        // BC2 (73..=75), BC3 (76..=78), BC5 (82..=84), BC6H (94..=96), BC7 (97..=99): 4x4 blocks, 16 bytes/block.
        73..=78 | 82..=84 | 94..=99 => (true, 16),
        // 64-bit / 128-bit formats
        2..=4 => (false, 16),
        10..=14 => (false, 8),
        // 32-bit uncompressed (RGBA8, BGRA8, R32F, etc.)
        27..=32 | 39..=43 | 87..=93 => (false, 4),
        // 16-bit uncompressed
        48..=59 | 85..=86 => (false, 2),
        // 8-bit uncompressed
        60..=65 => (false, 1),
        // Safe fallback (4 bytes/pixel)
        _ => (false, 4),
    }
}

#[inline]
fn align_up(val: usize, alignment: usize) -> usize {
    let rem = val % alignment;
    if rem == 0 {
        val
    } else {
        val + (alignment - rem)
    }
}

/// Reconstructs a standard DX10 `.dds` file (148-byte header + tightly-packed mip chain)
/// from HashFS v2 `0x01` metadata and D3D12-padded (`256B` row pitch / `512B` mip placement)
/// decompressed mipmap bytes.
fn reconstruct_v2_dds(meta: &HashFsV2ImageMeta, raw_mips: &[u8]) -> Vec<u8> {
    let (is_bc, elem_bytes) = dxgi_format_layout(meta.dxgi_format);
    let array_size = if meta.is_cube { 6u32 } else { 1u32 };
    let mips = meta.mipmap_count.max(1);

    let mip_metrics = |mip: u32| -> (usize, usize) {
        let w = (meta.width >> mip).max(1) as usize;
        let h = (meta.height >> mip).max(1) as usize;
        if is_bc {
            let blocks_x = w.div_ceil(4);
            let blocks_y = h.div_ceil(4);
            (blocks_x * elem_bytes, blocks_y)
        } else {
            (w * elem_bytes, h)
        }
    };

    // Compute tightly-packed total payload size.
    let mut tight_total = 0usize;
    for _ in 0..array_size {
        for m in 0..mips {
            let (row_bytes, rows) = mip_metrics(m);
            tight_total += row_bytes * rows;
        }
    }

    // Build 148-byte DX10 DDS header: 4B magic + 124B DDS_HEADER + 20B DDS_HEADER_DXT10.
    let mut out = Vec::with_capacity(148 + tight_total);
    out.extend_from_slice(b"DDS ");

    let (mip0_row_bytes, mip0_rows) = mip_metrics(0);
    let mut dds_flags: u32 = 0x1 | 0x2 | 0x4 | 0x1000; // CAPS | HEIGHT | WIDTH | PIXELFORMAT
    if mips > 1 {
        dds_flags |= 0x2_0000; // MIPMAPCOUNT
    }
    let pitch_or_linear = if is_bc {
        dds_flags |= 0x8_0000; // LINEARSIZE
        (mip0_row_bytes * mip0_rows) as u32
    } else {
        dds_flags |= 0x8; // PITCH
        mip0_row_bytes as u32
    };

    // DDS_HEADER (124 bytes)
    let mut hdr = [0u8; 124];
    hdr[0..4].copy_from_slice(&124u32.to_le_bytes()); // dwSize
    hdr[4..8].copy_from_slice(&dds_flags.to_le_bytes()); // dwFlags
    hdr[8..12].copy_from_slice(&meta.height.to_le_bytes()); // dwHeight
    hdr[12..16].copy_from_slice(&meta.width.to_le_bytes()); // dwWidth
    hdr[16..20].copy_from_slice(&pitch_or_linear.to_le_bytes()); // dwPitchOrLinearSize
    hdr[20..24].copy_from_slice(&1u32.to_le_bytes()); // dwDepth
    hdr[24..28].copy_from_slice(&mips.to_le_bytes()); // dwMipMapCount
    // DDS_PIXELFORMAT at offset 72 (32 bytes): DDPF_FOURCC = 0x4, FourCC = "DX10"
    hdr[72..76].copy_from_slice(&32u32.to_le_bytes());
    hdr[76..80].copy_from_slice(&0x4u32.to_le_bytes());
    hdr[80..84].copy_from_slice(b"DX10");
    // dwCaps at offset 104: DDSCAPS_TEXTURE (0x1000) | optional COMPLEX/MIPMAP
    let mut caps = 0x1000u32;
    if mips > 1 || meta.is_cube {
        caps |= 0x8 | 0x40_0000; // COMPLEX | MIPMAP
    }
    hdr[104..108].copy_from_slice(&caps.to_le_bytes());
    if meta.is_cube {
        // DDSCAPS2_CUBEMAP | all 6 faces = 0xFE00
        hdr[108..112].copy_from_slice(&0xFE00u32.to_le_bytes());
    }
    out.extend_from_slice(&hdr);

    // DDS_HEADER_DXT10 (20 bytes)
    out.extend_from_slice(&meta.dxgi_format.to_le_bytes()); // dxgiFormat
    out.extend_from_slice(&3u32.to_le_bytes()); // D3D10_RESOURCE_DIMENSION_TEXTURE2D
    let misc_flag = if meta.is_cube { 0x4u32 } else { 0u32 };
    out.extend_from_slice(&misc_flag.to_le_bytes()); // miscFlag
    out.extend_from_slice(&1u32.to_le_bytes()); // arraySize (1 cubemap = 1 array element in DX10)
    out.extend_from_slice(&0u32.to_le_bytes()); // miscFlags2

    // If raw_mips is already tightly packed, append directly.
    if raw_mips.len() == tight_total {
        out.extend_from_slice(raw_mips);
        return out;
    }

    // Otherwise strip D3D12 256-byte row pitch and 512-byte mip placement alignment.
    let mut src_off = 0usize;
    let total_subresources = (array_size as usize) * (mips as usize);
    let mut sub_idx = 0usize;
    for _ in 0..array_size {
        for m in 0..mips {
            let (row_bytes, rows) = mip_metrics(m);
            let padded_row = align_up(row_bytes, 256);
            let is_last_sub = sub_idx + 1 == total_subresources;

            for r in 0..rows {
                let is_last_row = is_last_sub && (r + 1 == rows);
                let step = if is_last_row { row_bytes } else { padded_row };
                if src_off + row_bytes <= raw_mips.len() {
                    out.extend_from_slice(&raw_mips[src_off..src_off + row_bytes]);
                } else {
                    let avail = raw_mips.len().saturating_sub(src_off);
                    if avail > 0 {
                        out.extend_from_slice(&raw_mips[src_off..src_off + avail]);
                    }
                    out.resize(out.len() + (row_bytes - avail), 0);
                }
                src_off = src_off.saturating_add(step);
            }

            if !is_last_sub {
                src_off = align_up(src_off, 512);
            }
            sub_idx += 1;
        }
    }

    out
}

// ---------------------------------------------------------------------------
// ZIP mod archive
// ---------------------------------------------------------------------------

struct ZipReader {
    archive: ZipArchive<File>,
    files: HashMap<String, usize>,
    dirs: HashMap<String, DirListing>,
}

impl ZipReader {
    fn open(file: File, path: &Path) -> Result<Self, ArchiveError> {
        let mut archive = ZipArchive::new(file).map_err(|e| ArchiveError::Zip {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })?;
        let mut files = HashMap::new();
        let mut dir_sets: HashMap<String, (BTreeSet<String>, BTreeSet<String>)> = HashMap::new();

        for i in 0..archive.len() {
            let Ok(entry) = archive.by_index_raw(i) else {
                continue;
            };
            let raw_name = entry.name().replace('\\', "/");
            let is_dir = raw_name.ends_with('/') || entry.is_dir();
            let norm = normalize_scs_path(&raw_name);
            if norm.is_empty() {
                continue;
            }
            let parts: Vec<&str> = norm.split('/').collect();
            for depth in 0..parts.len() {
                let parent = if depth == 0 {
                    String::new()
                } else {
                    parts[..depth].join("/")
                };
                let child = parts[depth].to_owned();
                let entry_set = dir_sets.entry(parent).or_default();
                if depth + 1 < parts.len() || is_dir {
                    entry_set.0.insert(child);
                } else {
                    entry_set.1.insert(child);
                }
            }
            if !is_dir {
                files.insert(norm, i);
            }
        }

        let dirs = dir_sets
            .into_iter()
            .map(|(k, (s, f))| {
                (
                    k,
                    DirListing {
                        subdirs: s.into_iter().collect(),
                        files: f.into_iter().collect(),
                    },
                )
            })
            .collect();

        Ok(Self {
            archive,
            files,
            dirs,
        })
    }

    fn read_file(&mut self, norm_path: &str, path: &Path) -> Result<Option<Vec<u8>>, ArchiveError> {
        let Some(&idx) = self.files.get(norm_path) else {
            return Ok(None);
        };
        let mut entry = self.archive.by_index(idx).map_err(|e| ArchiveError::Zip {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })?;
        let mut out = Vec::with_capacity(entry.size() as usize);
        entry
            .read_to_end(&mut out)
            .map_err(|source| ArchiveError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        Ok(Some(out))
    }

    fn list_dir(&self, norm_dir: &str) -> Option<DirListing> {
        self.dirs.get(norm_dir).cloned()
    }
}

fn inflate_zlib(compressed: &[u8], capacity_hint: usize, path: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut decoder = ZlibDecoder::new(compressed);
    let mut out = Vec::with_capacity(capacity_hint.min(64 * 1024 * 1024));
    decoder
        .read_to_end(&mut out)
        .map_err(|e| ArchiveError::Decompress {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })?;
    Ok(out)
}

#[cfg(test)]
pub(crate) mod test_helpers {
    use std::io::Write;
    use flate2::{Compression, write::ZlibEncoder};
    use super::*;

    pub fn zlib_compress(bytes: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(bytes).expect("zlib write");
        enc.finish().expect("zlib finish")
    }

    /// Builds a minimal valid HashFS v1 archive containing `(path, content)` files and auto-dirs.
    pub fn build_synthetic_hashfs_v1(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut dir_children: HashMap<String, (BTreeSet<String>, BTreeSet<String>)> = HashMap::new();
        dir_children.entry(String::new()).or_default();

        for (p, _) in files {
            let norm = normalize_scs_path(p);
            let parts: Vec<&str> = norm.split('/').collect();
            for depth in 0..parts.len() {
                let parent = if depth == 0 {
                    String::new()
                } else {
                    parts[..depth].join("/")
                };
                let child = parts[depth].to_owned();
                let sets = dir_children.entry(parent).or_default();
                if depth + 1 < parts.len() {
                    sets.0.insert(child);
                } else {
                    sets.1.insert(child);
                }
            }
        }

        let mut buf = vec![0u8; 32];
        let mut entries: Vec<(u64, u64, u32, u32, u32)> = Vec::new();

        for (p, content) in files {
            let norm = normalize_scs_path(p);
            let comp = zlib_compress(content);
            let offset = buf.len() as u64;
            buf.extend_from_slice(&comp);
            entries.push((
                hash_scs_path(&norm, 0),
                offset,
                V1_FLAG_COMPRESSED,
                content.len() as u32,
                comp.len() as u32,
            ));
        }

        for (dir, (subdirs, dfiles)) in dir_children {
            let mut text = String::new();
            for s in subdirs {
                text.push('*');
                text.push_str(&s);
                text.push('\n');
            }
            for f in dfiles {
                text.push_str(&f);
                text.push('\n');
            }
            let raw = text.as_bytes();
            let offset = buf.len() as u64;
            buf.extend_from_slice(raw);
            entries.push((
                hash_scs_path(&dir, 0),
                offset,
                V1_FLAG_DIRECTORY,
                raw.len() as u32,
                raw.len() as u32,
            ));
        }

        entries.sort_unstable_by_key(|e| e.0);
        let table_offset = buf.len() as u64;
        for (hash, offset, flags, size, zsize) in &entries {
            buf.extend_from_slice(&hash.to_le_bytes());
            buf.extend_from_slice(&offset.to_le_bytes());
            buf.extend_from_slice(&flags.to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes());
            buf.extend_from_slice(&size.to_le_bytes());
            buf.extend_from_slice(&zsize.to_le_bytes());
        }

        buf[0..4].copy_from_slice(b"SCS#");
        buf[4..6].copy_from_slice(&1u16.to_le_bytes());
        buf[6..8].copy_from_slice(&0u16.to_le_bytes());
        buf[8..12].copy_from_slice(b"CITY");
        buf[12..16].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        buf[16..24].copy_from_slice(&table_offset.to_le_bytes());
        buf
    }

    /// Builds a minimal valid HashFS v2 archive matching ETS2 1.50+ layout.
    pub fn build_synthetic_hashfs_v2(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut dir_children: HashMap<String, (BTreeSet<String>, BTreeSet<String>)> = HashMap::new();
        dir_children.entry(String::new()).or_default();

        for (p, _) in files {
            let norm = normalize_scs_path(p);
            let parts: Vec<&str> = norm.split('/').collect();
            for depth in 0..parts.len() {
                let parent = if depth == 0 {
                    String::new()
                } else {
                    parts[..depth].join("/")
                };
                let child = parts[depth].to_owned();
                let sets = dir_children.entry(parent).or_default();
                if depth + 1 < parts.len() {
                    sets.0.insert(child);
                } else {
                    sets.1.insert(child);
                }
            }
        }

        let mut buf = vec![0u8; 0x100];
        let mut meta_words: Vec<u32> = Vec::new();
        let mut entries: Vec<(u64, u32, u16, u16)> = Vec::new();

        let align16 = |b: &mut Vec<u8>| {
            let rem = b.len() % 16;
            if rem != 0 {
                b.resize(b.len() + (16 - rem), 0);
            }
        };

        for (p, content) in files {
            align16(&mut buf);
            let offset_blocks = (buf.len() / 16) as u32;
            let comp = zlib_compress(content);
            buf.extend_from_slice(&comp);

            let meta_index = meta_words.len() as u32;
            let payload_idx = meta_index + 1;
            meta_words.push(((V2_META_PLAIN as u32) << 24) | payload_idx);
            meta_words.push((1u32 << 28) | (comp.len() as u32));
            meta_words.push(content.len() as u32);
            meta_words.push(0);
            meta_words.push(offset_blocks);

            let norm = normalize_scs_path(p);
            entries.push((hash_scs_path(&norm, 0), meta_index, 1, 4));
        }

        for (dir, (subdirs, dfiles)) in dir_children {
            let mut items: Vec<String> = Vec::new();
            for s in subdirs {
                items.push(format!("/{s}"));
            }
            for f in dfiles {
                items.push(f);
            }
            let mut raw = Vec::new();
            raw.extend_from_slice(&(items.len() as u32).to_le_bytes());
            for item in &items {
                raw.push(item.len() as u8);
            }
            for item in &items {
                raw.extend_from_slice(item.as_bytes());
            }

            align16(&mut buf);
            let offset_blocks = (buf.len() / 16) as u32;
            buf.extend_from_slice(&raw);

            let meta_index = meta_words.len() as u32;
            let payload_idx = meta_index + 1;
            meta_words.push(((V2_META_DIRECTORY as u32) << 24) | payload_idx);
            meta_words.push(raw.len() as u32); // comp = 0 (stored)
            meta_words.push(raw.len() as u32);
            meta_words.push(0);
            meta_words.push(offset_blocks);

            entries.push((hash_scs_path(&dir, 0), meta_index, 1, 5));
        }

        entries.sort_unstable_by_key(|e| e.0);
        let mut entry_raw = Vec::with_capacity(entries.len() * 16);
        for (h, mi, mc, fl) in &entries {
            entry_raw.extend_from_slice(&h.to_le_bytes());
            entry_raw.extend_from_slice(&mi.to_le_bytes());
            entry_raw.extend_from_slice(&mc.to_le_bytes());
            entry_raw.extend_from_slice(&fl.to_le_bytes());
        }
        let entry_comp = zlib_compress(&entry_raw);

        let mut meta_raw = Vec::with_capacity(meta_words.len() * 4);
        for w in &meta_words {
            meta_raw.extend_from_slice(&w.to_le_bytes());
        }
        let meta_comp = zlib_compress(&meta_raw);

        align16(&mut buf);
        let entry_start = buf.len() as u64;
        buf.extend_from_slice(&entry_comp);
        align16(&mut buf);
        let meta_start = buf.len() as u64;
        buf.extend_from_slice(&meta_comp);

        buf[0..4].copy_from_slice(b"SCS#");
        buf[4..6].copy_from_slice(&2u16.to_le_bytes());
        buf[6..8].copy_from_slice(&0u16.to_le_bytes());
        buf[8..12].copy_from_slice(b"CITY");
        buf[12..16].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        buf[16..20].copy_from_slice(&(entry_comp.len() as u32).to_le_bytes());
        buf[20..24].copy_from_slice(&(meta_words.len() as u32).to_le_bytes());
        buf[24..28].copy_from_slice(&(meta_comp.len() as u32).to_le_bytes());
        buf[28..36].copy_from_slice(&entry_start.to_le_bytes());
        buf[36..44].copy_from_slice(&meta_start.to_le_bytes());
        buf[44..52].copy_from_slice(&0x80u64.to_le_bytes());
        buf
    }

    pub fn build_synthetic_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (p, content) in files {
                writer.start_file(*p, opts).expect("zip start");
                writer.write_all(content).expect("zip write");
            }
            writer.finish().expect("zip finish");
        }
        cursor.into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use test_helpers::{
        build_synthetic_hashfs_v1, build_synthetic_hashfs_v2, build_synthetic_zip,
    };

    #[test]
    fn reads_hashfs_v1_v2_and_zip_through_vfs() {
        let dir = tempfile::tempdir().expect("tempdir");

        let v1_path = dir.path().join("base.scs");
        fs::write(
            &v1_path,
            build_synthetic_hashfs_v1(&[
                ("def/vehicle/truck/volvo.fh16/data.sii", b"SiiNunit { v1 }"),
                ("def/shared.sii", b"from_v1"),
            ]),
        )
        .unwrap();

        let v2_path = dir.path().join("def.scs");
        fs::write(
            &v2_path,
            build_synthetic_hashfs_v2(&[
                ("def/vehicle/truck/daf.2021/data.sii", b"SiiNunit { v2 }"),
                ("def/shared.sii", b"from_v2"),
            ]),
        )
        .unwrap();

        let zip_path = dir.path().join("mod_test.zip");
        fs::write(
            &zip_path,
            build_synthetic_zip(&[("def/shared.sii", b"from_mod")]),
        )
        .unwrap();

        let mut vfs = ScsVfs::new();
        vfs.mount(ScsArchive::open(&v1_path).unwrap());
        vfs.mount(ScsArchive::open(&v2_path).unwrap());
        vfs.mount(ScsArchive::open(&zip_path).unwrap());

        assert_eq!(vfs.mounts()[0].version(), HashFsVersion::V1);
        assert_eq!(vfs.mounts()[1].version(), HashFsVersion::V2);
        assert_eq!(vfs.mounts()[2].version(), HashFsVersion::Zip);

        let trucks = vfs.list_dir("/def/vehicle/truck").unwrap();
        assert_eq!(trucks.subdirs, vec!["daf.2021", "volvo.fh16"]);

        assert_eq!(
            vfs.read_file("/def/vehicle/truck/volvo.fh16/data.sii").unwrap().as_deref(),
            Some(b"SiiNunit { v1 }".as_slice())
        );
        assert_eq!(
            vfs.read_file("/def/vehicle/truck/daf.2021/data.sii").unwrap().as_deref(),
            Some(b"SiiNunit { v2 }".as_slice())
        );
        // Priority check: mod overrides v2 overrides v1.
        let (src, data) = vfs.read_file_with_source("/def/shared.sii").unwrap().unwrap();
        assert_eq!(src, "mod_test.zip");
        assert_eq!(data, b"from_mod");
    }

    #[test]
    fn lazy_vfs_opens_archives_on_demand_and_evicts() {
        let dir = tempfile::tempdir().expect("tempdir");
        let base_path = dir.path().join("base.scs");
        let dlc_path = dir.path().join("dlc_test.scs");
        fs::write(
            &base_path,
            build_synthetic_hashfs_v2(&[("vehicle/test.pmd", b"BASE_PMD")]),
        )
        .unwrap();
        fs::write(
            &dlc_path,
            build_synthetic_hashfs_v2(&[("vehicle/dlc_part.pmd", b"DLC_PMD")]),
        )
        .unwrap();

        let mut vfs = ScsVfs::new();
        vfs.mount_lazy(&base_path);
        vfs.mount_lazy(&dlc_path);
        assert_eq!(vfs.lazy_mount_count(), 2);
        assert_eq!(vfs.open_lazy_count(), 0);

        // Reading from highest-priority DLC opens only the DLC archive.
        let (src, bytes) = vfs
            .read_file_with_source("/vehicle/dlc_part.pmd")
            .unwrap()
            .unwrap();
        assert_eq!(src, "dlc_test.scs");
        assert_eq!(bytes, b"DLC_PMD");
        assert_eq!(vfs.open_lazy_count(), 1);

        // Reading from base opens the base archive too.
        assert!(vfs.contains_file("/vehicle/test.pmd").unwrap());
        assert_eq!(vfs.open_lazy_count(), 2);

        vfs.evict_lazy_archives();
        assert_eq!(vfs.open_lazy_count(), 0);
    }

    #[test]
    fn reconstructs_v2_dds_from_d3d12_padded_mip_chain() {
        // 8x8 BC3 texture with 4 mips (8x8, 4x4, 2x2, 1x1).
        let meta = HashFsV2ImageMeta {
            width: 8,
            height: 8,
            mipmap_count: 4,
            dxgi_format: 78, // DXGI_FORMAT_BC3_UNORM_SRGB
            is_cube: false,
            sampler_word: 0,
            payload: (0, 0, 0, 0),
        };
        // D3D12 padded layout:
        // mip 0 (8x8): 2 rows * 256B = 512B (aligned to 512)
        // mip 1 (4x4): 1 row * 256B -> padded to 512B
        // mip 2 (2x2): 1 row * 256B -> padded to 512B
        // mip 3 (1x1): 16B (last mip unpadded)
        let mut padded = vec![0u8; 512 + 512 + 512 + 16];
        padded[0..32].fill(0x11); // mip0 row0
        padded[256..288].fill(0x22); // mip0 row1
        padded[512..528].fill(0x33); // mip1
        padded[1024..1040].fill(0x44); // mip2
        padded[1536..1552].fill(0x55); // mip3

        let dds = reconstruct_v2_dds(&meta, &padded);
        assert_eq!(&dds[0..4], b"DDS ");
        assert_eq!(&dds[84..88], b"DX10");
        assert_eq!(u32::from_le_bytes(dds[128..132].try_into().unwrap()), 78);
        // Tightly packed payload: 64 + 16 + 16 + 16 = 112 bytes.
        assert_eq!(dds.len(), 148 + 112);
        assert!(dds[148..180].iter().all(|&b| b == 0x11));
        assert!(dds[180..212].iter().all(|&b| b == 0x22));
        assert!(dds[212..228].iter().all(|&b| b == 0x33));
        assert!(dds[228..244].iter().all(|&b| b == 0x44));
        assert!(dds[244..260].iter().all(|&b| b == 0x55));

        let tobj = synthesize_v2_tobj("vehicle/test/tex.tobj", &meta);
        let tobj_str = String::from_utf8(tobj).unwrap();
        assert!(tobj_str.contains("/vehicle/test/tex.dds"));
    }

    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_reads_hashfs_v2_media_and_reconstructs_dds() {
        let install = crate::detect_ets2_installation().expect("detect ETS2");
        let mut vfs = ScsVfs::from_installation_lazy(&install);
        assert!(vfs.lazy_mount_count() >= 4);
        assert_eq!(vfs.open_lazy_count(), 0);

        // Read a real HashFS v2 `.tobj` and its reconstructed `.dds` from `dlc_daf_tuning_pack.scs`.
        let tobj_bytes = vfs
            .read_file("/vehicle/truck/upgrade/windowtrim/daf_xf_euro6/windowtrim_e6.tobj")
            .expect("read tobj")
            .expect("tobj exists");
        let tobj_text = String::from_utf8(tobj_bytes).expect("utf8 synthesized tobj");
        assert!(tobj_text.contains("windowtrim_e6.dds"));

        let dds_bytes = vfs
            .read_file("/vehicle/truck/upgrade/windowtrim/daf_xf_euro6/windowtrim_e6.dds")
            .expect("read reconstructed dds")
            .expect("dds reconstructed");
        assert_eq!(&dds_bytes[0..4], b"DDS ");
        assert_eq!(&dds_bytes[84..88], b"DX10");
        assert_eq!(u32::from_le_bytes(dds_bytes[128..132].try_into().unwrap()), 78);
        // 256x256 BC3 with 9 mips tightly packed = 87,408 bytes + 148 header = 87,556 bytes.
        assert_eq!(dds_bytes.len(), 148 + 87_408);
    }
}
