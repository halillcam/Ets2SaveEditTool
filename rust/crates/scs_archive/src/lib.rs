//! HashFS v1/v2 + ZIP archive reader, Steam ETS2 locator, and SQLite catalog indexer.

pub mod cache_db;
pub mod cityhash;
pub mod error;
pub mod hashfs;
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
pub use indexer::{IndexProgress, build_or_reuse_catalog};
pub use presets::{
    HybridPreset, PRESET_SCHEMA_VERSION, PresetCollection, PresetPaint, PresetPart,
    default_presets_dir, load_presets_from_dir, load_presets_from_file, save_presets_to_file,
    validate_collection, validate_preset,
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
        assert_eq!(stats.total_items, 6);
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
}
