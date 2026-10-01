//! VelocityRL Safe: commands the upstream app exposed for features this build removes on purpose
//! (PsyNet MITM proxy, root CA / hosts / system proxy changes, live rank tracker, workshop map
//! downloads, auto-updater, remote diagnostics). They keep their names so the UI never hits an
//! unknown command, and refuse to run.

const DISABLED: &str = "Disabled in VelocityRL Safe (no proxy, no certificates, no network interception).";

const RL_PROCESS_NAMES: [&str; 4] = [
    "rocketleague.exe",
    "rocketleague_eac.exe",
    "rocketleague_eos.exe",
    "RocketLeague.exe",
];

#[tauri::command]
pub fn is_rocket_league_running() -> bool {
    crate::winprobe::find_process_any(&RL_PROCESS_NAMES).is_some()
}

/// No update channel: the upstream updater would replace this build with upstream binaries.
#[tauri::command]
pub async fn check_for_updates() -> Result<Option<String>, String> {
    Ok(None)
}

/// Frontend error reports stay in the local log; nothing is sent anywhere.
#[tauri::command]
pub async fn report_diagnostic(payload: serde_json::Value) -> Result<(), String> {
    crate::applog::event(&format!(
        "frontend diagnostic (local only): event={} context={} message={}",
        payload.get("event").and_then(|v| v.as_str()).unwrap_or(""),
        payload.get("context").and_then(|v| v.as_str()).unwrap_or(""),
        payload.get("message").and_then(|v| v.as_str()).unwrap_or("")
    ));
    Ok(())
}

#[tauri::command]
pub async fn clear_rocket_league_cache() -> Result<usize, String> {
    Ok(0)
}

macro_rules! disabled_commands {
    ($($name:ident),* $(,)?) => {
        $(
            #[tauri::command]
            pub async fn $name() -> Result<serde_json::Value, String> {
                Err(DISABLED.into())
            }
        )*
    };
}

disabled_commands!(
    check_config_psynet,
    delete_ca_certificates,
    ensure_psynet_hosts,
    get_connection_status,
    get_learned_identity,
    get_overlay_state,
    get_proxy_dir_override,
    get_psynet_config_json,
    get_psynet_spoof,
    get_psynet_status,
    install_update,
    preset_download_missing_maps,
    reset_session,
    restart_psynet_proxy,
    save_proxy_dir,
    save_psynet_config_json,
    save_psynet_spoof,
    set_click_through,
    set_overlay_config,
    set_player_identity,
    start_psynet_proxy,
    stop_psynet_proxy,
    test_simulate_match,
    tracker_apply_scale_opacity,
    tracker_center_overlay,
    tracker_close_overlay_window,
    tracker_ensure_stats_api,
    tracker_load_session,
    tracker_move_overlay_by,
    tracker_open_overlay_window,
    tracker_position_overlay,
    tracker_save_session,
    tracker_set_overlay_locked,
    tracker_set_overlay_size,
    tracker_set_playlist,
    tracker_start_dragging,
    update_player_skill,
    workshop_apply_map_preset,
    workshop_delete_map_preset,
    workshop_fetch_bakkes_maps,
    workshop_fetch_bakkes_versions,
    workshop_get_auth,
    workshop_get_installed,
    workshop_get_map_library,
    workshop_get_map_presets,
    workshop_import_bakkes_zip,
    workshop_install_custom_map,
    workshop_install_from_library,
    workshop_install_map,
    workshop_install_map_from_url,
    workshop_remove_from_library,
    workshop_restore,
    workshop_save_map_preset,
    workshop_search_maps,
    workshop_set_map_thumbnail,
);
