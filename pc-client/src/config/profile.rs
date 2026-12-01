use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AimActivationMode {
    Toggle,
    Hold,
}

impl Default for AimActivationMode {
    fn default() -> Self {
        Self::Toggle
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TapMode {
    Tap,
    Hold,
    Toggle,
}

impl Default for TapMode {
    fn default() -> Self {
        Self::Hold
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum BadgeOffset {
    Center,
    Left,
    Right,
}

impl Default for BadgeOffset {
    fn default() -> Self {
        Self::Center
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LootDirection {
    Vertical,
    Horizontal,
}

impl Default for LootDirection {
    fn default() -> Self {
        Self::Vertical
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSettings {
    #[serde(default = "default_aim_key")]
    pub aim_toggle_key: String,
    #[serde(default)]
    pub aim_activation_mode: AimActivationMode,
    #[serde(default = "default_sens")]
    pub aim_sensitivity_x: f32,
    #[serde(default = "default_sens")]
    pub aim_sensitivity_y: f32,
    #[serde(default = "default_ads_scale")]
    pub ads_sensitivity_scale: f32,
    #[serde(default)]
    pub mouse_smoothing: f32,
    #[serde(default = "default_scroll_dist")]
    pub scroll_swipe_distance: f32,
    #[serde(default = "default_opacity")]
    pub hud_opacity: f32,
    #[serde(default)]
    pub cursor_unlock_keys: Vec<String>,
}

fn default_aim_key() -> String {
    "LCTRL".to_string()
}
fn default_sens() -> f32 {
    1.2
}
fn default_ads_scale() -> f32 {
    0.65
}
fn default_scroll_dist() -> f32 {
    0.075
}
fn default_opacity() -> f32 {
    0.45
}

impl Default for ProfileSettings {
    fn default() -> Self {
        Self {
            aim_toggle_key: default_aim_key(),
            aim_activation_mode: AimActivationMode::Toggle,
            aim_sensitivity_x: 1.25,
            aim_sensitivity_y: 1.05,
            ads_sensitivity_scale: default_ads_scale(),
            mouse_smoothing: 0.0,
            scroll_swipe_distance: default_scroll_dist(),
            hud_opacity: 0.45,
            cursor_unlock_keys: vec!["TAB".to_string(), "M".to_string()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MappingWidget {
    Dpad {
        id: String,
        label: String,
        x: f32,
        y: f32,
        radius: f32,
        up: String,
        down: String,
        left: String,
        right: String,
        #[serde(default)]
        walk_modifier: Option<String>,
        #[serde(default = "default_walk_scale")]
        walk_radius_scale: f32,
    },
    AimArea {
        id: String,
        label: String,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        #[serde(default = "default_recenter")]
        recenter_margin: f32,
    },
    Tap {
        id: String,
        label: String,
        key: String,
        x: f32,
        y: f32,
        #[serde(default)]
        mode: TapMode,
        #[serde(default)]
        require_aim_mode: bool,
        #[serde(default)]
        contextual: bool,
        #[serde(default)]
        priority: i32,
        #[serde(default)]
        badge_offset: BadgeOffset,
        #[serde(default)]
        icon_template: Option<Vec<u8>>,
    },
    FreeLook {
        id: String,
        label: String,
        key: String,
        x: f32,
        y: f32,
        #[serde(default = "default_sens")]
        sensitivity: f32,
    },
    LootList {
        id: String,
        label: String,
        x: f32,
        y: f32,
        #[serde(default)]
        direction: LootDirection,
        #[serde(default = "default_loot_spacing")]
        spacing: f32,
        #[serde(default = "default_loot_keys")]
        keys: Vec<String>,
        #[serde(default)]
        contextual: bool,
        #[serde(default)]
        badge_offset: BadgeOffset,
        #[serde(default)]
        icon_template: Option<Vec<u8>>,
    },
}

fn default_walk_scale() -> f32 {
    0.45
}
fn default_recenter() -> f32 {
    0.05
}
fn default_loot_spacing() -> f32 {
    0.065
}
fn default_loot_keys() -> Vec<String> {
    vec![
        "F".to_string(),
        "G".to_string(),
        "H".to_string(),
        "J".to_string(),
        "K".to_string(),
        "L".to_string(),
    ]
}

impl MappingWidget {
    pub fn id(&self) -> &str {
        match self {
            Self::Dpad { id, .. }
            | Self::AimArea { id, .. }
            | Self::Tap { id, .. }
            | Self::FreeLook { id, .. }
            | Self::LootList { id, .. } => id,
        }
    }

    #[allow(dead_code)]
    pub fn label(&self) -> &str {
        match self {
            Self::Dpad { label, .. }
            | Self::AimArea { label, .. }
            | Self::Tap { label, .. }
            | Self::FreeLook { label, .. }
            | Self::LootList { label, .. } => label,
        }
    }

    pub fn position(&self) -> (f32, f32) {
        match self {
            Self::Dpad { x, y, .. }
            | Self::AimArea { x, y, .. }
            | Self::Tap { x, y, .. }
            | Self::FreeLook { x, y, .. }
            | Self::LootList { x, y, .. } => (*x, *y),
        }
    }

    pub fn set_position(&mut self, nx: f32, ny: f32) {
        let cx = nx.clamp(0.0, 1.0);
        let cy = ny.clamp(0.0, 1.0);
        match self {
            Self::Dpad { x, y, .. }
            | Self::AimArea { x, y, .. }
            | Self::Tap { x, y, .. }
            | Self::FreeLook { x, y, .. }
            | Self::LootList { x, y, .. } => {
                *x = cx;
                *y = cy;
            }
        }
    }

    pub fn bound_keys(&self) -> Vec<&str> {
        match self {
            Self::Dpad {
                up,
                down,
                left,
                right,
                walk_modifier,
                ..
            } => {
                let mut keys = vec![up.as_str(), down.as_str(), left.as_str(), right.as_str()];
                if let Some(m) = walk_modifier {
                    keys.push(m.as_str());
                }
                keys
            }
            Self::AimArea { .. } => vec![],
            Self::Tap { key, .. } | Self::FreeLook { key, .. } => vec![key.as_str()],
            Self::LootList { keys, .. } => keys.iter().map(|s| s.as_str()).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeymapProfile {
    pub profile_name: String,
    #[serde(default)]
    pub package_hint: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: ProfileSettings,
    #[serde(default)]
    pub mappings: Vec<MappingWidget>,
}

fn default_version() -> u32 {
    1
}

impl KeymapProfile {
    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("Read failed: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {e}"))
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Dir create failed: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("Serialize failed: {e}"))?;
        fs::write(path, json).map_err(|e| format!("Write failed: {e}"))
    }
}
