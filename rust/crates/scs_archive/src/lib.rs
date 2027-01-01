//! HashFS v1/v2 + ZIP archive reader, Steam ETS2 locator, and SQLite catalog indexer.

pub mod cache_db;
pub mod cityhash;
pub mod error;
pub mod gdeflate;
pub mod hashfs;
pub mod icons;
pub mod indexer;
pub mod presets;
pub mod sii_def;
pub mod steam;

pub use cache_db::{
    CACHE_SCHEMA_VERSION, CacheStatus, CatalogDb, CatalogDbWriter, CatalogFacets, CatalogItem,
    CatalogItemRecord, CatalogPage, CatalogQuery, CatalogStats, CompanyRecord,
};
pub use cityhash::{cityhash64, hash_scs_path, normalize_scs_path};
pub use error::ArchiveError;
pub use hashfs::{DirListing, HashFsVersion, ScsArchive, ScsVfs};
pub use icons::{
    DEFAULT_ICON_CACHE_BUDGET_BYTES, IconCache, IconCacheStats, MAX_ICON_HEIGHT, MAX_ICON_WIDTH,
    decode_dds_to_rgba8, downsample_rgba8, encode_rgba_png, load_catalog_icon_png,
    sanitize_icon_key,
};
pub use indexer::{IndexProgress, build_or_reuse_catalog};
pub use presets::{
    HybridPreset, PRESET_SCHEMA_VERSION, PresetCollection, PresetPaint, PresetPart,
    default_presets_dir, load_presets_from_dir, load_presets_from_file,
    parse_preset_collection_json, save_presets_to_file, validate_collection, validate_preset,
};
pub use sii_def::{PaintJobMeta, ParsedDefUnit, parse_def_text, parse_def_with_includes};
pub use steam::{
    ArchiveDescriptor, ArchiveRole, ETS2_APP_ID, Ets2Installation, default_cache_db_path,
    detect_ets2_installation, parse_appmanifest_installdir, parse_library_folders_vdf,
    validate_ets2_directory,
};

