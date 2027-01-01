//! Lossless SII decryptor (`ScsC`, `3nK`, `BSII`), AST parser/editor,
//! profile/Steam Cloud scanner, snippet import/export, and automatic backup/restore.

pub mod ast;
pub mod backup;
pub mod bsii;
pub mod decrypt;
pub mod hex_float;
pub mod profiles;

use thiserror::Error;

pub use ast::{
    AccessorySummary, AddAccessoryRequest, IntegrityReport, SaveGarageData, SiiDocument, SiiUnit,
    SlotHookupPair, SnippetImportResult, UpdateAccessoryRequest, UpdatePaintJobRequest,
    VehicleSnapshot, VehicleSummary, derive_slot_category, extract_slot_hookup_pairs,
    parse_snippet_units,
};
pub use backup::{
    BackupEntry, RestoreResult, SaveCommitResult, backup_and_save, create_backup,
    default_backup_root, list_backups, restore_backup,
};
pub use bsii::{decode_base38, decode_bsii_to_text, format_nameless_u64};
pub use decrypt::{
    NK3_KEY_TABLE, SCSC_AES_KEY, decode_3nk, decode_sii_bytes, decode_sii_to_text,
    decode_sii_with_format, decrypt_scsc_with_key, encode_3nk,
};
pub use hex_float::{format_sii_float, format_sii_rgb, is_hex_rgb, parse_sii_float, parse_sii_rgb};
pub use profiles::{
    ProfileInfo, SaveSlotInfo, SteamCloudStatus, decode_hex_profile_name,
    default_ets2_documents_dir, detect_steam_cloud_status, list_profiles, list_save_slots,
};

/// Errors produced while decoding, parsing, backing up, or writing ETS2 SII save files.
#[derive(Debug, Error)]
pub enum SiiError {
    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),
    #[error("unsupported SII format: {0}")]
    UnsupportedFormat(&'static str),
    #[error("invalid SII data: {0}")]
    InvalidData(String),
}

/// Known header formats for ETS2 `game.sii` and definition `.sii` files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiiFormat {
    Text,
    EncryptedScsC,
    BinaryBsii,
    Encoded3nK,
}

