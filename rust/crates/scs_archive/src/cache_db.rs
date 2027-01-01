//! Local SQLite catalog cache (`rusqlite` bundled) for low-RAM indexed lookups.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use crate::error::ArchiveError;
use crate::sii_def::PaintJobMeta;

/// Bump whenever SQLite table layout or indexing semantics change.
pub const CACHE_SCHEMA_VERSION: u32 = 2;

/// Row written by the indexer into `catalog_items`.
#[derive(Debug, Clone)]
pub struct CatalogItemRecord {
    pub vehicle_kind: String,
    pub brand: String,
    pub category: String,
    pub slot: String,
    pub unit_type: String,
    pub unit_name: String,
    pub data_path: String,
    pub name: String,
    pub price: Option<i64>,
    pub unlock: Option<i32>,
    pub icon: Option<String>,
    pub exterior_model: Option<String>,
    pub source_archive: String,
    pub dlc_name: Option<String>,
    pub is_company_paint: bool,
    pub company_id: Option<String>,
    pub suitable_for: Vec<String>,
    pub conflict_with: Vec<String>,
    pub defaults: Vec<String>,
    pub paint: Option<PaintJobMeta>,
}

/// Row returned from catalog queries and detail lookups.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: i64,
    pub vehicle_kind: String,
    pub brand: String,
    pub category: String,
    pub slot: String,
    pub unit_type: String,
    pub unit_name: String,
    pub data_path: String,
    pub name: String,
    pub price: Option<i64>,
    pub unlock: Option<i32>,
    pub icon: Option<String>,
    pub exterior_model: Option<String>,
    pub source_archive: String,
    pub dlc_name: Option<String>,
    pub is_company_paint: bool,
    pub company_id: Option<String>,
    pub suitable_for: Vec<String>,
    pub conflict_with: Vec<String>,
    pub defaults: Vec<String>,
    pub paint_json: Option<String>,
}

/// Company definition extracted from `/def/company/...`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanyRecord {
    pub company_id: String,
    pub name: String,
    pub sort_name: Option<String>,
    pub trailer_look: Option<String>,
    pub source_archive: String,
}

/// Metadata stored per indexed archive container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveRecord {
    pub name: String,
    pub format: String,
    pub size: u64,
    pub mtime_unix_secs: u64,
    pub is_dlc: bool,
    pub is_mod: bool,
    pub entry_count: u64,
}

/// Query filters and pagination parameters for catalog lookups.
#[derive(Debug, Clone, Default)]
pub struct CatalogQuery {
    pub search: Option<String>,
    pub vehicle_kind: Option<String>,
    pub brand: Option<String>,
    pub category: Option<String>,
    pub slot: Option<String>,
    pub source_archive: Option<String>,
    pub dlc_name: Option<String>,
    pub company_id: Option<String>,
    pub suitable_for: Option<String>,
    /// Brand-scoped compatibility filter (matches `suitable_for` OR items with empty `suitable_for` in the same brand).
    pub compatible_brand: Option<String>,
    pub company_paint_only: bool,
    pub paint_jobs_only: bool,
    pub limit: usize,
    pub offset: usize,
}

/// Paged result set returned by [`CatalogDb::query_items`].
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogPage {
    pub items: Vec<CatalogItem>,
    pub total_count: usize,
    pub limit: usize,
    pub offset: usize,
}

/// Distinct filter facet values for UI dropdowns/chips.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogFacets {
    pub vehicle_kinds: Vec<String>,
    pub brands: Vec<String>,
    pub categories: Vec<String>,
    pub slots: Vec<String>,
    pub dlc_names: Vec<String>,
    pub company_ids: Vec<String>,
}

