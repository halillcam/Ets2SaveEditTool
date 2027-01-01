//! Native Rust reader for SCS HashFS v1, HashFS v2 (ETS2 1.50+), and ZIP archives.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;
use zip::ZipArchive;

use crate::cityhash::{hash_scs_path, normalize_scs_path};
use crate::error::ArchiveError;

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

/// Layered virtual filesystem combining base game archives, DLCs, and mods.
///
/// Later mounted archives take priority over earlier ones when resolving files.
pub struct ScsVfs {
    mounts: Vec<ScsArchive>,
}

impl ScsVfs {
    pub fn new() -> Self {
        Self { mounts: Vec::new() }
    }

    pub fn mount(&mut self, archive: ScsArchive) {
        self.mounts.push(archive);
    }

    pub fn mounts(&self) -> &[ScsArchive] {
        &self.mounts
    }

    pub fn mounts_mut(&mut self) -> &mut [ScsArchive] {
        &mut self.mounts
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

const V2_META_PLAIN: u8 = 0x80;
const V2_META_DIRECTORY: u8 = 0x81;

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
            other => Err(ArchiveError::UnsupportedCompression {
                path: path.to_path_buf(),
                compression: other,
            }),
        }
    }

    fn read_file(&mut self, norm_path: &str, path: &Path) -> Result<Option<Vec<u8>>, ArchiveError> {
        let Some(entry) = self.find_entry(norm_path) else {
            return Ok(None);
        };
        if (entry.flags & 1) != 0 {
            return Ok(None);
        }
        let Some((compression, comp_size, uncomp_size, offset)) =
            self.locate_payload(entry, V2_META_PLAIN)
        else {
            return Ok(None);
        };
        self.read_payload(compression, comp_size, uncomp_size, offset, path)
            .map(Some)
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
}
