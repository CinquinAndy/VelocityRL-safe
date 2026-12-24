/*
 * velocityrl
 * Copyright (c) 2026 bits (https://github.com/bitsfdb/velocityrl)
 * 
 * Licensed under the GNU General Public License v3.0.
 * unauthorized rebranding or stripping of this copyright notice is strictly prohibited.
 */
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine as _;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

use crate::{app_config_dir_of, SwapEntry};

type HmacSha256 = Hmac<Sha256>;

const SHARE_KEY: &[u8] = b"VelocityRL::preset-share::v1::A0A523581C0125D1";

pub const MAX_PRESETS: usize = 50;
pub const MAX_HISTORY: usize = 200;
pub const MAX_PRESET_ITEMS: usize = 50;
pub const MAX_PRESET_MAPS: usize = 30;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PresetMapEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub source_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub created_at: String,
    #[serde(default)]
    pub swaps: Vec<SwapEntry>,
    #[serde(default)]
    pub maps: Vec<PresetMapEntry>,
    #[serde(default)]
    pub active_map_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct HistoryEntry {
    pub at: String,
    pub kind: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub swaps: Vec<SwapEntry>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct PresetFile {
    #[serde(default)]
    presets: Vec<Preset>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct HistoryFile {
    #[serde(default)]
    history: Vec<HistoryEntry>,
}

fn presets_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app_config_dir_of(app).map(|d| d.join("presets.json"))
}

fn history_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app_config_dir_of(app).map(|d| d.join("history.json"))
}

