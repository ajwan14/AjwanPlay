use crate::config::profile::MappingWidget;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const SIG_SIZE: usize = 24;
pub const SIG_LEN: usize = SIG_SIZE * SIG_SIZE;
const MATCH_THRESHOLD: f32 = 0.58;
const SHOW_HITS_REQUIRED: u8 = 2;
const HIDE_MISSES_REQUIRED: u8 = 3;

/// Extracts a 24x24 normalized edge-gradient signature around normalized (nx, ny)
/// from an RGBA frame. Tolerant to changing backgrounds behind translucent UI buttons.
pub fn extract_edge_signature(
    rgba: &[u8],
    img_w: u32,
    img_h: u32,
    nx: f32,
    ny: f32,
) -> Option<Vec<u8>> {
    if img_w < 32 || img_h < 32 || rgba.len() < (img_w as usize) * (img_h as usize) * 4 {
        return None;
    }
    // Sample a ~4.5% width x 8% height box around the button center
    let roi_w = ((img_w as f32 * 0.045) as i32).max(26);
    let roi_h = ((img_h as f32 * 0.080) as i32).max(26);
    let cx = (nx.clamp(0.0, 1.0) * img_w as f32) as i32;
    let cy = (ny.clamp(0.0, 1.0) * img_h as f32) as i32;
    let x0 = (cx - roi_w / 2).clamp(1, img_w as i32 - roi_w - 2);
    let y0 = (cy - roi_h / 2).clamp(1, img_h as i32 - roi_h - 2);

    let mut sig = vec![0u8; SIG_LEN];
    let w_usize = img_w as usize;

    let luma = |px: i32, py: i32| -> i32 {
        let idx = (py as usize * w_usize + px as usize) * 4;
        (rgba[idx] as i32 * 77 + rgba[idx + 1] as i32 * 150 + rgba[idx + 2] as i32 * 29) >> 8
    };

    for gy in 0..SIG_SIZE {
        let py = y0 + (gy as i32 * roi_h) / SIG_SIZE as i32;
        for gx in 0..SIG_SIZE {
            let px = x0 + (gx as i32 * roi_w) / SIG_SIZE as i32;
            let dx = (luma(px + 1, py) - luma(px - 1, py)).abs();
            let dy = (luma(px, py + 1) - luma(px, py - 1)).abs();
            sig[gy * SIG_SIZE + gx] = (dx + dy).min(255) as u8;
        }
    }
    Some(sig)
}

/// Normalized Cross-Correlation (NCC) between two edge signatures in [-1.0, 1.0].
pub fn ncc_similarity(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let n = a.len() as f32;
    let mean_a = a.iter().map(|&v| v as f32).sum::<f32>() / n;
    let mean_b = b.iter().map(|&v| v as f32).sum::<f32>() / n;

    let mut num = 0.0f32;
    let mut den_a = 0.0f32;
    let mut den_b = 0.0f32;
    for (&va, &vb) in a.iter().zip(b.iter()) {
        let da = va as f32 - mean_a;
        let db = vb as f32 - mean_b;
        num += da * db;
        den_a += da * da;
        den_b += db * db;
    }
    let denom = (den_a * den_b).sqrt();
    if denom < 1e-3 {
        return 0.0;
    }
    num / denom
}

#[derive(Default)]
struct TrackState {
    visible: bool,
    hit_streak: u8,
    miss_streak: u8,
}

/// Runs periodically (10 Hz) on the latest RGBA frame to detect which contextual
/// PUBG Mobile buttons (Drive, Get In, Open, Exit, Parachute, Rescue) are visible.
pub struct SmartDetector {
    last_check: Instant,
    interval: Duration,
    tracks: HashMap<String, TrackState>,
    active_ids: HashSet<String>,
}

impl Default for SmartDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl SmartDetector {
    pub fn new() -> Self {
        Self {
            last_check: Instant::now() - Duration::from_secs(1),
            interval: Duration::from_millis(100),
            tracks: HashMap::new(),
            active_ids: HashSet::new(),
        }
    }

    pub fn active_ids(&self) -> &HashSet<String> {
        &self.active_ids
    }

    /// Evaluates contextual widgets if >= 100ms elapsed. Returns true if active set changed.
    pub fn update(
        &mut self,
        rgba: &[u8],
        img_w: u32,
        img_h: u32,
        mappings: &[MappingWidget],
    ) -> bool {
        if self.last_check.elapsed() < self.interval {
            return false;
        }
        self.last_check = Instant::now();
        self.evaluate_now(rgba, img_w, img_h, mappings)
    }