/// Returns the supported container formats.
pub const fn supported_versions() -> [HashFsVersion; 3] {
    [HashFsVersion::V1, HashFsVersion::V2, HashFsVersion::Zip]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashfs::test_helpers::{
        build_synthetic_hashfs_v1, build_synthetic_hashfs_v2, build_synthetic_zip,
    };
    use std::fs;
    use std::path::Path;

    #[test]
    fn reports_v1_v2_and_zip_support() {
        assert_eq!(
            supported_versions(),
            [HashFsVersion::V1, HashFsVersion::V2, HashFsVersion::Zip]
        );
    }

    #[test]
    fn end_to_end_synthetic_index_cache_reuse_and_queries() {
        let install_dir = tempfile::tempdir().unwrap();
        let mods_dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache_db = cache_dir.path().join("catalog.sqlite");

        fs::write(
            install_dir.path().join("base.scs"),
            build_synthetic_hashfs_v1(&[(
                "def/vehicle/truck/volvo.fh16/data.sii",
                br#"SiiNunit
{
accessory_truck_data : vehicle.volvo.fh16
{
    name: "Volvo FH16"
}
}"#,
            )]),
        )
        .unwrap();

        fs::write(
            install_dir.path().join("def.scs"),
            build_synthetic_hashfs_v2(&[
                (
                    "def/vehicle/truck/volvo.fh16/accessory/b_grill/shape1.sii",
                    br#"SiiNunit
{
accessory_addon_data : shape1.volvo.fh16.b_grill
{
    name: "Chrome Grill"
    price: 3500
    unlock: 6
    icon: "b_grill/shape1"
    exterior_model: "/vehicle/truck/upgrade/b_grill/shape1.pmd"
    suitable_for[]: "l2h3.volvo.fh16.cabin"
    conflict_with[]: "shape2.volvo.fh16.b_grill"
}
}"#,
                ),
                (
                    "def/vehicle/truck/volvo.fh16/accessory/f_intake_cab/stock.sii",
                    br#"SiiNunit
{
accessory_addon_data : stock.volvo.fh16.f_intake_cab
{
    name: "Stock Intake"
    price: 1200
}
}"#,
                ),
                (
                    "def/vehicle/addon_hookups/lights.sui",
                    br#"accessory_hookup_data : smalllight7.addon_hookup
{
    name: "Small Light 7"
    model: "/vehicle/truck/upgrade/smalllight/smalllight_07.pmd"
}
accessory_hookup_data : lumen.addon_hookup
{
    name: "Lumen Mark I"
    model: "/vehicle/truck/upgrade/beacon/lumen.pmd"
}"#,
                ),
                (
                    "def/vehicle/truck/volvo.fh16/paint_job/metallic1.sii",
                    br#"SiiNunit
{
accessory_paint_job_data : metallic1.volvo.fh16.paint_job
{
    name: "Ocean Flip"
    price: 11000
    flipflake: true
    base_color: (0.02, 0.1, 0.4)
    flake_color: (0.2, 0.4, 0.9)
    mask_r_color: (1, 0, 0)
}
}"#,
                ),
                (
                    "def/vehicle/trailer/krone_cool/company_paint_job/acme.sii",
                    br#"SiiNunit
{
accessory_paint_job_data : acme.krone.paint_job
{
    airbrush: true
    paint_job_mask: "/vehicle/trailer_eu/company/acme.tobj"
}
}"#,
                ),
                (
                    "def/company/acme.sui",
                    br#"company_permanent: company.permanent.acme
{
    name: "ACME Logistics"
    sort_name: "acme"
    trailer_look: acme
}"#,
                ),
            ]),
        )
        .unwrap();

        fs::write(
            install_dir.path().join("dlc_daf_tuning_pack.scs"),
            build_synthetic_hashfs_v2(&[(
                "def/vehicle/truck/daf.xf/accessory/b_grill/daf_bar.sii",
                br#"SiiNunit
{
accessory_addon_data : daf_bar.daf.xf.b_grill
{
    name: "DAF Grill Bar"
    price: 2200
}
}"#,
            )]),
        )
        .unwrap();

        fs::write(
            mods_dir.path().join("custom_wheel.zip"),
            build_synthetic_zip(&[(
                "def/vehicle/f_tire/custom_t.sii",
                br#"SiiNunit
{
accessory_wheel_data : custom_t.ftire
{
    name: "Mod Tire"
    price: 900
}
}"#,
            )]),
        )
        .unwrap();

        let install =
            validate_ets2_directory(install_dir.path(), Some(mods_dir.path()), "test").unwrap();
        let mut stages = Vec::new();
        let stats = build_or_reuse_catalog(&install, &cache_db, false, |p| {
            stages.push(p.stage);
        })
        .unwrap();

        assert!(stages.contains(&"indexing".to_owned()));
        assert_eq!(stats.total_items, 9);
        assert_eq!(stats.company_paint_jobs, 1);
        assert_eq!(stats.companies, 1);
        assert_eq!(stats.dlc_count, 1);
        assert_eq!(stats.mod_count, 1);
        assert_eq!(stats.wheel_parts, 1);

        // Second run must hit cache without re-indexing.
        let mut reuse_stages = Vec::new();
        let stats2 = build_or_reuse_catalog(&install, &cache_db, false, |p| {
            reuse_stages.push(p.stage);
        })
        .unwrap();
        assert_eq!(reuse_stages, vec!["cache_hit".to_owned()]);
        assert_eq!(stats2.total_items, stats.total_items);

        let db = CatalogDb::open_readonly(&cache_db).unwrap();
        let page = db
            .query_items(&CatalogQuery {
                suitable_for: Some("l2h3.volvo.fh16.cabin".to_owned()),
                limit: 20,
                offset: 0,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(page.total_count, 1);
        assert_eq!(page.items[0].name, "Chrome Grill");

        let comp_paints = db
            .query_items(&CatalogQuery {
                company_paint_only: true,
                limit: 20,
                offset: 0,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(comp_paints.total_count, 1);
        assert_eq!(comp_paints.items[0].company_id.as_deref(), Some("acme"));

        let companies = db.list_companies(Some("acme")).unwrap();
        assert_eq!(companies.len(), 1);
        assert_eq!(companies[0].name, "ACME Logistics");

        let facets = db.get_facets(Some("truck")).unwrap();
        assert!(facets.brands.contains(&"volvo.fh16".to_owned()));
        assert!(facets.brands.contains(&"daf.xf".to_owned()));
        assert!(facets.dlc_names.contains(&"dlc_daf_tuning_pack".to_owned()));

        // Verify compatible_brand keeps items with empty suitable_for AND matching suitable_for.
        let compat_intake = db
            .query_items(&CatalogQuery {
                vehicle_kind: Some("truck".to_owned()),
                slot: Some("f_intake_cab".to_owned()),
                compatible_brand: Some("volvo.fh16".to_owned()),
                limit: 20,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(compat_intake.total_count, 1);
        assert_eq!(compat_intake.items[0].name, "Stock Intake");

        // Verify multi-unit addon_hookup .sui file indexed every hookup separately.
        let hookups = db
            .query_items(&CatalogQuery {
                slot: Some("addon_hookup".to_owned()),
                limit: 20,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(hookups.total_count, 2);

        // Verify trailer_any includes company_paint_job trailers.
        let trailers = db
            .query_items(&CatalogQuery {
                vehicle_kind: Some("trailer_any".to_owned()),
                limit: 20,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(trailers.total_count, 1);
    }

    #[test]
    #[ignore = "requires local ETS2 installation; verifies Phase 5 Priority #0 slots & hookups"]
    fn live_ets2_phase5_catalog_slot_matrix() {
        let install = detect_ets2_installation().expect("detect ETS2");
        let cache_path = std::env::var("ETS2_PHASE5_CACHE_DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| default_cache_db_path());
        let stats = build_or_reuse_catalog(&install, &cache_path, false, |_| {}).expect("index");
        let db = CatalogDb::open_readonly(&cache_path).expect("open db");
        println!(
            "PHASE5_DB path={} total={} truck_brands={} trailer_brands={} wheels={} company_paints={}",
            stats.db_path.display(),
            stats.total_items,
            stats.truck_brands,
            stats.trailer_brands,
            stats.wheel_parts,
            stats.company_paint_jobs
        );
        for slot in ["f_intake_cab", "b_grill", "r_grill", "sunshld", "f_mudflap"] {
            let compat = db
                .query_items(&CatalogQuery {
                    vehicle_kind: Some("truck".to_owned()),
                    slot: Some(slot.to_owned()),
                    compatible_brand: Some("volvo.fh_2021".to_owned()),
                    limit: 50,
                    ..Default::default()
                })
                .expect("compat query");
            let hybrid = db
                .query_items(&CatalogQuery {
                    vehicle_kind: Some("truck".to_owned()),
                    slot: Some(slot.to_owned()),
                    limit: 50,
                    ..Default::default()
                })
                .expect("hybrid query");
            let distinct_brands: std::collections::BTreeSet<_> =
                hybrid.items.iter().map(|i| i.brand.as_str()).collect();
            println!(
                "PHASE5_SLOT slot={} compat_volvo={} hybrid_total={} sample_brands={}",
                slot,
                compat.total_count,
                hybrid.total_count,
                distinct_brands.len()
            );
            assert!(compat.total_count > 0, "expected compatible parts for {slot}");
            assert!(hybrid.total_count >= compat.total_count, "hybrid must be >= compat for {slot}");
        }
        let tires = db
            .query_items(&CatalogQuery {
                vehicle_kind: Some("wheel".to_owned()),
                slot: Some("f_tire".to_owned()),
                limit: 50,
                ..Default::default()
            })
            .expect("tire query");
        let hookups = db
            .query_items(&CatalogQuery {
                slot: Some("addon_hookup".to_owned()),
                limit: 50,
                ..Default::default()
            })
            .expect("hookup query");
        println!(
            "PHASE5_EXTRA f_tire={} addon_hookups={}",
            tires.total_count, hookups.total_count
        );
        assert!(tires.total_count > 0, "expected f_tire items");
        assert!(hookups.total_count > 20, "expected addon_hookup items");
    }

    /// Live validation test against a locally installed ETS2 copy (ignored in CI).
    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_full_index_benchmark() {
        let start = std::time::Instant::now();
        let install = detect_ets2_installation().expect("detect ETS2");
        let cache_dir = tempfile::tempdir().unwrap();
        let cache_path = cache_dir.path().join("catalog.sqlite");
        let stats = build_or_reuse_catalog(&install, &cache_path, true, |_| {}).expect("index");
        let elapsed = start.elapsed();

        let reuse_start = std::time::Instant::now();
        let mut reuse_stage = String::new();
        let _ = build_or_reuse_catalog(&install, &cache_path, false, |p| {
            reuse_stage = p.stage;
        })
        .expect("cache reuse");
        let reuse_elapsed = reuse_start.elapsed();

        let db = CatalogDb::open_readonly(&cache_path).expect("open db");
        let q_start = std::time::Instant::now();
        let sample_search = db
            .query_items(&CatalogQuery {
                search: Some("volvo b_grill".to_owned()),
                limit: 50,
                offset: 0,
                ..Default::default()
            })
            .expect("search query");
        let q_elapsed = q_start.elapsed();

        let comp_start = std::time::Instant::now();
        let comp_page = db
            .query_items(&CatalogQuery {
                company_paint_only: true,
                limit: 50,
                offset: 0,
                ..Default::default()
            })
            .expect("company paint query");
        let comp_elapsed = comp_start.elapsed();

        let facets = db.get_facets(Some("truck")).expect("truck facets");

        println!(
            "ETS2 dir: {} (via {})",
            install.install_dir.display(),
            install.detected_via
        );
        println!("Install DLC count: {}, mods: {}", install.dlc_count, install.mod_count);
        println!("Index elapsed: {:.2}s", elapsed.as_secs_f64());
        println!("Cache reuse: stage={reuse_stage} elapsed={:.2}ms", reuse_elapsed.as_secs_f64() * 1000.0);
        println!("DB size: {:.2} MB", stats.db_size_bytes as f64 / (1024.0 * 1024.0));
        println!("Archives indexed: {} (DLC: {}, mods: {})", stats.archives_indexed, stats.dlc_count, stats.mod_count);
        println!("Total items: {}", stats.total_items);
        println!("Truck brands: {}, parts: {}", stats.truck_brands, stats.truck_parts);
        println!("Trailer brands: {}, parts: {}", stats.trailer_brands, stats.trailer_parts);
        println!("Wheel parts: {}", stats.wheel_parts);
        println!("Paint jobs: {}, company paints: {}", stats.paint_jobs, stats.company_paint_jobs);
        println!("Companies: {}", stats.companies);
        println!("Truck brand facet sample ({}): {:?}", facets.brands.len(), &facets.brands[..facets.brands.len().min(10)]);
        println!("Search 'volvo b_grill': {} hits in {:.2}ms", sample_search.total_count, q_elapsed.as_secs_f64() * 1000.0);
        println!("Company paints query: {} hits in {:.2}ms", comp_page.total_count, comp_elapsed.as_secs_f64() * 1000.0);
        assert!(Path::new(&cache_path).exists());
        assert!(stats.total_items > 1000);
        assert!(stats.truck_brands > 5);
    }

    #[test]
    #[ignore = "live ETS2 base_cfg.scs 3nK verification; run explicitly with --ignored"]
    fn live_base_cfg_3nk_decode() {
        let install = detect_ets2_installation().expect("detect ETS2");
        let cfg_path = install.install_dir.join("base_cfg.scs");
        assert!(cfg_path.is_file(), "base_cfg.scs missing");
        let mut found_3nk = 0usize;
        let mut decoded_3nk = 0usize;
        // Parse the raw HashFS v2 single-entry payload directly because base_cfg.scs has no root listing.
        let file_bytes = fs::read(&cfg_path).expect("read base_cfg.scs");
        assert!(file_bytes.starts_with(b"SCS#") && file_bytes.len() >= 0x34);
        let entry_comp_size = u32::from_le_bytes(file_bytes[0x10..0x14].try_into().unwrap()) as usize;
        let meta_comp_size = u32::from_le_bytes(file_bytes[0x18..0x1C].try_into().unwrap()) as usize;
        let entry_off = u64::from_le_bytes(file_bytes[0x1C..0x24].try_into().unwrap()) as usize;
        let meta_off = u64::from_le_bytes(file_bytes[0x24..0x2C].try_into().unwrap()) as usize;
        let mut entry_raw = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::ZlibDecoder::new(&file_bytes[entry_off..entry_off + entry_comp_size]),
            &mut entry_raw,
        )
        .expect("inflate entry table");
        let mut meta_raw = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::ZlibDecoder::new(&file_bytes[meta_off..meta_off + meta_comp_size]),
            &mut meta_raw,
        )
        .expect("inflate meta table");
        let entry_hash = u64::from_le_bytes(entry_raw[0..8].try_into().unwrap());
        let meta_index = u32::from_le_bytes(entry_raw[8..12].try_into().unwrap()) as usize;
        let desc = &meta_raw[meta_index * 4..meta_index * 4 + 4];
        let part_off = (u16::from_le_bytes([desc[0], desc[1]]) as usize) | ((desc[2] as usize) << 16);
        let header = &meta_raw[part_off * 4..part_off * 4 + 16];
        let zsize = (u16::from_le_bytes([header[0], header[1]]) as usize) | ((header[2] as usize) << 16);
        let comp = header[3] & 0xF0;
        let block_off = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize * 16;
        let payload_slice = &file_bytes[block_off..block_off + zsize];
        let raw = if comp != 0 {
            let mut out = Vec::new();
            std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(payload_slice), &mut out)
                .expect("inflate base_cfg payload");
            out
        } else {
            payload_slice.to_vec()
        };
        println!(
            "base_cfg.scs hash=0x{entry_hash:016x} comp=0x{comp:02x} len={} head={:02x?}",
            raw.len(),
            &raw[..raw.len().min(12)]
        );
        if raw.starts_with(b"3nK") {
            found_3nk += 1;
            let text = sii_codec::decode_sii_to_text(&raw).expect("decode live 3nK");
            println!(
                "decoded 3nK ({} -> {} bytes): {:?}",
                raw.len(),
                text.len(),
                &text[..text.len().min(160)]
            );
            assert!(text.contains("SiiNunit") || text.is_ascii());
            decoded_3nk += 1;
        }
        println!("base_cfg.scs 3nK summary: found={found_3nk} decoded={decoded_3nk}");
        assert!(decoded_3nk > 0, "expected 3nK entry in base_cfg.scs");
    }
}