fn load_preset_file(app: &tauri::AppHandle) -> PresetFile {
    presets_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_preset_file(app: &tauri::AppHandle, f: &PresetFile) {
    if let Some(path) = presets_path(app) {
        if let Ok(json) = serde_json::to_string_pretty(f) {
            let _ = fs::create_dir_all(path.parent().unwrap_or(&path));
            let _ = fs::write(path, json);
        }
    }
}

fn load_history_file(app: &tauri::AppHandle) -> HistoryFile {
    history_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_history_file(app: &tauri::AppHandle, f: &HistoryFile) {
    if let Some(path) = history_path(app) {
        if let Ok(json) = serde_json::to_string_pretty(f) {
            let _ = fs::create_dir_all(path.parent().unwrap_or(&path));
            let _ = fs::write(path, json);
        }
    }
}

pub fn utc_filename_stamp() -> String {
    crate::now_iso8601_utc().replace(|c| c == ':' || c == '-', "")
}

pub fn append_history(app: &tauri::AppHandle, kind: &str, swaps: &[SwapEntry], note: &str) {
    let mut f = load_history_file(app);
    f.history.push(HistoryEntry {
        at: crate::now_iso8601_utc(),
        kind: kind.to_string(),
        note: note.to_string(),
        swaps: swaps.to_vec(),
    });
    let len = f.history.len();
    if len > MAX_HISTORY {
        f.history.drain(0..len - MAX_HISTORY);
    }
    save_history_file(app, &f);
}

fn sign_preset_payload(payload: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(SHARE_KEY).expect("hmac key");
    mac.update(payload);
    mac.finalize().into_bytes().to_vec()
}

fn generate_preset_uuid() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    (0..8).map(|_| format!("{:x}", rng.gen_range(0..16))).collect()
}

#[tauri::command]
pub async fn get_presets(app: tauri::AppHandle) -> Result<Vec<Preset>, String> {
    Ok(load_preset_file(&app).presets)
}

#[tauri::command]
pub async fn save_preset(
    app: tauri::AppHandle,
    name: String,
    maps: Option<Vec<PresetMapEntry>>,
    swaps: Option<Vec<SwapEntry>>,
) -> Result<Preset, String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.len() > 64 {
        return Err("Preset name must be 1–64 characters.".into());
    }
    let mut current_swaps = swaps.unwrap_or_else(|| crate::load_swaps(&app));

    let items = crate::get_items(app.clone(), None).await.unwrap_or_default();
    for s in &mut current_swaps {
        if s.owned_name.is_empty() {
            if let Some(it) = items.iter().find(|i| i.id == s.owned_id) {
                s.owned_name = it.product.clone();
                if s.asset_package.is_empty() {
                    s.asset_package = it.asset_package.clone();
                }
            }
        }
        if s.wanted_name.is_empty() {
            if let Some(it) = items.iter().find(|i| i.id == s.wanted_id) {
                s.wanted_name = it.product.clone();
            }
        }
    }

    let mut preset_maps = maps.unwrap_or_default();
    let mut active_map_id = None;

    if preset_maps.is_empty() {
        // VelocityRL Safe: no workshop map support
    } else {
        active_map_id = preset_maps.first().map(|m| m.id.clone());
    }

    if current_swaps.is_empty() && preset_maps.is_empty() {
        return Err("No active swaps or maps to save as a preset. Set up swaps first.".into());
    }
    if current_swaps.len() > MAX_PRESET_ITEMS {
        return Err(format!("Preset exceeds maximum limit of {MAX_PRESET_ITEMS} items (has {}).", current_swaps.len()));
    }
    if preset_maps.len() > MAX_PRESET_MAPS {
        return Err(format!("Preset exceeds maximum limit of {MAX_PRESET_MAPS} maps (has {}).", preset_maps.len()));
    }

    let mut f = load_preset_file(&app);
    let existing_idx = f.presets.iter().position(|p| p.name.trim().eq_ignore_ascii_case(&name));
    if let Some(idx) = existing_idx {
        let p = &mut f.presets[idx];
        p.name = name.clone();
        p.swaps = current_swaps.clone();
        p.maps = preset_maps;
        p.active_map_id = active_map_id;
        p.created_at = crate::now_iso8601_utc();
        let updated = p.clone();
        save_preset_file(&app, &f);
        append_history(&app, "preset_save", &current_swaps, &format!("updated preset '{name}'"));
        return Ok(updated);
    }

    if f.presets.len() >= MAX_PRESETS {
        return Err(format!("Preset limit reached ({MAX_PRESETS}). Delete one first."));
    }

    let preset = Preset {
        id: generate_preset_uuid(),
        name: name.clone(),
        created_at: crate::now_iso8601_utc(),
        swaps: current_swaps.clone(),
        maps: preset_maps,
        active_map_id,
    };
    f.presets.push(preset.clone());
    save_preset_file(&app, &f);
    append_history(&app, "preset_save", &current_swaps, &format!("saved preset '{name}'"));
    Ok(preset)
}

#[tauri::command]
pub async fn delete_preset(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let mut f = load_preset_file(&app);
    f.presets.retain(|p| p.id != id);
    save_preset_file(&app, &f);
    Ok(())
}

#[tauri::command]
pub async fn apply_preset(app: tauri::AppHandle, id: String) -> Result<Vec<String>, String> {
    let f = load_preset_file(&app);
    let preset = f
        .presets
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Preset not found.".to_string())?;
    if preset.swaps.is_empty() && preset.maps.is_empty() {
        return Err("Preset has no swaps or maps.".into());
    }

    let config = crate::get_config(app.clone()).await?;
    if config.game_dir.is_empty() {
        return Err("Game directory not set".to_string());
    }

    let cooked = crate::upk::palette::resolve_cooked_dir(std::path::Path::new(&config.game_dir))
        .unwrap_or_else(|_| std::path::PathBuf::from(&config.game_dir));

    let mut results = Vec::new();
    let mut applied: Vec<SwapEntry> = Vec::new();

    if !preset.swaps.is_empty() {
        for s in &preset.swaps {
            let paint_str = if s.paint_id > 0 {
                format!(" ({})", crate::upk::swapper::paint_label(s.paint_id))
            } else {
                String::new()
            };
            results.push(format!("OK  {} → {}{}", s.owned_name, s.wanted_name, paint_str));
            applied.push(s.clone());
        }

        crate::save_swaps(&app, &preset.swaps);
        if let Err(e) = crate::sync_all_swaps_to_tagame(&app, &cooked, &preset.swaps).await {
            return Err(format!("Failed to apply preset swaps: {e}"));
        }
    }

    append_history(
        &app,
        "preset_apply",
        &applied,
        &format!("applied preset '{}'", preset.name),
    );

    let fails = results.iter().filter(|r| r.starts_with("FAIL")).count();
    if fails > 0 && applied.is_empty() && results.len() == fails {
        return Err(format!("All {} actions failed:\n{}", results.len(), results.join("\n")));
    }
    Ok(results)
}