    pub fn evaluate_now(
        &mut self,
        rgba: &[u8],
        img_w: u32,
        img_h: u32,
        mappings: &[MappingWidget],
    ) -> bool {
        let mut changed = false;

        for w in mappings {
            let matched = match w {
                MappingWidget::Tap {
                    id,
                    x,
                    y,
                    contextual: true,
                    icon_template: Some(ref tpl),
                    ..
                }
                | MappingWidget::LootList {
                    id,
                    x,
                    y,
                    contextual: true,
                    icon_template: Some(ref tpl),
                    ..
                } => {
                    let m = extract_edge_signature(rgba, img_w, img_h, *x, *y)
                        .map(|live| ncc_similarity(&live, tpl) >= MATCH_THRESHOLD)
                        .unwrap_or(false);
                    (id, m)
                }
                MappingWidget::LootList {
                    id,
                    x,
                    y,
                    contextual: true,
                    icon_template: None,
                    ..
                } => (id, detect_pubg_nearby_loot(rgba, img_w, img_h, *x, *y)),
                MappingWidget::Tap {
                    id,
                    x,
                    y,
                    contextual: true,
                    icon_template: None,
                    ..
                } if id.starts_with("ctx_firemode_") => {
                    (id, detect_pubg_fire_mode_label(rgba, img_w, img_h, *x, *y))
                }
                _ => continue,
            };

            let (id, is_match) = matched;
            let st = self.tracks.entry(id.clone()).or_default();
            if is_match {
                st.hit_streak = st.hit_streak.saturating_add(1);
                st.miss_streak = 0;
                if !st.visible && st.hit_streak >= SHOW_HITS_REQUIRED {
                    st.visible = true;
                    self.active_ids.insert(id.clone());
                    changed = true;
                }
            } else {
                st.miss_streak = st.miss_streak.saturating_add(1);
                st.hit_streak = 0;
                if st.visible && st.miss_streak >= HIDE_MISSES_REQUIRED {
                    st.visible = false;
                    self.active_ids.remove(id);
                    changed = true;
                }
            }
        }
        changed
    }
}

/// Built-in detector for PUBG Mobile's "Nearby:" loot box (yellow/gold highlight cards
/// or dark translucent loot column with crisp horizontal divider).
fn detect_pubg_nearby_loot(rgba: &[u8], img_w: u32, img_h: u32, nx: f32, ny: f32) -> bool {
    if img_w < 64 || img_h < 64 || rgba.len() < (img_w as usize) * (img_h as usize) * 4 {
        return false;
    }
    let x0 = ((nx - 0.04).clamp(0.0, 1.0) * img_w as f32) as usize;
    let x1 = ((nx + 0.07).clamp(0.0, 1.0) * img_w as f32) as usize;
    let y0 = ((ny - 0.03).clamp(0.0, 1.0) * img_h as f32) as usize;
    let y1 = ((ny + 0.22).clamp(0.0, 1.0) * img_h as f32) as usize;
    if x1 <= x0 || y1 <= y0 {
        return false;
    }

    let mut total = 0usize;
    let mut gold_hits = 0usize;
    let w = img_w as usize;

    for py in (y0..y1).step_by(4) {
        for px in (x0..x1).step_by(4) {
            let idx = (py * w + px) * 4;
            let r = rgba[idx] as i32;
            let g = rgba[idx + 1] as i32;
            let b = rgba[idx + 2] as i32;
            total += 1;
            // PUBG Mobile Nearby loot highlight card is warm gold/yellow (high R & G, low B)
            if r > 145 && g > 125 && b < 100 && (r - b) > 55 && (g - b) > 40 {
                gold_hits += 1;
            }
        }
    }
    total > 0 && (gold_hits * 100 / total) >= 8
}

