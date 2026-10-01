/*
 * velocityrl
 * Copyright (c) 2026 bits (https://github.com/bitsfdb/velocityrl)
 * 
 * Licensed under the GNU General Public License v3.0.
 * unauthorized rebranding or stripping of this copyright notice is strictly prohibited.
 */
use serde::{Deserialize, Serialize};

pub const VRL_BUILD_ID: i64 = -659612010;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MaintenanceConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub message: String,
}

impl Default for MaintenanceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            message: "VelocityRL servers undergoing routine maintenance.".to_string(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FeatureFlags {
    #[serde(default = "default_true")]
    pub psynet_proxy: bool,
    #[serde(default = "default_true")]
    pub item_swapper: bool,
    #[serde(default = "default_true")]
    pub custom_titles: bool,
    #[serde(default = "default_true")]
    pub fake_ranks: bool,
    #[serde(default = "default_true")]
    pub camera_spoof: bool,
    #[serde(default = "default_true")]
    pub rich_palette: bool,
    #[serde(default = "default_true")]
    pub dynamic_logos: bool,
    #[serde(default = "default_true")]
    pub blog_motd: bool,
    #[serde(default = "default_true")]
    pub workshop_browser: bool,
    #[serde(default = "default_false")]
    pub workshop_upload_enabled: bool,
    #[serde(default = "default_true")]
    pub live_tracker_overlay: bool,
    #[serde(default = "default_true")]
    pub name_spoof: bool,
    #[serde(default = "default_true")]
    pub leaderboard_spoof: bool,
    #[serde(default = "default_true")]
    pub credit_spoof: bool,
    #[serde(default = "default_true")]
    pub tagame_swapper: bool,
    #[serde(default = "default_true")]
    pub custom_avatar: bool,
    #[serde(default = "default_true")]
    pub auto_updater: bool,
    #[serde(default = "default_false")]
    pub replay_analysis_v2: bool,
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            psynet_proxy: true,
            item_swapper: true,
            custom_titles: true,
            fake_ranks: true,
            camera_spoof: true,
            rich_palette: true,
            dynamic_logos: true,
            blog_motd: true,
            workshop_browser: true,
            workshop_upload_enabled: false,
            live_tracker_overlay: true,
            name_spoof: true,
            leaderboard_spoof: true,
            credit_spoof: true,
            tagame_swapper: true,
            custom_avatar: true,
            auto_updater: true,
            replay_analysis_v2: false,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct AnnouncementConfig {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub text: String,
}

pub fn get_client_build_id() -> i64 {
    option_env!("VRL_BUILD_ID")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(VRL_BUILD_ID)
}

fn deserialize_build_ids<'de, D>(deserializer: D) -> Result<Vec<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrVec {
        Int(i64),
        Vec(Vec<i64>),
    }
    match Option::<IntOrVec>::deserialize(deserializer)? {
        Some(IntOrVec::Int(n)) => Ok(vec![n]),
        Some(IntOrVec::Vec(v)) => Ok(v),
        None => Ok(Vec::new()),
    }
}

pub fn is_build_supported() -> bool {
    let feat = get_cached_features();
    let client_build = get_client_build_id();
    !feat.blacklisted_builds.contains(&client_build)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FeaturesConfig {
    #[serde(default = "default_version")]
    pub version: i32,
    #[serde(
        default,
        deserialize_with = "deserialize_build_ids",
        alias = "blacklisted_build_nums",
        alias = "blacklisted_build_num",
        alias = "blacklisted_build"
    )]
    pub blacklisted_builds: Vec<i64>,
    #[serde(default)]
    pub maintenance: MaintenanceConfig,
    #[serde(default)]
    pub flags: FeatureFlags,
    #[serde(default)]
    pub announcement: AnnouncementConfig,
    #[serde(default)]
    pub build_outdated: bool,
    #[serde(default)]
    pub client_build_num: i64,
    #[serde(default)]
    pub cache: CacheConfig,
}

fn default_version() -> i32 {
    1
}

fn default_items_ttl() -> u64 { 172800 }  // 2 days
fn default_titles_ttl() -> u64 { 172800 } // 2 days

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CacheConfig {
    #[serde(default = "default_items_ttl")]
    pub items_ttl_seconds: u64,
    #[serde(default = "default_titles_ttl")]
    pub titles_ttl_seconds: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            items_ttl_seconds: default_items_ttl(),
            titles_ttl_seconds: default_titles_ttl(),
        }
    }
}

impl Default for FeaturesConfig {
    fn default() -> Self {
        Self {
            version: 1,
            blacklisted_builds: Vec::new(),
            maintenance: MaintenanceConfig::default(),
            flags: FeatureFlags::default(),
            announcement: AnnouncementConfig::default(),
            build_outdated: false,
            client_build_num: get_client_build_id(),
            cache: CacheConfig::default(),
        }
    }
}

/// VelocityRL Safe: features are fixed at build time. Upstream fetched them from its server, which
/// could also blacklist builds remotely. Only the local file-patching features stay on.
fn safe_features() -> FeaturesConfig {
    let mut feat = FeaturesConfig::default();
    feat.flags = FeatureFlags {
        psynet_proxy: false,
        item_swapper: true,
        custom_titles: false,
        fake_ranks: false,
        camera_spoof: false,
        rich_palette: true,
        dynamic_logos: false,
        blog_motd: false,
        workshop_browser: false,
        workshop_upload_enabled: false,
        live_tracker_overlay: false,
        name_spoof: false,
        leaderboard_spoof: false,
        credit_spoof: false,
        tagame_swapper: true,
        custom_avatar: false,
        auto_updater: false,
        replay_analysis_v2: false,
    };
    feat.client_build_num = get_client_build_id();
    feat
}

#[tauri::command]
pub async fn get_features() -> Result<FeaturesConfig, String> {
    Ok(safe_features())
}

pub fn get_cached_features() -> FeaturesConfig {
    safe_features()
}