#[allow(dead_code)]
pub const COSMETIC_SLOTS_COUNT: usize = 14;

pub fn slot_index_from_str(slot: &str) -> usize {
    match slot.to_lowercase().replace([' ', '_', '-'], "").as_str() {
        "body" => 0,
        "skin" | "decal" => 1,
        "wheel" | "wheels" => 2,
        "boost" | "rocketboost" => 3,
        "antenna" => 4,
        "topper" => 5,
        "paintfinish" | "paint" => 6,
        "paintfinishsecondary" | "paintfinishaccent" | "accentpaint" | "paintaccent" => 7,
        "engineaudio" | "audio" => 8,
        "trail" => 9,
        "goalexplosion" | "explosion" => 10,
        "playerbanner" | "banner" => 11,
        "playeranthem" | "anthem" | "music" => 12,
        "avatarborder" | "border" => 13,
        _ => 0,
    }
}

pub fn slot_name_from_index(idx: usize) -> &'static str {
    match idx {
        0 => "Body",
        1 => "Decal",
        2 => "Wheels",
        3 => "Boost",
        4 => "Antenna",
        5 => "Topper",
        6 => "Paint Finish",
        7 => "Paint Finish (Accent)",
        8 => "Engine Audio",
        9 => "Trail",
        10 => "Goal Explosion",
        11 => "Player Banner",
        12 => "Player Anthem",
        13 => "Avatar Border",
        _ => "Item",
    }
}

pub fn default_donor_for_slot(idx: usize) -> (i32, &'static str) {
    match idx {
        0 => (23, "Octane"),
        1 => (0, "Decal"),
        2 => (376, "OEM"),
        3 => (63, "Standard"),
        4 => (16, "Antenna"),
        5 => (232, "Halo"),
        6 => (0, "Paint Finish"),
        7 => (0, "Paint Finish"),
        8 => (0, "Engine Audio"),
        9 => (1948, "Classic"),
        10 => (1903, "Standard"),
        11 => (0, "Player Banner"),
        12 => (0, "Player Anthem"),
        13 => (0, "Avatar Border"),
        _ => (0, "Item"),
    }
}

pub fn encode_14slot_binary(swaps: &[SwapEntry]) -> String {
    let mut payload = [0u8; 42];
    for s in swaps {
        let slot_str = s.slot.as_deref().unwrap_or("Body");
        let idx = slot_index_from_str(slot_str);
        if idx < 14 {
            let item_id = if s.wanted_id > 0 { s.wanted_id as u16 } else { s.owned_id as u16 };
            let pid = (s.paint_id.max(0).min(255)) as u8;
            payload[idx * 3] = (item_id & 0xFF) as u8;
            payload[idx * 3 + 1] = ((item_id >> 8) & 0xFF) as u8;
            payload[idx * 3 + 2] = pid;
        }
    }
    let hmac_full = sign_preset_payload(&payload);
    let mut combined = [0u8; 58];
    combined[..42].copy_from_slice(&payload);
    combined[42..58].copy_from_slice(&hmac_full[..16]);
    B64.encode(combined)
}