/// Detects the white "Auto / Single / Burst" fire-mode label above the currently equipped
/// PUBG Mobile weapon slot (around y=0.82).
fn detect_pubg_fire_mode_label(rgba: &[u8], img_w: u32, img_h: u32, nx: f32, ny: f32) -> bool {
    if img_w < 64 || img_h < 64 || rgba.len() < (img_w as usize) * (img_h as usize) * 4 {
        return false;
    }
    let x0 = ((nx - 0.025).clamp(0.0, 1.0) * img_w as f32) as usize;
    let x1 = ((nx + 0.025).clamp(0.0, 1.0) * img_w as f32) as usize;
    let y0 = ((ny - 0.022).clamp(0.0, 1.0) * img_h as f32) as usize;
    let y1 = ((ny + 0.022).clamp(0.0, 1.0) * img_h as f32) as usize;
    if x1 <= x0 || y1 <= y0 {
        return false;
    }

    let mut total = 0usize;
    let mut bright_hits = 0usize;
    let w = img_w as usize;

    for py in (y0..y1).step_by(2) {
        for px in (x0..x1).step_by(2) {
            let idx = (py * w + px) * 4;
            let r = rgba[idx] as i32;
            let g = rgba[idx + 1] as i32;
            let b = rgba[idx + 2] as i32;
            total += 1;
            if r > 185 && g > 185 && b > 185 {
                bright_hits += 1;
            }
        }
    }
    total > 0 && (bright_hits * 100 / total) >= 6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::profile::{BadgeOffset, TapMode};

    fn make_frame_with_icon(w: u32, h: u32, icon_cx: f32, icon_cy: f32, draw_icon: bool) -> Vec<u8> {
        let mut rgba = vec![40u8; (w * h * 4) as usize];
        for i in 0..(w * h) as usize {
            rgba[i * 4 + 3] = 255;
        }
        if draw_icon {
            let cx = (icon_cx * w as f32) as i32;
            let cy = (icon_cy * h as f32) as i32;
            for py in (cy - 12)..=(cy + 12) {
                for px in (cx - 12)..=(cx + 12) {
                    if (px - cx).abs() == 8 || (py - cy).abs() == 8 {
                        let idx = (py as usize * w as usize + px as usize) * 4;
                        rgba[idx] = 240;
                        rgba[idx + 1] = 240;
                        rgba[idx + 2] = 240;
                    }
                }
            }
        }
        rgba
    }

    #[test]
    fn smart_detector_shows_and_hides_with_hysteresis() {
        let w = 640;
        let h = 360;
        let frame_with = make_frame_with_icon(w, h, 0.70, 0.48, true);
        let frame_without = make_frame_with_icon(w, h, 0.70, 0.48, false);
        let tpl = extract_edge_signature(&frame_with, w, h, 0.70, 0.48).unwrap();

        let mappings = vec![MappingWidget::Tap {
            id: "drive".to_string(),
            label: "Drive".to_string(),
            key: "F".to_string(),
            x: 0.70,
            y: 0.48,
            mode: TapMode::Tap,
            require_aim_mode: false,
            contextual: true,
            priority: 30,
            badge_offset: BadgeOffset::Left,
            icon_template: Some(tpl),
        }];

        let mut det = SmartDetector::new();
        // 1st hit: not visible yet (hysteresis = 2)
        det.evaluate_now(&frame_with, w, h, &mappings);
        assert!(!det.active_ids().contains("drive"));
        // 2nd hit: becomes visible
        det.evaluate_now(&frame_with, w, h, &mappings);
        assert!(det.active_ids().contains("drive"));

        // 2 misses: still visible (hysteresis = 3)
        det.evaluate_now(&frame_without, w, h, &mappings);
        det.evaluate_now(&frame_without, w, h, &mappings);
        assert!(det.active_ids().contains("drive"));
        // 3rd miss: hidden
        det.evaluate_now(&frame_without, w, h, &mappings);
        assert!(!det.active_ids().contains("drive"));
    }

    #[test]
    fn smart_detector_picks_active_weapon_fire_mode() {
        let w = 640;
        let h = 360;
        let mut frame = make_frame_with_icon(w, h, 0.415, 0.820, true);
        // Make bright white text block at Weapon 1 fire-mode label (0.415, 0.820)
        let cx = (0.415 * w as f32) as usize;
        let cy = (0.820 * h as f32) as usize;
        for py in (cy - 4)..=(cy + 4) {
            for px in (cx - 8)..=(cx + 8) {
                let idx = (py * w as usize + px) * 4;
                frame[idx] = 240;
                frame[idx + 1] = 240;
                frame[idx + 2] = 240;
            }
        }

        let mappings = vec![
            MappingWidget::Tap {
                id: "ctx_firemode_w1".to_string(),
                label: "Mode W1".to_string(),
                key: "B".to_string(),
                x: 0.415,
                y: 0.820,
                mode: TapMode::Tap,
                require_aim_mode: false,
                contextual: true,
                priority: 20,
                badge_offset: BadgeOffset::Center,
                icon_template: None,
            },
            MappingWidget::Tap {
                id: "ctx_firemode_w2".to_string(),
                label: "Mode W2".to_string(),
                key: "B".to_string(),
                x: 0.535,
                y: 0.820,
                mode: TapMode::Tap,
                require_aim_mode: false,
                contextual: true,
                priority: 20,
                badge_offset: BadgeOffset::Center,
                icon_template: None,
            },
        ];

        let mut det = SmartDetector::new();
        det.evaluate_now(&frame, w, h, &mappings);
        det.evaluate_now(&frame, w, h, &mappings);
        assert!(det.active_ids().contains("ctx_firemode_w1"));
        assert!(!det.active_ids().contains("ctx_firemode_w2"));
    }
}