/// Detects the storage format prefix of raw `game.sii` or definition bytes.
pub fn detect_format(bytes: &[u8]) -> Option<SiiFormat> {
    let trimmed = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if trimmed.starts_with(b"ScsC") {
        Some(SiiFormat::EncryptedScsC)
    } else if trimmed.starts_with(b"BSII") {
        Some(SiiFormat::BinaryBsii)
    } else if trimmed.starts_with(b"3nK") {
        Some(SiiFormat::Encoded3nK)
    } else if trimmed.starts_with(b"SiiNunit") {
        Some(SiiFormat::Text)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;

    use aes::Aes256;
    use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
    use flate2::{Compression, write::ZlibEncoder};

    use super::*;

    fn encode_base38(s: &str) -> u64 {
        const TABLE: &[u8; 37] = b"0123456789abcdefghijklmnopqrstuvwxyz_";
        let mut res = 0u64;
        for &b in s.as_bytes().iter().rev() {
            let idx = TABLE.iter().position(|&c| c == b).expect("valid base38 char") + 1;
            res = res * 38 + idx as u64;
        }
        res
    }

    fn encrypt_scsc(plain: &[u8], iv: [u8; 16]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(plain).expect("zlib write");
        let mut payload = encoder.finish().expect("zlib finish");
        let pad_len = 16 - (payload.len() % 16);
        payload.resize(payload.len() + pad_len, pad_len as u8);

        let cipher = Aes256::new(GenericArray::from_slice(&SCSC_AES_KEY));
        let mut prev = iv;
        for chunk in payload.chunks_exact_mut(16) {
            for (b, p) in chunk.iter_mut().zip(prev.iter()) {
                *b ^= *p;
            }
            cipher.encrypt_block(GenericArray::from_mut_slice(chunk));
            prev.copy_from_slice(chunk);
        }

        let mut scsc = Vec::new();
        scsc.extend_from_slice(b"ScsC");
        scsc.extend_from_slice(&[0u8; 32]);
        scsc.extend_from_slice(&iv);
        scsc.extend_from_slice(&(plain.len() as u32).to_le_bytes());
        scsc.extend_from_slice(&payload);
        scsc
    }

    fn push_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u32).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn build_synthetic_bsii_v2() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"BSII");
        b.extend_from_slice(&2u32.to_le_bytes());

        // Structure 1: sample
        b.extend_from_slice(&0u32.to_le_bytes()); // block_type = struct
        b.push(1); // valid
        b.extend_from_slice(&1u32.to_le_bytes()); // struct_id
        push_str(&mut b, "sample_unit");

        b.extend_from_slice(&0x01u32.to_le_bytes());
        push_str(&mut b, "data_path");

        b.extend_from_slice(&0x05u32.to_le_bytes());
        push_str(&mut b, "ratio");

        b.extend_from_slice(&0x09u32.to_le_bytes());
        push_str(&mut b, "paint_color");

        b.extend_from_slice(&0x19u32.to_le_bytes());
        push_str(&mut b, "pos");

        b.extend_from_slice(&0x35u32.to_le_bytes());
        push_str(&mut b, "enabled");

        b.extend_from_slice(&0x37u32.to_le_bytes());
        push_str(&mut b, "mode");
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&7u32.to_le_bytes());
        push_str(&mut b, "sport");

        b.extend_from_slice(&0x3Au32.to_le_bytes());
        push_str(&mut b, "refs");

        b.extend_from_slice(&0x27u32.to_le_bytes());
        push_str(&mut b, "unlimited");

        b.extend_from_slice(&0u32.to_le_bytes()); // end fields

        // Data block for struct 1
        b.extend_from_slice(&1u32.to_le_bytes());
        b.push(0xFF);
        b.extend_from_slice(&0x0807_0605_0403_0201u64.to_le_bytes());

        push_str(&mut b, "/def/vehicle/truck/volvo.fh16/data.sii");
        b.extend_from_slice(&f32::from_bits(0x3c80_9d49).to_le_bytes());
        // vec3s
        b.extend_from_slice(&1.0f32.to_le_bytes());
        b.extend_from_slice(&0.0f32.to_le_bytes());
        b.extend_from_slice(&f32::from_bits(0x3c80_9d49).to_le_bytes());
        // placement v2: bias encodes +1 for x and -1 for z -> bias_x = 512, bias_z = -512
        let bias = ((2049u32) | (2047u32 << 12)) as f32;
        b.extend_from_slice(&10.0f32.to_le_bytes());
        b.extend_from_slice(&2.0f32.to_le_bytes());
        b.extend_from_slice(&20.0f32.to_le_bytes());
        b.extend_from_slice(&bias.to_le_bytes());
        b.extend_from_slice(&1.0f32.to_le_bytes());
        b.extend_from_slice(&0.0f32.to_le_bytes());
        b.extend_from_slice(&0.0f32.to_le_bytes());
        b.extend_from_slice(&0.0f32.to_le_bytes());
        // bool
        b.push(1);
        // ordinal
        b.extend_from_slice(&7u32.to_le_bytes());
        // id array: [city.lille, null]
        b.extend_from_slice(&2u32.to_le_bytes());
        b.push(2);
        b.extend_from_slice(&encode_base38("city").to_le_bytes());
        b.extend_from_slice(&encode_base38("lille").to_le_bytes());
        b.push(0);
        // u32 max -> nil
        b.extend_from_slice(&u32::MAX.to_le_bytes());

        // Terminator
        b.extend_from_slice(&0u32.to_le_bytes());
        b.push(0);
        b
    }

    #[test]
    fn detects_known_sii_headers() {
        assert_eq!(detect_format(b"SiiNunit\n{"), Some(SiiFormat::Text));
        assert_eq!(
            detect_format(b"\xEF\xBB\xBFSiiNunit\n{"),
            Some(SiiFormat::Text)
        );
        assert_eq!(detect_format(b"ScsCxxxx"), Some(SiiFormat::EncryptedScsC));
        assert_eq!(detect_format(b"BSII\x01\x00"), Some(SiiFormat::BinaryBsii));
        assert_eq!(detect_format(b"3nK\x01"), Some(SiiFormat::Encoded3nK));
        assert_eq!(detect_format(b"unknown"), None);
    }

    #[test]
    fn decodes_plain_text_and_bom_and_sui_fragments() {
        let plain = b"\xEF\xBB\xBFSiiNunit\n{\n}\n";
        let text = decode_sii_to_text(plain).expect("plain text decodes");
        assert!(text.starts_with("SiiNunit"));

        let fragment = b"accessory_addon_data : .shape1 {\n name: \"Test\"\n}\n";
        let frag_text = decode_sii_to_text(fragment).expect("fragment decodes");
        assert!(frag_text.contains("accessory_addon_data"));
    }

    #[test]
    fn derives_trailer_body_chassis_and_company_paint_slots() {
        assert_eq!(
            derive_slot_category(
                "vehicle_accessory",
                "/def/vehicle/trailer_owned/kogel.cool/body/reefer_13.sii"
            ),
            "body"
        );
        assert_eq!(
            derive_slot_category(
                "vehicle_accessory",
                "/def/vehicle/trailer/schmitz_sko/accessory/body.sii"
            ),
            "body"
        );
        assert_eq!(
            derive_slot_category(
                "vehicle_accessory",
                "/def/vehicle/trailer/krone/profiliner/chassis.sii"
            ),
            "chassis"
        );
        assert_eq!(
            derive_slot_category(
                "vehicle_accessory",
                "/def/vehicle/trailer/schmitz_sko/cool_3_13.sii"
            ),
            "chassis"
        );
        assert_eq!(
            derive_slot_category(
                "vehicle_paint_job_accessory",
                "/def/vehicle/trailer/scs_box/curtain_sider/company_paint_job/c_navale.sii"
            ),
            "paint_job"
        );
        assert_eq!(
            derive_slot_category(
                "vehicle_wheel_accessory",
                "/def/vehicle/trailer_wheel/r_disc/disc_120_02_paint.sii"
            ),
            "wheel"
        );
    }

    #[test]
    fn decodes_synthetic_bsii_v2_and_scsc_wrapped_bsii() {
        let bsii = build_synthetic_bsii_v2();
        let text = decode_sii_to_text(&bsii).expect("BSII decodes");
        assert!(text.contains("sample_unit : _nameless.807.0605.0403.0201 {"));
        assert!(text.contains("ratio: &3c809d49"));
        assert!(text.contains("paint_color: (1, 0, &3c809d49)"));
        assert!(text.contains("pos: (522, 2, -492) (1; 0, 0, 0)"));
        assert!(text.contains("enabled: true"));
        assert!(text.contains("mode: sport"));
        assert!(text.contains("refs[0]: city.lille"));
        assert!(text.contains("refs[1]: null"));
        assert!(text.contains("unlimited: nil"));

        let scsc = encrypt_scsc(&bsii, [0x22u8; 16]);
        let unwrapped = decode_sii_to_text(&scsc).expect("ScsC(BSII) decodes");
        assert_eq!(unwrapped, text);
    }

    #[test]
    fn decodes_synthetic_3nk_round_trip() {
        let original = b"SiiNunit\r\n{\r\n}\r\n";
        let encoded = encode_3nk(original, 0x5A);
        assert_eq!(detect_format(&encoded), Some(SiiFormat::Encoded3nK));
        let decoded = decode_3nk(&encoded).expect("3nK decodes");
        assert_eq!(decoded, original);
        let text = decode_sii_to_text(&encoded).expect("decode_sii_to_text unwraps 3nK");
        assert_eq!(text.as_bytes(), original);
    }

    #[test]
    fn decrypts_synthetic_scsc_round_trip() {
        let original = b"SiiNunit\n{\nvehicle : .test { }\n}\n";
        let scsc = encrypt_scsc(original, [0x11u8; 16]);
        let decoded = decode_sii_to_text(&scsc).expect("scsc decrypts");
        assert_eq!(decoded.as_bytes(), original);
    }

    #[test]
    fn parses_and_formats_ieee754_hex_floats() {
        let val = parse_sii_float("&3c809d49").expect("hex float parses");
        assert_eq!(val.to_bits(), 0x3c80_9d49);
        assert_eq!(format_sii_float(val), "&3c809d49");
        assert_eq!(format_sii_float(1.0), "1");
        assert_eq!(format_sii_float(0.0), "0");
        assert_eq!(format_sii_float(-0.0), "0");

        let rgb = parse_sii_rgb("(&3c809d49, &3c809d49, &3c809d49)").expect("rgb parses");
        assert_eq!(format_sii_rgb(rgb), "(&3c809d49, &3c809d49, &3c809d49)");
    }

    #[test]
    fn decodes_hex_profile_names_utf8() {
        assert_eq!(decode_hex_profile_name("2F4149524C494E45532F2F"), "/AIRLINES//");
        assert_eq!(
            decode_hex_profile_name("48616C696C20C4B062726168696D"),
            "Halil İbrahim"
        );
        assert_eq!(decode_hex_profile_name("not_hex"), "not_hex");
    }

    #[test]
    fn lossless_round_trip_stacked_sparse_hookups_and_snippet_import_export() {
        let sample_save = "\
SiiNunit\r\n\
{\r\n\
player : _nameless.100.0001.0001 {\r\n\
 trucks: 1\r\n\
 trucks[0]: _nameless.100.0002.0001\r\n\
 trailers: 0\r\n\
 assigned_truck: _nameless.100.0002.0001\r\n\
 my_truck: _nameless.100.0002.0001\r\n\
 my_trailer: null\r\n\
}\r\n\
\r\n\
vehicle : _nameless.100.0002.0001 {\r\n\
 accessories: 2\r\n\
 accessories[0]: _nameless.100.0003.0001\r\n\
 accessories[1]: _nameless.100.0003.0002\r\n\
 odometer: 12345\r\n\
}\r\n\
\r\n\
vehicle_accessory : _nameless.100.0003.0001 {\r\n\
 data_path: \"/def/vehicle/truck/volvo.fh16/data.sii\"\r\n\
 refund: 0\r\n\
}\r\n\
\r\n\
vehicle_addon_accessory : _nameless.100.0003.0002 {\r\n\
 slot_name: 0\r\n\
 slot_hookup: 0\r\n\
 data_path: \"/def/vehicle/truck/volvo.fh16/accessory/set_dashbrd/table.sii\"\r\n\
 refund: 400\r\n\
}\r\n\
\r\n\
untouched_unit : _nameless.100.9999.0001 {\r\n\
 weird_hex: (&3c809d49, 0, &3f800000)\r\n\
}\r\n\
\r\n\
}\r\n";

        let mut doc = SiiDocument::parse_text(sample_save).expect("parse save");
        assert_eq!(doc.serialize(), sample_save);

        let snippet = r#"
// stacked b_grill + sparse hookups + hex float + omitted paint_color
vehicle_addon_accessory : _nameless.290.f0b4.1a48 {
 slot_name: 2
 slot_name[0]: slot_2
 slot_name[1]: slot_6
 slot_hookup: 2
 slot_hookup[0]: "smalllight7.addon_hookup"
 slot_hookup[1]: "bibendum.addon_hookup"
 paint_color: (&3c809d49, &3c809d49, &3c809d49)
 data_path: "/def/vehicle/truck/volvo.fh16/accessory/b_grill/hss_matte1.sii"
 refund: 3300
}

vehicle_addon_accessory : _nameless.2c4.4684.7150 {
 slot_name: 0
 slot_hookup: 0
 data_path: "/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_pack_bgrill_p.sii"
}
"#;

        let report = doc
            .import_snippet("_nameless.100.0002.0001", snippet)
            .expect("import snippet");
        assert_eq!(report.imported_unit_ids.len(), 2);
        assert_ne!(report.imported_unit_ids[0], "_nameless.290.f0b4.1a48");
        assert_eq!(report.stacked_slots, vec!["b_grill".to_owned()]);

        let garage = doc.extract_garage().expect("extract garage");
        assert_eq!(garage.trucks.len(), 1);
        let truck = &garage.trucks[0];
        assert!(truck.is_assigned);
        assert!(truck.is_player_vehicle);
        assert_eq!(truck.accessories.len(), 4);
        assert!(truck.accessories.iter().any(|a| a.is_interior && a.slot_category == "set_dashbrd"));

        let bgrills: Vec<_> = truck
            .accessories
            .iter()
            .filter(|a| a.slot_category == "b_grill")
            .collect();
        assert_eq!(bgrills.len(), 2);
        assert_eq!(bgrills[0].stack_index, 0);
        assert_eq!(bgrills[0].stack_count, 2);
        assert_eq!(bgrills[1].stack_index, 1);
        assert_eq!(bgrills[0].paint_color_raw.as_deref(), Some("(&3c809d49, &3c809d49, &3c809d49)"));
        assert!(bgrills[1].paint_color.is_none());
        assert!(bgrills[1].refund.is_none());
        assert_eq!(bgrills[0].slots[0].slot_name, "slot_2");
        assert_eq!(bgrills[0].slots[0].slot_hookup, "smalllight7.addon_hookup");
        assert_eq!(bgrills[0].slots[1].slot_name, "slot_6");
        assert_eq!(bgrills[0].slots[1].slot_hookup, "bibendum.addon_hookup");

        let exported = doc
            .export_snippet("_nameless.100.0002.0001", &report.imported_unit_ids)
            .expect("export snippet");
        assert!(exported.contains("paint_color: (&3c809d49, &3c809d49, &3c809d49)"));
        assert!(exported.contains("bibendum.addon_hookup"));

        // Untouched unit must remain byte-for-byte identical.
        let serialized = doc.serialize();
        assert!(serialized.contains("weird_hex: (&3c809d49, 0, &3f800000)"));

        let integrity = doc.verify_integrity();
        assert!(integrity.ok, "errors: {:?}", integrity.errors);

        // Undo/redo snapshot round-trip.
        let snap = doc
            .capture_vehicle_snapshot("_nameless.100.0002.0001")
            .expect("capture snapshot");
        doc.remove_accessory("_nameless.100.0002.0001", &report.imported_unit_ids[0])
            .expect("remove accessory");
        assert_eq!(
            doc.extract_garage().unwrap().trucks[0].accessories.len(),
            3
        );
        doc.apply_vehicle_snapshot(&snap).expect("restore snapshot");
        assert_eq!(
            doc.extract_garage().unwrap().trucks[0].accessories.len(),
            4
        );
        assert!(doc.verify_integrity().ok);
    }

    #[test]
    fn backup_save_atomic_and_restore_round_trip() {
        let temp = tempfile::tempdir().expect("tempdir");
        let save_dir = temp.path().join("save_slot");
        let backup_root = temp.path().join("backups");
        fs::create_dir_all(&save_dir).expect("mkdir");

        let original_save = "\
SiiNunit\n\
{\n\
player : _nameless.1.1.1 {\n\
 trucks: 1\n\
 trucks[0]: _nameless.1.2.1\n\
 trailers: 0\n\
}\n\
\n\
vehicle : _nameless.1.2.1 {\n\
 accessories: 0\n\
 odometer: 100\n\
}\n\
\n\
}\n";
        let game_path = save_dir.join("game.sii");
        fs::write(&game_path, original_save).expect("write game.sii");
        fs::write(save_dir.join("info.sii"), "SiiNunit\n{\n}\n").expect("write info.sii");

        let mut doc = SiiDocument::open_file(&game_path).expect("open save");
        doc.add_accessory(AddAccessoryRequest {
            vehicle_id: "_nameless.1.2.1".to_owned(),
            unit_type: "vehicle_addon_accessory".to_owned(),
            data_path: "/def/vehicle/truck/volvo.fh16/accessory/sunshld/shape8.sii".to_owned(),
            paint_color: None,
            paint_color_raw: None,
            refund: Some(2280),
            hookups: Vec::new(),
        })
        .expect("add accessory");

        let commit = backup_and_save(&doc, &save_dir, &backup_root, "profA", "quicksave", "edit")
            .expect("backup and save");
        assert!(commit.integrity.ok);
        assert!(commit.backup.files.contains(&"game.sii".to_owned()));
        assert!(commit.backup.files.contains(&"info.sii".to_owned()));

        let modified_text = fs::read_to_string(&game_path).expect("read modified");
        assert!(modified_text.contains("shape8.sii"));

        let restored = restore_backup(
            &commit.backup.backup_dir,
            &save_dir,
            &backup_root,
            "profA",
            "quicksave",
        )
        .expect("restore backup");
        assert_eq!(restored.safety_backup.reason, "pre_restore_safety");
        let after_restore = fs::read_to_string(&game_path).expect("read restored");
        assert_eq!(after_restore, original_save);

        let history = list_backups(&backup_root, "profA", "quicksave").expect("list backups");
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn profile_scanner_detects_local_and_steam_cloud() {
        let temp = tempfile::tempdir().expect("tempdir");
        let docs = temp.path();

        let local_prof = docs.join("profiles").join("2F4149524C494E45532F2F");
        let local_slot = local_prof.join("save").join("quicksave");
        fs::create_dir_all(&local_slot).expect("mkdir local");
        fs::write(local_slot.join("game.sii"), "SiiNunit\n{\n}\n").expect("write");
        fs::write(
            local_slot.join("info.sii"),
            "SiiNunit\n{\nsave_container : _nameless.1 {\n name: \"My Save\"\n file_time: 1700000000\n time: 5000\n}\n}\n",
        )
        .expect("write info");

        let steam_prof = docs.join("steam_profiles").join("74657374");
        fs::create_dir_all(&steam_prof).expect("mkdir steam");
        fs::create_dir_all(docs.join("profiles(1.62.4.2s).bak").join("ignored"))
            .expect("mkdir bak");

        let profiles = list_profiles(docs).expect("list profiles");
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].display_name, "/AIRLINES//");
        assert!(!profiles[0].steam_cloud.is_cloud_profile);
        assert_eq!(profiles[0].save_count, 1);

        assert_eq!(profiles[1].display_name, "test");
        assert!(profiles[1].steam_cloud.is_cloud_profile);
        assert!(profiles[1].steam_cloud.warning_message.is_some());

        let slots = list_save_slots(&local_prof).expect("list slots");
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].display_name, "My Save");
        assert_eq!(slots[0].game_sii_format, "text");
        assert_eq!(slots[0].saved_at_unix_secs, Some(1700000000));
        assert_eq!(slots[0].game_time_minutes, Some(5000));
    }

    #[test]
    #[ignore = "live ETS2 copy verification; run explicitly with --ignored --nocapture"]
    fn live_quicksave_copy_and_community_snippets_round_trip() {
        let docs = default_ets2_documents_dir().expect("docs dir");
        let prof_list = list_profiles(&docs).expect("list live profiles");
        println!("live profiles discovered: {}", prof_list.len());
        for p in &prof_list {
            let slots = list_save_slots(&p.profile_path).expect("list live save slots");
            println!(
                "  profile '{}' (hex={}, cloud={}, saves={})",
                p.display_name, p.id, p.steam_cloud.is_cloud_profile, slots.len()
            );
            if p.id == "2F4149524C494E45532F2F" {
                if let Some(qs) = slots.iter().find(|s| s.slot_id == "quicksave") {
                    println!(
                        "    quicksave info: name='{}' format={} size={} bytes saved_at={:?} game_time={:?}",
                        qs.display_name,
                        qs.game_sii_format,
                        qs.game_sii_size_bytes,
                        qs.saved_at_unix_secs,
                        qs.game_time_minutes
                    );
                }
            }
        }

        let src_slot = docs.join("profiles").join("2F4149524C494E45532F2F").join("save").join("quicksave");
        let temp = tempfile::tempdir().expect("tempdir");
        let work_slot = temp.path().join("quicksave");
        let backup_root = temp.path().join("backups");
        fs::create_dir_all(&work_slot).expect("mkdir work_slot");

        for name in ["game.sii", "info.sii"] {
            let src = src_slot.join(name);
            if src.is_file() {
                fs::copy(&src, work_slot.join(name)).expect("copy live save to temp");
            }
        }

        let start = std::time::Instant::now();
        let mut doc = SiiDocument::open_file(work_slot.join("game.sii")).expect("open live copy");
        let load_ms = start.elapsed().as_secs_f64() * 1000.0;
        let garage = doc.extract_garage().expect("extract live garage");
        println!(
            "live quicksave loaded in {load_ms:.2} ms | units={} | trucks={} | trailers={} | assigned={:?}",
            garage.total_units,
            garage.trucks.len(),
            garage.trailers.len(),
            garage.assigned_truck_id
        );
        assert!(!garage.trucks.is_empty());

        let target_truck = garage
            .assigned_truck_id
            .clone()
            .unwrap_or_else(|| garage.trucks[0].unit_id.clone());

        let snippet_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.project_docs/samples/community_snippets.sii");
        let snippet_text = fs::read_to_string(&snippet_path).expect("read community_snippets.sii");

        let import_start = std::time::Instant::now();
        let import_res = doc
            .import_snippet(&target_truck, &snippet_text)
            .expect("import community snippets");
        let import_ms = import_start.elapsed().as_secs_f64() * 1000.0;
        println!(
            "imported {} snippet blocks in {import_ms:.2} ms | stacked={:?}",
            import_res.imported_unit_ids.len(),
            import_res.stacked_slots
        );
        assert_eq!(import_res.imported_unit_ids.len(), 8);

        let exported = doc
            .export_snippet(&target_truck, &import_res.imported_unit_ids)
            .expect("export imported snippets");
        assert!(exported.contains("(&3c809d49, &3c809d49, &3c809d49)"));
        assert!(exported.contains("bibendum.addon_hookup"));

        let save_start = std::time::Instant::now();
        let commit = backup_and_save(
            &doc,
            &work_slot,
            &backup_root,
            "2F4149524C494E45532F2F",
            "quicksave",
            "phase2_live_copy_test",
        )
        .expect("backup and save live copy");
        let save_ms = save_start.elapsed().as_secs_f64() * 1000.0;
        println!(
            "backup+atomic save+reparse in {save_ms:.2} ms | ok={} | warnings={:?}",
            commit.integrity.ok, commit.integrity.warnings
        );
        assert!(commit.integrity.ok, "errors: {:?}", commit.integrity.errors);

        // Verify live ScsC game.sii from autosave also decrypts cleanly (read-only copy).
        let autosave_game = docs
            .join("profiles")
            .join("2F4149524C494E45532F2F")
            .join("save")
            .join("autosave")
            .join("game.sii");
        if autosave_game.is_file() {
            let scsc_bytes = fs::read(&autosave_game).expect("read autosave");
            let scsc_start = std::time::Instant::now();
            let (decoded_text, fmt) = decode_sii_with_format(&scsc_bytes).expect("decrypt ScsC autosave");
            let scsc_ms = scsc_start.elapsed().as_secs_f64() * 1000.0;
            println!(
                "autosave decrypted ({fmt:?}) in {scsc_ms:.2} ms -> {} bytes",
                decoded_text.len()
            );
            assert!(decoded_text.contains("SiiNunit"));
        }

        // Verify live ScsC info.sii from quicksave.
        let info_bytes = fs::read(work_slot.join("info.sii")).expect("read info.sii");
        let info_text = decode_sii_to_text(&info_bytes).expect("decrypt info.sii");
        assert!(info_text.contains("save_container"));
    }
}