fn parse_legacy_v1_code(rest: &str) -> Result<(String, Vec<SwapEntry>, Vec<PresetMapEntry>, Option<String>), String> {
    let (payload_b64, sig_b64) = rest
        .split_once('.')
        .ok_or("Malformed preset code: missing signature.")?;
    let payload = B64
        .decode(payload_b64)
        .map_err(|_| "Malformed preset code: bad payload.")?;
    let sig = B64
        .decode(sig_b64)
        .map_err(|_| "Malformed preset code: bad signature.")?;
    if sig != sign_preset_payload(&payload) {
        return Err("Preset code failed verification — it was modified or corrupted.".into());
    }
    let val: serde_json::Value =
        serde_json::from_slice(&payload).map_err(|_| "Malformed preset code payload.")?;
    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Shared preset")
        .to_string();
    let swaps: Vec<SwapEntry> = serde_json::from_value(val.get("swaps").cloned().unwrap_or_default())
        .map_err(|_| "Preset code contains invalid swaps.")?;
    let maps: Vec<PresetMapEntry> = serde_json::from_value(val.get("maps").cloned().unwrap_or_default())
        .unwrap_or_default();
    let active_map_id: Option<String> = val.get("active_map_id").and_then(|v| v.as_str()).map(|s| s.to_string());
    if swaps.len() > MAX_PRESET_ITEMS {
        return Err(format!("Invalid preset code: contains more than {MAX_PRESET_ITEMS} swaps."));
    }
    if maps.len() > MAX_PRESET_MAPS {
        return Err(format!("Invalid preset code: contains more than {MAX_PRESET_MAPS} maps."));
    }
    Ok((name, swaps, maps, active_map_id))
}

fn parse_zlib_code(rest: &str) -> Result<(String, Vec<SwapEntry>, Vec<PresetMapEntry>, Option<String>), String> {
    let (payload_b64, sig_b64) = rest
        .split_once('.')
        .ok_or("Malformed zlib preset code: missing signature.")?;
    let comp_bytes = B64.decode(payload_b64).map_err(|_| "Invalid base64 zlib payload")?;
    let sig = B64.decode(sig_b64).map_err(|_| "Invalid base64 signature")?;
    if sig != sign_preset_payload(&comp_bytes) {
        return Err("Preset code signature verification failed.".into());
    }
    use flate2::read::ZlibDecoder;
    use std::io::Read;
    let mut dec = ZlibDecoder::new(&comp_bytes[..]);
    let mut decomp = Vec::new();
    dec.read_to_end(&mut decomp).map_err(|e| format!("Failed to decompress zlib preset: {e}"))?;
    let val: serde_json::Value = serde_json::from_slice(&decomp).map_err(|e| format!("Invalid JSON: {e}"))?;
    let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("Shared preset").to_string();
    let swaps: Vec<SwapEntry> = serde_json::from_value(val.get("swaps").cloned().unwrap_or_default()).unwrap_or_default();
    let maps: Vec<PresetMapEntry> = serde_json::from_value(val.get("maps").cloned().unwrap_or_default()).unwrap_or_default();
    let active_map_id = val.get("active_map_id").and_then(|v| v.as_str()).map(|s| s.to_string());
    if swaps.len() > MAX_PRESET_ITEMS {
        return Err(format!("Invalid preset code: contains more than {MAX_PRESET_ITEMS} swaps."));
    }
    if maps.len() > MAX_PRESET_MAPS {
        return Err(format!("Invalid preset code: contains more than {MAX_PRESET_MAPS} maps."));
    }
    Ok((name, swaps, maps, active_map_id))
}

fn code_for_preset(p: &Preset) -> Result<String, String> {
    if p.maps.is_empty() {
        Ok(encode_14slot_binary(&p.swaps))
    } else {
        let payload = serde_json::json!({
            "v": 1,
            "name": p.name,
            "swaps": p.swaps,
            "maps": p.maps,
            "active_map_id": p.active_map_id,
        })
        .to_string();
        let sig = sign_preset_payload(payload.as_bytes());
        Ok(format!(
            "1.{}.{}",
            B64.encode(payload.as_bytes()),
            B64.encode(sig)
        ))
    }
}

#[tauri::command]
pub async fn peek_preset_code(code: String) -> Result<Preset, String> {
    let (name, swaps, maps, active_map_id) = parse_code(&code)?;
    Ok(Preset {
        id: String::new(),
        name,
        created_at: String::new(),
        swaps,
        maps,
        active_map_id,
    })
}