/// Aggregated statistics persisted for the indexed catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogStats {
    pub db_path: PathBuf,
    pub db_size_bytes: u64,
    pub ets2_dir: String,
    pub mods_dir: Option<String>,
    pub indexed_at_unix: u64,
    pub total_items: usize,
    pub truck_brands: usize,
    pub trailer_brands: usize,
    pub truck_parts: usize,
    pub trailer_parts: usize,
    pub wheel_parts: usize,
    pub paint_jobs: usize,
    pub company_paint_jobs: usize,
    pub companies: usize,
    pub archives_indexed: usize,
    pub dlc_count: usize,
    pub mod_count: usize,
}

/// Cache validity report comparing current archive signatures with SQLite metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheStatus {
    pub exists: bool,
    pub is_valid: bool,
    pub db_path: PathBuf,
    pub db_size_bytes: u64,
    pub indexed_at_unix: Option<u64>,
    pub total_items: usize,
    pub reason: String,
}

/// Read-only handle to the SQLite catalog cache.
pub struct CatalogDb {
    conn: Connection,
    path: PathBuf,
}

impl CatalogDb {
    /// Opens an existing catalog cache in read-only mode.
    pub fn open_readonly(path: impl AsRef<Path>) -> Result<Self, ArchiveError> {
        let path = path.as_ref().to_path_buf();
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        Ok(Self { conn, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Checks whether an on-disk cache matches `ets2_dir`, `mods_dir`, and `signature_json`.
    pub fn check_validity(
        db_path: &Path,
        ets2_dir: &str,
        mods_dir: Option<&str>,
        signature_json: &str,
    ) -> CacheStatus {
        let Ok(meta) = fs::metadata(db_path) else {
            return CacheStatus {
                exists: false,
                is_valid: false,
                db_path: db_path.to_path_buf(),
                db_size_bytes: 0,
                indexed_at_unix: None,
                total_items: 0,
                reason: "cache_missing".to_owned(),
            };
        };

        let Ok(db) = Self::open_readonly(db_path) else {
            return CacheStatus {
                exists: true,
                is_valid: false,
                db_path: db_path.to_path_buf(),
                db_size_bytes: meta.len(),
                indexed_at_unix: None,
                total_items: 0,
                reason: "cache_unreadable".to_owned(),
            };
        };

        let schema_ver = db
            .get_meta("schema_version")
            .ok()
            .flatten()
            .and_then(|s| s.parse::<u32>().ok());
        if schema_ver != Some(CACHE_SCHEMA_VERSION) {
            return CacheStatus {
                exists: true,
                is_valid: false,
                db_path: db_path.to_path_buf(),
                db_size_bytes: meta.len(),
                indexed_at_unix: None,
                total_items: 0,
                reason: "schema_mismatch".to_owned(),
            };
        }

        let stored_dir = db.get_meta("ets2_dir").ok().flatten().unwrap_or_default();
        let stored_mods = db.get_meta("mods_dir").ok().flatten();
        let stored_sig = db
            .get_meta("archive_signature")
            .ok()
            .flatten()
            .unwrap_or_default();
        let indexed_at_unix = db
            .get_meta("indexed_at_unix")
            .ok()
            .flatten()
            .and_then(|s| s.parse::<u64>().ok());
        let total_items: usize = db
            .conn
            .query_row("SELECT COUNT(*) FROM catalog_items", [], |r| r.get::<_, i64>(0))
            .map(|c| c.max(0) as usize)
            .unwrap_or(0);

        let dir_matches = stored_dir.eq_ignore_ascii_case(ets2_dir);
        let mods_matches = match (stored_mods.as_deref(), mods_dir) {
            (None, None) | (Some(""), None) | (None, Some("")) => true,
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        };
        let sig_matches = stored_sig == signature_json;

        let (is_valid, reason) = if !dir_matches {
            (false, "install_dir_changed".to_owned())
        } else if !mods_matches {
            (false, "mods_dir_changed".to_owned())
        } else if !sig_matches {
            (false, "archive_signature_changed".to_owned())
        } else {
            (true, "up_to_date".to_owned())
        };

        CacheStatus {
            exists: true,
            is_valid,
            db_path: db_path.to_path_buf(),
            db_size_bytes: meta.len(),
            indexed_at_unix,
            total_items,
            reason,
        }
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>, ArchiveError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    /// Computes summary counts across the indexed catalog.
    pub fn get_stats(&self) -> Result<CatalogStats, ArchiveError> {
        let db_size_bytes = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let ets2_dir = self.get_meta("ets2_dir")?.unwrap_or_default();
        let mods_dir = self.get_meta("mods_dir")?.filter(|s| !s.is_empty());
        let indexed_at_unix = self
            .get_meta("indexed_at_unix")?
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);

        let count_sql = |sql: &str| -> Result<usize, ArchiveError> {
            let v: i64 = self.conn.query_row(sql, [], |r| r.get(0))?;
            Ok(v.max(0) as usize)
        };

        Ok(CatalogStats {
            db_path: self.path.clone(),
            db_size_bytes,
            ets2_dir,
            mods_dir,
            indexed_at_unix,
            total_items: count_sql("SELECT COUNT(*) FROM catalog_items")?,
            truck_brands: count_sql(
                "SELECT COUNT(DISTINCT brand) FROM catalog_items WHERE vehicle_kind = 'truck' AND brand != ''",
            )?,
            trailer_brands: count_sql(
                "SELECT COUNT(DISTINCT brand) FROM catalog_items WHERE vehicle_kind IN ('trailer_owned', 'trailer') AND brand != ''",
            )?,
            truck_parts: count_sql(
                "SELECT COUNT(*) FROM catalog_items WHERE vehicle_kind = 'truck'",
            )?,
            trailer_parts: count_sql(
                "SELECT COUNT(*) FROM catalog_items WHERE vehicle_kind IN ('trailer_owned', 'trailer')",
            )?,
            wheel_parts: count_sql(
                "SELECT COUNT(*) FROM catalog_items WHERE vehicle_kind = 'wheel'",
            )?,
            paint_jobs: count_sql(
                "SELECT COUNT(*) FROM catalog_items WHERE slot = 'paint_job' OR category = 'paint_job' OR is_company_paint = 1",
            )?,
            company_paint_jobs: count_sql(
                "SELECT COUNT(*) FROM catalog_items WHERE is_company_paint = 1",
            )?,
            companies: count_sql("SELECT COUNT(*) FROM companies")?,
            archives_indexed: count_sql("SELECT COUNT(*) FROM archives")?,
            dlc_count: count_sql("SELECT COUNT(*) FROM archives WHERE is_dlc = 1")?,
            mod_count: count_sql("SELECT COUNT(*) FROM archives WHERE is_mod = 1")?,
        })
    }

    /// Returns distinct values for filter selectors, optionally scoped by `vehicle_kind`.
    pub fn get_facets(&self, vehicle_kind: Option<&str>) -> Result<CatalogFacets, ArchiveError> {
        let collect = |sql: &str, bind: Option<&str>| -> Result<Vec<String>, ArchiveError> {
            let mut stmt = self.conn.prepare(sql)?;
            let mut out = Vec::new();
            let mut rows = match bind {
                Some(b) => stmt.query([b])?,
                None => stmt.query([])?,
            };
            while let Some(row) = rows.next()? {
                let s: String = row.get(0)?;
                if !s.is_empty() {
                    out.push(s);
                }
            }
            Ok(out)
        };

        let vehicle_kinds = collect(
            "SELECT DISTINCT vehicle_kind FROM catalog_items ORDER BY vehicle_kind",
            None,
        )?;
        let (brands, categories, slots) = if let Some(kind) = vehicle_kind {
            (
                collect(
                    "SELECT DISTINCT brand FROM catalog_items WHERE vehicle_kind = ?1 ORDER BY brand",
                    Some(kind),
                )?,
                collect(
                    "SELECT DISTINCT category FROM catalog_items WHERE vehicle_kind = ?1 ORDER BY category",
                    Some(kind),
                )?,
                collect(
                    "SELECT DISTINCT slot FROM catalog_items WHERE vehicle_kind = ?1 ORDER BY slot",
                    Some(kind),
                )?,
            )
        } else {
            (
                collect(
                    "SELECT DISTINCT brand FROM catalog_items ORDER BY brand",
                    None,
                )?,
                collect(
                    "SELECT DISTINCT category FROM catalog_items ORDER BY category",
                    None,
                )?,
                collect(
                    "SELECT DISTINCT slot FROM catalog_items ORDER BY slot",
                    None,
                )?,
            )
        };
        let dlc_names = collect(
            "SELECT DISTINCT dlc_name FROM catalog_items WHERE dlc_name IS NOT NULL AND dlc_name != '' ORDER BY dlc_name",
            None,
        )?;
        let company_ids = collect(
            "SELECT company_id FROM companies ORDER BY company_id",
            None,
        )?;

        Ok(CatalogFacets {
            vehicle_kinds,
            brands,
            categories,
            slots,
            dlc_names,
            company_ids,
        })
    }

    /// Runs a filtered, paginated catalog query directly against SQLite.
    pub fn query_items(&self, query: &CatalogQuery) -> Result<CatalogPage, ArchiveError> {
        let mut clauses: Vec<String> = Vec::new();
        let mut binds: Vec<Value> = Vec::new();

        if let Some(ref kind) = query.vehicle_kind
            && !kind.is_empty()
        {
            if kind == "trailer_any" {
                clauses.push("c.vehicle_kind IN ('trailer_owned', 'trailer')".to_owned());
            } else {
                clauses.push("c.vehicle_kind = ?".to_owned());
                binds.push(Value::Text(kind.clone()));
            }
        }
        if let Some(ref brand) = query.brand
            && !brand.is_empty()
        {
            clauses.push("c.brand = ?".to_owned());
            binds.push(Value::Text(brand.clone()));
        }
        if let Some(ref category) = query.category
            && !category.is_empty()
        {
            clauses.push("c.category = ?".to_owned());
            binds.push(Value::Text(category.clone()));
        }
        if let Some(ref slot) = query.slot
            && !slot.is_empty()
        {
            clauses.push("c.slot = ?".to_owned());
            binds.push(Value::Text(slot.clone()));
        }
        if let Some(ref src) = query.source_archive
            && !src.is_empty()
        {
            clauses.push("c.source_archive = ?".to_owned());
            binds.push(Value::Text(src.clone()));
        }
        if let Some(ref dlc) = query.dlc_name
            && !dlc.is_empty()
        {
            clauses.push("c.dlc_name = ?".to_owned());
            binds.push(Value::Text(dlc.clone()));
        }
        if let Some(ref cid) = query.company_id
            && !cid.is_empty()
        {
            clauses.push("c.company_id = ?".to_owned());
            binds.push(Value::Text(cid.clone()));
        }
        if query.company_paint_only {
            clauses.push("c.is_company_paint = 1".to_owned());
        }
        if query.paint_jobs_only {
            clauses.push("(c.slot = 'paint_job' OR c.category = 'paint_job' OR c.is_company_paint = 1)".to_owned());
        }
        if let Some(ref target) = query.suitable_for
            && !target.is_empty()
        {
            clauses.push(
                "EXISTS (SELECT 1 FROM item_suitability s WHERE s.item_id = c.id AND (s.target = ? OR s.target LIKE ?))"
                    .to_owned(),
            );
            let lower = target.to_ascii_lowercase();
            binds.push(Value::Text(lower.clone()));
            binds.push(Value::Text(format!("%{lower}%")));
        }
        if let Some(ref compat_brand) = query.compatible_brand
            && !compat_brand.trim().is_empty()
        {
            let lower = compat_brand.trim().to_ascii_lowercase();
            let pattern = format!("%{lower}%");
            clauses.push(
                "(lower(c.brand) = ? OR lower(c.brand) LIKE ? OR EXISTS (SELECT 1 FROM item_suitability s WHERE s.item_id = c.id AND s.target LIKE ?))"
                    .to_owned(),
            );
            binds.push(Value::Text(lower));
            binds.push(Value::Text(pattern.clone()));
            binds.push(Value::Text(pattern));
        }
        if let Some(ref raw_search) = query.search {
            let needle = raw_search.trim().to_ascii_lowercase();
            if !needle.is_empty() {
                for term in needle.split_whitespace() {
                    clauses.push("c.search_text LIKE ?".to_owned());
                    binds.push(Value::Text(format!("%{term}%")));
                }
            }
        }

        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM catalog_items c {where_sql}");
        let total_count: usize = self
            .conn
            .query_row(&count_sql, params_from_iter(binds.iter()), |r| {
                r.get::<_, i64>(0)
            })?
            .max(0) as usize;

        let limit = query.limit.clamp(1, 500);
        let offset = query.offset;

        let select_sql = format!(
            "SELECT c.id, c.vehicle_kind, c.brand, c.category, c.slot, c.unit_type, c.unit_name,
                    c.data_path, c.name, c.price, c.unlock, c.icon, c.exterior_model,
                    c.source_archive, c.dlc_name, c.is_company_paint, c.company_id,
                    c.suitable_for_json, c.conflict_with_json, c.defaults_json, c.paint_json
             FROM catalog_items c
             {where_sql}
             ORDER BY c.vehicle_kind, c.brand, c.slot, c.data_path
             LIMIT ? OFFSET ?"
        );
        let mut page_binds = binds;
        page_binds.push(Value::Integer(limit as i64));
        page_binds.push(Value::Integer(offset as i64));

        let mut stmt = self.conn.prepare(&select_sql)?;
        let rows = stmt.query_map(params_from_iter(page_binds.iter()), map_catalog_row)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }

        Ok(CatalogPage {
            items,
            total_count,
            limit,
            offset,
        })
    }

    /// Looks up a single item by exact canonical `data_path`.
    pub fn get_item_by_path(&self, data_path: &str) -> Result<Option<CatalogItem>, ArchiveError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, vehicle_kind, brand, category, slot, unit_type, unit_name,
                    data_path, name, price, unlock, icon, exterior_model,
                    source_archive, dlc_name, is_company_paint, company_id,
                    suitable_for_json, conflict_with_json, defaults_json, paint_json
             FROM catalog_items
             WHERE data_path = ?1
             LIMIT 1",
        )?;
        let mut rows = stmt.query([data_path])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_catalog_row(row)?))
        } else {
            Ok(None)
        }
    }

    /// Lists indexed companies from `/def/company/...`, optionally filtered by substring.
    pub fn list_companies(&self, search: Option<&str>) -> Result<Vec<CompanyRecord>, ArchiveError> {
        let needle = search
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());

        let (sql, binds): (&str, Vec<String>) = match needle {
            Some(q) => {
                let pat = format!("%{q}%");
                (
                    "SELECT company_id, name, sort_name, trailer_look, source_archive
                     FROM companies
                     WHERE lower(company_id) LIKE ?1 OR lower(name) LIKE ?1
                     ORDER BY company_id",
                    vec![pat],
                )
            }
            None => (
                "SELECT company_id, name, sort_name, trailer_look, source_archive
                 FROM companies
                 ORDER BY company_id",
                Vec::new(),
            ),
        };

        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query(params_from_iter(binds.iter()))?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(CompanyRecord {
                company_id: row.get(0)?,
                name: row.get(1)?,
                sort_name: row.get(2)?,
                trailer_look: row.get(3)?,
                source_archive: row.get(4)?,
            });
        }
        Ok(out)
    }
}