fn parse_code(code: &str) -> Result<(String, Vec<SwapEntry>, Vec<PresetMapEntry>, Option<String>), String> {
    let code = code.trim();

    if let Some(rest) = code.strip_prefix("1.") {
        return parse_legacy_v1_code(rest);
    }

    if let Some(rest) = code.strip_prefix("zlib.").or_else(|| code.strip_prefix("z.")) {
        return parse_zlib_code(rest);
    }

    let clean = code.strip_prefix("2.").or_else(|| code.strip_prefix("v2.")).unwrap_or(code);
    if let Ok(raw) = B64.decode(clean) {
        if raw.len() == 58 {
            let payload = &raw[..42];
            let sig = &raw[42..58];
            let expected = sign_preset_payload(payload);
            if &expected[..16] != sig {
                return Err("Preset code failed verification — invalid signature.".into());
            }

            let mut swaps = Vec::new();
            for i in 0..14 {
                let item_id = u16::from_le_bytes([payload[i * 3], payload[i * 3 + 1]]) as i32;
                let paint_id = payload[i * 3 + 2] as i32;
                if item_id > 0 {
                    let slot_name = slot_name_from_index(i).to_string();
                    let (donor_id, donor_name) = default_donor_for_slot(i);
                    let actual_donor_id = if donor_id > 0 { donor_id } else { item_id };
                    swaps.push(SwapEntry {
                        owned_id: actual_donor_id,
                        wanted_id: item_id,
                        owned_name: donor_name.to_string(),
                        wanted_name: String::new(),
                        owned_paint_id: None,
                        owned_custom_hex: None,
                        paint_id,
                        custom_paint_hex: None,
                        asset_package: String::new(),
                        slot: Some(slot_name),
                        timestamp: None,
                    });
                }
            }

            return Ok(("Shared Preset".to_string(), swaps, Vec::new(), None));
        }
    }

    Err("Not a valid preset code.".into())
}

#[tauri::command]
pub async fn export_preset_code(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let f = load_preset_file(&app);
    let preset = f
        .presets
        .iter()
        .find(|p| p.id == id)
        .ok_or("Preset not found.")?;
    code_for_preset(preset)
}

#[tauri::command]
pub async fn import_preset_code(
    app: tauri::AppHandle,
    code: String,
) -> Result<Preset, String> {
    let (name, swaps, maps, active_map_id) = parse_code(&code)?;
    if swaps.is_empty() && maps.is_empty() {
        return Err("Preset code contains no swaps or maps.".into());
    }
    let mut f = load_preset_file(&app);
    if f.presets.len() >= MAX_PRESETS {
        return Err(format!("Preset limit reached ({MAX_PRESETS}). Delete one first."));
    }
    let existing = f.presets.iter_mut().find(|p| p.name == name).map(|p| {
        p.swaps = swaps.clone();
        p.maps = maps.clone();
        p.active_map_id = active_map_id.clone();
        p.created_at = crate::now_iso8601_utc();
        p.clone()
    });
    if let Some(updated) = existing {
        save_preset_file(&app, &f);
        append_history(&app, "preset_save", &swaps, &format!("imported preset '{name}' (overwrote)"));
        return Ok(updated);
    }
    let preset = Preset {
        id: generate_preset_uuid(),
        name,
        created_at: crate::now_iso8601_utc(),
        swaps: swaps.clone(),
        maps,
        active_map_id,
    };
    f.presets.push(preset.clone());
    save_preset_file(&app, &f);
    append_history(&app, "preset_save", &swaps, "imported preset from code");
    Ok(preset)
}

#[tauri::command]
pub async fn random_swap_plan(
    app: tauri::AppHandle,
    owned_ids: Vec<i32>,
) -> Result<Vec<SwapEntry>, String> {
    use rand::seq::SliceRandom;
    let items = crate::get_items(app.clone(), None).await?;
    let swappable: Vec<&crate::Item> = items.iter().filter(|i| !crate::is_non_swappable(i)).collect();
    let mut rng = rand::thread_rng();

    let categories: [(&str, i32); 7] = [
        ("body", 23),
        ("wheels", 376),
        ("rocketboost", 63),
        ("goalexplosion", 1903),
        ("trail", 1948),
        ("topper", 232),
        ("antenna", 16),
    ];

    let mut plan = Vec::new();

    for &(slot, default_donor_id) in &categories {

        let donor = owned_ids
            .iter()
            .find_map(|oid| {
                items.iter().find(|i| i.id == *oid && crate::norm_item_slot(&i.slot) == slot)
            })
            .or_else(|| {

                items.iter().find(|i| i.id == default_donor_id)
            })
            .or_else(|| {

                swappable.iter().find(|i| crate::norm_item_slot(&i.slot) == slot && i.quality.eq_ignore_ascii_case("Common")).copied()
            })
            .or_else(|| {

                swappable.iter().find(|i| crate::norm_item_slot(&i.slot) == slot).copied()
            });

        let Some(donor) = donor else { continue };

        let candidates: Vec<&&crate::Item> = swappable
            .iter()
            .filter(|c| crate::norm_item_slot(&c.slot) == slot && c.id != donor.id)
            .collect();

        if candidates.is_empty() {
            continue;
        }

        let premium_candidates: Vec<&&&crate::Item> = candidates
            .iter()
            .filter(|c| !c.quality.eq_ignore_ascii_case("Common"))
            .collect();

        let pick = if !premium_candidates.is_empty() {
            ***premium_candidates.choose(&mut rng).unwrap()
        } else {
            **candidates.choose(&mut rng).unwrap()
        };

        plan.push(SwapEntry {
            owned_id: donor.id,
            wanted_id: pick.id,
            owned_name: donor.product.clone(),
            wanted_name: pick.product.clone(),
            owned_paint_id: None,
            owned_custom_hex: None,
            paint_id: 0,
            custom_paint_hex: None,
            asset_package: donor.asset_package.clone(),
            slot: Some(donor.slot.clone()),
            timestamp: Some(chrono::Utc::now().to_rfc3339()),
        });
    }

    if plan.is_empty() {
        return Err("Could not generate a random car loadout. Check your items database.".into());
    }

    Ok(plan)
}

#[tauri::command]
pub async fn apply_swap_plan(
    app: tauri::AppHandle,
    plan: Vec<SwapEntry>,
) -> Result<Vec<String>, String> {
    let config = crate::get_config(app.clone()).await?;
    if config.game_dir.is_empty() {
        return Err("Game directory not set".to_string());
    }
    let cooked = crate::upk::palette::resolve_cooked_dir(std::path::Path::new(&config.game_dir))
        .unwrap_or_else(|_| std::path::PathBuf::from(&config.game_dir));

    let mut results = Vec::new();
    let mut swaps = crate::load_swaps(&app);

    for s in &plan {
        swaps.retain(|x| x.owned_id != s.owned_id);
        swaps.push(s.clone());
        let paint_str = if s.paint_id > 0 {
            format!(" ({})", crate::upk::swapper::paint_label(s.paint_id))
        } else {
            String::new()
        };
        results.push(format!("OK  {} → {}{}", s.owned_name, s.wanted_name, paint_str));
    }

    crate::save_swaps(&app, &swaps);
    if let Err(e) = crate::sync_all_swaps_to_tagame(&app, &cooked, &swaps).await {
        return Err(format!("Failed to apply random loadout: {e}"));
    }

    append_history(&app, "random", &plan, "random loadout applied");
    Ok(results)
}

#[tauri::command]
pub async fn get_swap_history(app: tauri::AppHandle) -> Result<Vec<HistoryEntry>, String> {
    Ok(load_history_file(&app).history)
}