/// Streaming writer that constructs a brand-new cache in a temporary file and atomically commits it.
pub struct CatalogDbWriter {
    conn: Connection,
    final_path: PathBuf,
    temp_path: PathBuf,
    finished: bool,
}

impl CatalogDbWriter {
    pub fn create(final_path: impl AsRef<Path>) -> Result<Self, ArchiveError> {
        let final_path = final_path.as_ref().to_path_buf();
        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp_path = final_path.with_extension("sqlite.tmp");
        let _ = fs::remove_file(&temp_path);

        let conn = Connection::open(&temp_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = OFF;
             PRAGMA synchronous = OFF;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -16384;

             CREATE TABLE meta (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );

             CREATE TABLE archives (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 format TEXT NOT NULL,
                 size INTEGER NOT NULL,
                 mtime INTEGER NOT NULL,
                 is_dlc INTEGER NOT NULL,
                 is_mod INTEGER NOT NULL,
                 entry_count INTEGER NOT NULL
             );

             CREATE TABLE companies (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 company_id TEXT NOT NULL UNIQUE,
                 name TEXT NOT NULL,
                 sort_name TEXT,
                 trailer_look TEXT,
                 source_archive TEXT NOT NULL
             );

             CREATE TABLE catalog_items (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 vehicle_kind TEXT NOT NULL,
                 brand TEXT NOT NULL,
                 category TEXT NOT NULL,
                 slot TEXT NOT NULL,
                 unit_type TEXT NOT NULL,
                 unit_name TEXT NOT NULL,
                 data_path TEXT NOT NULL UNIQUE,
                 name TEXT NOT NULL,
                 price INTEGER,
                 unlock INTEGER,
                 icon TEXT,
                 exterior_model TEXT,
                 source_archive TEXT NOT NULL,
                 dlc_name TEXT,
                 is_company_paint INTEGER NOT NULL DEFAULT 0,
                 company_id TEXT,
                 suitable_for_json TEXT NOT NULL,
                 conflict_with_json TEXT NOT NULL,
                 defaults_json TEXT NOT NULL,
                 paint_json TEXT,
                 search_text TEXT NOT NULL
             );

             CREATE TABLE item_suitability (
                 item_id INTEGER NOT NULL,
                 target TEXT NOT NULL
             );

             CREATE TABLE item_conflicts (
                 item_id INTEGER NOT NULL,
                 target TEXT NOT NULL
             );",
        )?;

        Ok(Self {
            conn,
            final_path,
            temp_path,
            finished: false,
        })
    }