#[tauri::command]
pub async fn clear_swap_history(app: tauri::AppHandle) -> Result<(), String> {
    save_history_file(&app, &HistoryFile::default());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_14slot_binary_encode_length_is_exact_78_chars() {
        let swaps = vec![
            SwapEntry {
                owned_id: 23,
                wanted_id: 4284,
                owned_name: "Octane".into(),
                wanted_name: "Fennec".into(),
                owned_paint_id: None,
                owned_custom_hex: None,
                paint_id: 12,
                custom_paint_hex: None,
                asset_package: "body_grain".into(),
                slot: Some("Body".into()),
                timestamp: None,
            },
            SwapEntry {
                owned_id: 376,
                wanted_id: 1565,
                owned_name: "OEM".into(),
                wanted_name: "Cristiano".into(),
                owned_paint_id: None,
                owned_custom_hex: None,
                paint_id: 3,
                custom_paint_hex: None,
                asset_package: "wheel_cristiano".into(),
                slot: Some("Wheels".into()),
                timestamp: None,
            },
        ];

        let code = encode_14slot_binary(&swaps);
        assert_eq!(code.len(), 78, "14-slot binary base64 code must be exactly 78 characters");

        let (name, decoded_swaps, maps, active_map) = parse_code(&code).expect("must parse code");
        assert_eq!(name, "Shared Preset");
        assert!(maps.is_empty());
        assert!(active_map.is_none());
        assert_eq!(decoded_swaps.len(), 2);

        let body_swap = decoded_swaps.iter().find(|s| s.slot.as_deref() == Some("Body")).expect("body slot");
        assert_eq!(body_swap.wanted_id, 4284);
        assert_eq!(body_swap.paint_id, 12);

        let wheel_swap = decoded_swaps.iter().find(|s| s.slot.as_deref() == Some("Wheels")).expect("wheels slot");
        assert_eq!(wheel_swap.wanted_id, 1565);
        assert_eq!(wheel_swap.paint_id, 3);
    }

    #[test]
    fn test_parse_legacy_v1_json_code() {
        let preset = Preset {
            id: "test-id".into(),
            name: "My Legacy Preset".into(),
            created_at: "2026-09-28T00:00:00Z".into(),
            swaps: vec![
                SwapEntry {
                    owned_id: 23,
                    wanted_id: 4284,
                    owned_name: "Octane".into(),
                    wanted_name: "Fennec".into(),
                    owned_paint_id: None,
                    owned_custom_hex: None,
                    paint_id: 3,
                    custom_paint_hex: None,
                    asset_package: "body_grain".into(),
                    slot: Some("Body".into()),
                    timestamp: None,
                },
            ],
            maps: vec![],
            active_map_id: None,
        };

        let payload = serde_json::json!({
            "v": 1,
            "name": preset.name,
            "swaps": preset.swaps,
            "maps": preset.maps,
            "active_map_id": preset.active_map_id,
        }).to_string();
        let sig = sign_preset_payload(payload.as_bytes());
        let legacy_code = format!("1.{}.{}", B64.encode(payload.as_bytes()), B64.encode(sig));

        let (name, swaps, _, _) = parse_code(&legacy_code).expect("must parse legacy code");
        assert_eq!(name, "My Legacy Preset");
        assert_eq!(swaps.len(), 1);
        assert_eq!(swaps[0].wanted_id, 4284);
    }

    #[test]
    fn test_parse_code_exceeding_50_swaps_rejected() {
        let mut swaps = Vec::new();
        for _ in 0..51 {
            swaps.push(SwapEntry {
                owned_id: 23,
                wanted_id: 4284,
                owned_name: "Octane".into(),
                wanted_name: "Fennec".into(),
                owned_paint_id: None,
                owned_custom_hex: None,
                paint_id: 0,
                custom_paint_hex: None,
                asset_package: "body_grain".into(),
                slot: Some("Body".into()),
                timestamp: None,
            });
        }
        let payload = serde_json::json!({
            "v": 1,
            "name": "Too Many Items",
            "swaps": swaps,
            "maps": [],
            "active_map_id": null,
        }).to_string();
        let sig = sign_preset_payload(payload.as_bytes());
        let code = format!("1.{}.{}", B64.encode(payload.as_bytes()), B64.encode(sig));

        let res = parse_code(&code);
        assert!(res.is_err(), "Must reject preset with >50 swaps");
        assert!(res.unwrap_err().contains("contains more than 50 swaps"));
    }

    // Fixed vectors, checked against an independent implementation (OpenSSL). They must never change:
    // a share code made by one version of the app has to be accepted by the next one.
    const CODE_14_SLOTS: &str = "vBAMAAAAHQYDAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAJOl1MLjN2asovCJcw-uDlg";
    const CODE_JSON: &str = "1.eyJ2IjoxLCJuYW1lIjoiRml4ZWQiLCJzd2FwcyI6W10sIm1hcHMiOltdLCJhY3RpdmVfbWFwX2lkIjoibTEifQ.sDevRDnoi0ID2rygTzbQuNA8dPR9mcUjmW7fTI7oASQ";
    const CODE_ZLIB: &str = "z.eJyrVipTsjLUUcpLzE1VslJyy6xITVHSUSouTywoVrKKjtVRyoWzEpNLMstS43MTC-IzU5SslHINlWoBekEUEQ.MEPn2fRdH4WFoObd2AZ6LmMsDXl_7NovNsSPWxzunRY";

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn signature_gives_fixed_bytes() {
        let bytes: Vec<u8> = (0..200).map(|i| i as u8).collect();
        assert_eq!(hex(&sign_preset_payload(&[])), "add8a90e8b9b105b068b4eed38558081dc4bee04bcdcb2a1768d8ee71e8d278c");
        assert_eq!(hex(&sign_preset_payload(&bytes[..42])), "b6bc49c12f195ff038fa60e0cb0c48529b3f2319250c1753b889b387bebd70bb");
        assert_eq!(hex(&sign_preset_payload(&bytes)), "9118195aaf43de70ecdb0204aa567f542e68a7ad3ea2b45ff46e8d5c83928937");
    }

    #[test]
    fn sha1_and_sha256_give_fixed_bytes() {
        use sha1::Digest as _;
        assert_eq!(hex(&sha1::Sha1::digest(b"VelocityRL")), "0f8a0c8fdba21041b3094884d5c4140c50b3301e");
        assert_eq!(hex(&Sha256::digest(b"VelocityRL")), "93e0a235e02d6fa38e43e00309813469ad2c0f0737564df72cd8b2887a2098c7");
    }

    #[test]
    fn share_codes_stay_the_same() {
        let (_, swaps, _, _) = parse_code(CODE_14_SLOTS).expect("14-slot code");
        let ids: Vec<(i32, i32)> = swaps.iter().map(|s| (s.wanted_id, s.paint_id)).collect();
        assert_eq!(ids, [(4284, 12), (1565, 3)]);
        assert_eq!(encode_14slot_binary(&swaps), CODE_14_SLOTS);

        for code in [CODE_JSON, CODE_ZLIB] {
            let (name, swaps, maps, active_map_id) = parse_code(code).expect("signed code");
            assert_eq!(name, "Fixed");
            assert!(swaps.is_empty() && maps.is_empty());
            assert_eq!(active_map_id.as_deref(), Some("m1"));
        }
    }

    #[test]
    fn a_modified_share_code_is_rejected() {
        for code in [CODE_14_SLOTS, CODE_JSON, CODE_ZLIB] {
            let mut bytes = code.as_bytes().to_vec();
            let i = bytes.len() - 10;
            bytes[i] = if bytes[i] == b'A' { b'B' } else { b'A' };
            let changed = String::from_utf8(bytes).unwrap();
            assert!(parse_code(&changed).is_err(), "{changed}");
        }
    }

    #[test]
    fn preset_ids_are_8_varied_hex_digits() {
        let ids: Vec<String> = (0..200).map(|_| generate_preset_uuid()).collect();
        for id in &ids {
            assert_eq!(id.len(), 8);
            assert!(id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')), "{id}");
        }
        let digits: std::collections::HashSet<char> = ids.iter().flat_map(|id| id.chars()).collect();
        assert_eq!(digits.len(), 16);
    }
}