    pub fn write_metadata(
        &mut self,
        ets2_dir: &str,
        mods_dir: Option<&str>,
        signature_json: &str,
    ) -> Result<(), ArchiveError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let pairs = [
            ("schema_version", CACHE_SCHEMA_VERSION.to_string()),
            ("ets2_dir", ets2_dir.to_owned()),
            ("mods_dir", mods_dir.unwrap_or("").to_owned()),
            ("archive_signature", signature_json.to_owned()),
            ("indexed_at_unix", now.to_string()),
        ];
        let mut stmt = self
            .conn
            .prepare("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)")?;
        for (k, v) in pairs {
            stmt.execute(params![k, v])?;
        }
        Ok(())
    }

    pub fn insert_archives(&mut self, archives: &[ArchiveRecord]) -> Result<(), ArchiveError> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO archives (name, format, size, mtime, is_dlc, is_mod, entry_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for a in archives {
                stmt.execute(params![
                    a.name,
                    a.format,
                    a.size as i64,
                    a.mtime_unix_secs as i64,
                    i32::from(a.is_dlc),
                    i32::from(a.is_mod),
                    a.entry_count as i64,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn insert_companies_batch(&mut self, companies: &[CompanyRecord]) -> Result<(), ArchiveError> {
        if companies.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR REPLACE INTO companies (company_id, name, sort_name, trailer_look, source_archive)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for c in companies {
                stmt.execute(params![
                    c.company_id,
                    c.name,
                    c.sort_name,
                    c.trailer_look,
                    c.source_archive,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn insert_items_batch(&mut self, items: &[CatalogItemRecord]) -> Result<(), ArchiveError> {
        if items.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut del_suit = tx.prepare_cached("DELETE FROM item_suitability WHERE item_id = ?1")?;
            let mut del_conf = tx.prepare_cached("DELETE FROM item_conflicts WHERE item_id = ?1")?;
            let mut get_id =
                tx.prepare_cached("SELECT id FROM catalog_items WHERE data_path = ?1")?;
            let mut upsert = tx.prepare_cached(
                "INSERT INTO catalog_items (
                     vehicle_kind, brand, category, slot, unit_type, unit_name,
                     data_path, name, price, unlock, icon, exterior_model,
                     source_archive, dlc_name, is_company_paint, company_id,
                     suitable_for_json, conflict_with_json, defaults_json, paint_json, search_text
                 ) VALUES (
                     ?1, ?2, ?3, ?4, ?5, ?6,
                     ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16,
                     ?17, ?18, ?19, ?20, ?21
                 )
                 ON CONFLICT(data_path) DO UPDATE SET
                     vehicle_kind = excluded.vehicle_kind,
                     brand = excluded.brand,
                     category = excluded.category,
                     slot = excluded.slot,
                     unit_type = excluded.unit_type,
                     unit_name = excluded.unit_name,
                     name = excluded.name,
                     price = excluded.price,
                     unlock = excluded.unlock,
                     icon = excluded.icon,
                     exterior_model = excluded.exterior_model,
                     source_archive = excluded.source_archive,
                     dlc_name = excluded.dlc_name,
                     is_company_paint = excluded.is_company_paint,
                     company_id = excluded.company_id,
                     suitable_for_json = excluded.suitable_for_json,
                     conflict_with_json = excluded.conflict_with_json,
                     defaults_json = excluded.defaults_json,
                     paint_json = excluded.paint_json,
                     search_text = excluded.search_text",
            )?;
            let mut ins_suit = tx.prepare_cached(
                "INSERT INTO item_suitability (item_id, target) VALUES (?1, ?2)",
            )?;
            let mut ins_conf = tx.prepare_cached(
                "INSERT INTO item_conflicts (item_id, target) VALUES (?1, ?2)",
            )?;

            for item in items {
                let suitable_json = serde_json::to_string(&item.suitable_for)?;
                let conflict_json = serde_json::to_string(&item.conflict_with)?;
                let defaults_json = serde_json::to_string(&item.defaults)?;
                let paint_json = match &item.paint {
                    Some(p) if !p.is_empty() => Some(serde_json::to_string(p)?),
                    _ => None,
                };
                let search_text = build_search_text(item);

                let existing_id: Option<i64> = match get_id.query_row([&item.data_path], |r| r.get(0)) {
                    Ok(id) => Some(id),
                    Err(rusqlite::Error::QueryReturnedNoRows) => None,
                    Err(e) => return Err(e.into()),
                };

                upsert.execute(params![
                    item.vehicle_kind,
                    item.brand,
                    item.category,
                    item.slot,
                    item.unit_type,
                    item.unit_name,
                    item.data_path,
                    item.name,
                    item.price,
                    item.unlock,
                    item.icon,
                    item.exterior_model,
                    item.source_archive,
                    item.dlc_name,
                    i32::from(item.is_company_paint),
                    item.company_id,
                    suitable_json,
                    conflict_json,
                    defaults_json,
                    paint_json,
                    search_text,
                ])?;

                let item_id: i64 = if let Some(id) = existing_id {
                    del_suit.execute([id])?;
                    del_conf.execute([id])?;
                    id
                } else {
                    tx.last_insert_rowid()
                };
                for target in &item.suitable_for {
                    ins_suit.execute(params![item_id, target.to_ascii_lowercase()])?;
                }
                for target in &item.conflict_with {
                    ins_conf.execute(params![item_id, target.to_ascii_lowercase()])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Creates query indexes, flushes the temp database, and atomically swaps it into place.
    pub fn finish(mut self) -> Result<PathBuf, ArchiveError> {
        self.conn.execute_batch(
            "CREATE INDEX idx_items_filter ON catalog_items(vehicle_kind, brand, category, slot);
             CREATE INDEX idx_items_slot ON catalog_items(slot);
             CREATE INDEX idx_items_source ON catalog_items(source_archive);
             CREATE INDEX idx_items_dlc ON catalog_items(dlc_name);
             CREATE INDEX idx_items_company_paint ON catalog_items(is_company_paint, company_id);
             CREATE INDEX idx_suit_target ON item_suitability(target, item_id);
             CREATE INDEX idx_suit_item ON item_suitability(item_id);
             CREATE INDEX idx_conf_item ON item_conflicts(item_id);
             ANALYZE;
             PRAGMA optimize;",
        )?;
        // Force close connection before Windows rename.
        let temp_path = self.temp_path.clone();
        let final_path = self.final_path.clone();
        self.finished = true;
        drop(self);

        if final_path.exists() {
            let _ = fs::remove_file(&final_path);
        }
        fs::rename(&temp_path, &final_path)?;
        Ok(final_path)
    }
}

impl Drop for CatalogDbWriter {
    fn drop(&mut self) {
        if !self.finished {
            // Best-effort cleanup of incomplete temporary database file.
            let _ = fs::remove_file(&self.temp_path);
        }
    }
}

fn build_search_text(item: &CatalogItemRecord) -> String {
    let mut s = String::with_capacity(
        item.data_path.len()
            + item.name.len()
            + item.unit_name.len()
            + item.brand.len()
            + item.slot.len()
            + 32,
    );
    s.push_str(&item.vehicle_kind);
    s.push(' ');
    s.push_str(&item.brand);
    s.push(' ');
    s.push_str(&item.category);
    s.push(' ');
    s.push_str(&item.slot);
    s.push(' ');
    s.push_str(&item.unit_name);
    s.push(' ');
    s.push_str(&item.name);
    s.push(' ');
    s.push_str(&item.data_path);
    s.push(' ');
    s.push_str(&item.source_archive);
    if let Some(ref dlc) = item.dlc_name {
        s.push(' ');
        s.push_str(dlc);
    }
    if let Some(ref cid) = item.company_id {
        s.push(' ');
        s.push_str(cid);
    }
    s.to_ascii_lowercase()
}

fn map_catalog_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CatalogItem> {
    let suit_json: String = row.get(17)?;
    let conf_json: String = row.get(18)?;
    let def_json: String = row.get(19)?;
    Ok(CatalogItem {
        id: row.get(0)?,
        vehicle_kind: row.get(1)?,
        brand: row.get(2)?,
        category: row.get(3)?,
        slot: row.get(4)?,
        unit_type: row.get(5)?,
        unit_name: row.get(6)?,
        data_path: row.get(7)?,
        name: row.get(8)?,
        price: row.get(9)?,
        unlock: row.get(10)?,
        icon: row.get(11)?,
        exterior_model: row.get(12)?,
        source_archive: row.get(13)?,
        dlc_name: row.get(14)?,
        is_company_paint: row.get::<_, i32>(15)? != 0,
        company_id: row.get(16)?,
        suitable_for: serde_json::from_str(&suit_json).unwrap_or_default(),
        conflict_with: serde_json::from_str(&conf_json).unwrap_or_default(),
        defaults: serde_json::from_str(&def_json).unwrap_or_default(),
        paint_json: row.get(20)?,
    })
}
