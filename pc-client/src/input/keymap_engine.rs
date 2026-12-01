use crate::config::profile::{AimActivationMode, KeymapProfile, LootDirection, MappingWidget, TapMode};
use crate::input::pointer_pool::{PointerPool, TouchPacket};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
struct AimState {
    pointer_id: Option<u8>,
    cur_x: f32,
    cur_y: f32,
}

#[derive(Debug, Default)]
struct DpadState {
    pointer_id: Option<u8>,
}

/// Translates PC keyboard & raw mouse events into Android multi-touch packets.
pub struct KeymapEngine {
    pool: PointerPool,
    pressed_keys: HashSet<String>,
    aim_mode: bool,
    ads_active: bool,
    auto_sprint: bool,
    smooth_dx: f32,
    smooth_dy: f32,
    auto_unlocked_by: Option<String>,
    aim_state: AimState,
    free_look_state: AimState,
    dpad_state: DpadState,
    tap_pointers: HashMap<String, u8>,
    direct_touch_pointer: Option<u8>,
    active_contextual: HashSet<String>,
}

impl Default for KeymapEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl KeymapEngine {
    pub fn new() -> Self {
        Self {
            pool: PointerPool::new(),
            pressed_keys: HashSet::new(),
            aim_mode: false,
            ads_active: false,
            auto_sprint: false,
            smooth_dx: 0.0,
            smooth_dy: 0.0,
            auto_unlocked_by: None,
            aim_state: AimState::default(),
            free_look_state: AimState::default(),
            dpad_state: DpadState::default(),
            tap_pointers: HashMap::new(),
            direct_touch_pointer: None,
            active_contextual: HashSet::new(),
        }
    }

    pub fn set_active_contextual(&mut self, ids: HashSet<String>) {
        self.active_contextual = ids;
    }

    pub fn is_aim_mode(&self) -> bool {
        self.aim_mode
    }

    pub fn set_aim_mode(&mut self, enabled: bool, profile: &KeymapProfile) -> Vec<TouchPacket> {
        let mut out = Vec::new();
        if self.aim_mode == enabled {
            return out;
        }
        self.aim_mode = enabled;
        if !enabled {
            self.ads_active = false;
            if let Some(pid) = self.aim_state.pointer_id.take() {
                if let Some(pkt) = self.pool.release(pid) {
                    out.push(pkt);
                }
            }
            if let Some(pid) = self.free_look_state.pointer_id.take() {
                if let Some(pkt) = self.pool.release(pid) {
                    out.push(pkt);
                }
            }
            // Release any aim-only tap widgets
            for w in &profile.mappings {
                if let MappingWidget::Tap {
                    id,
                    require_aim_mode: true,
                    ..
                } = w
                {
                    if let Some(pid) = self.tap_pointers.remove(id) {
                        if let Some(pkt) = self.pool.release(pid) {
                            out.push(pkt);
                        }
                    }
                }
            }
        } else if let Some(pid) = self.direct_touch_pointer.take() {
            if let Some(pkt) = self.pool.release(pid) {
                out.push(pkt);
            }
        }
        out
    }

    pub fn panic_release(&mut self, profile: &KeymapProfile) -> Vec<TouchPacket> {
        self.pressed_keys.clear();
        self.auto_unlocked_by = None;
        self.auto_sprint = false;
        self.ads_active = false;
        self.smooth_dx = 0.0;
        self.smooth_dy = 0.0;
        self.aim_state = AimState::default();
        self.free_look_state = AimState::default();
        self.dpad_state = DpadState::default();
        self.tap_pointers.clear();
        self.direct_touch_pointer = None;
        let _ = self.set_aim_mode(false, profile);
        self.pool.release_all()
    }

    pub fn on_key_event(&mut self, key: &str, down: bool, profile: &KeymapProfile) -> Vec<TouchPacket> {
        let key_upper = key.to_uppercase();
        let mut out = Vec::new();

        if down {
            if !self.pressed_keys.insert(key_upper.clone()) {
                return out; // Ignore key auto-repeat
            }
        } else if !self.pressed_keys.remove(&key_upper) {
            return out;
        }

        // 1. Mode Tembak / Aim Toggle Key (default LCTRL)
        if key_upper == profile.settings.aim_toggle_key.to_uppercase() {
            match profile.settings.aim_activation_mode {
                AimActivationMode::Toggle => {
                    if down {
                        self.auto_unlocked_by = None;
                        out.extend(self.set_aim_mode(!self.aim_mode, profile));
                    }
                }
                AimActivationMode::Hold => {
                    self.auto_unlocked_by = None;
                    out.extend(self.set_aim_mode(down, profile));
                }
            }
            return out;
        }

        // 2. Smart Auto-Unlock Cursor (e.g. TAB for Bag, M for Map) & ESC Auto-Restore
        if down && key_upper == "ESC" && self.auto_unlocked_by.is_some() {
            self.auto_unlocked_by = None;
            out.extend(self.set_aim_mode(true, profile));
            return out;
        }
        if down
            && profile
                .settings
                .cursor_unlock_keys
                .iter()
                .any(|k| k.eq_ignore_ascii_case(&key_upper))
        {
            if self.aim_mode {
                self.auto_unlocked_by = Some(key_upper.clone());
                out.extend(self.set_aim_mode(false, profile));
            } else if self.auto_unlocked_by.as_deref() == Some(key_upper.as_str()) {
                self.auto_unlocked_by = None;
                out.extend(self.set_aim_mode(true, profile));
            }
        }

        // 2b. Auto-Sprint Toggle ('=')
        if down && key_upper == "EQUALS" {
            self.auto_sprint = !self.auto_sprint;
        }

        // 2c. Visible LootList takes priority over overlapping non-contextual keys (e.g. G = Grenade vs Loot row 2)
        if down {
            for w in &profile.mappings {
                if let MappingWidget::LootList {
                    id,
                    x,
                    y,
                    direction,
                    spacing,
                    keys,
                    contextual,
                    ..
                } = w
                {
                    if *contextual && !self.active_contextual.contains(id) {
                        continue;
                    }
                    if let Some(idx) = keys.iter().position(|k| k.eq_ignore_ascii_case(&key_upper)) {
                        let (tx, ty) = match direction {
                            LootDirection::Vertical => (*x, (*y + idx as f32 * *spacing).clamp(0.02, 0.98)),
                            LootDirection::Horizontal => ((*x + idx as f32 * *spacing).clamp(0.02, 0.98), *y),
                        };
                        if let Some((pid, down_pkt)) = self.pool.acquire(tx, ty) {
                            out.push(down_pkt);
                            if let Some(up_pkt) = self.pool.release(pid) {
                                out.push(up_pkt);
                            }
                        }
                        return out;
                    }
                }
            }
        }

        // 3. Process mapping widgets
        for w in &profile.mappings {
            match w {
                MappingWidget::Dpad {
                    x,
                    y,
                    radius,
                    up,
                    down: dn,
                    left,
                    right,
                    walk_modifier,
                    walk_radius_scale,
                    ..
                } => {
                    if down && (key_upper.eq_ignore_ascii_case(up) || key_upper.eq_ignore_ascii_case(dn)) {
                        self.auto_sprint = false;
                    }
                    let is_dpad_key = key_upper == "EQUALS"
                        || key_upper.eq_ignore_ascii_case(up)
                        || key_upper.eq_ignore_ascii_case(dn)
                        || key_upper.eq_ignore_ascii_case(left)
                        || key_upper.eq_ignore_ascii_case(right)
                        || walk_modifier
                            .as_ref()
                            .map(|m| key_upper.eq_ignore_ascii_case(m))
                            .unwrap_or(false);
                    if is_dpad_key {
                        out.extend(self.update_dpad(
                            *x,
                            *y,
                            *radius,
                            up,
                            dn,
                            left,
                            right,
                            walk_modifier.as_deref(),
                            *walk_radius_scale,
                        ));
                    }
                }
                MappingWidget::FreeLook { key: fl_key, x, y, .. } => {
                    if key_upper.eq_ignore_ascii_case(fl_key) {
                        if down {
                            if self.free_look_state.pointer_id.is_none() {
                                if let Some((pid, pkt)) = self.pool.acquire(*x, *y) {
                                    self.free_look_state = AimState {
                                        pointer_id: Some(pid),
                                        cur_x: *x,
                                        cur_y: *y,
                                    };
                                    out.push(pkt);
                                }
                            }
                        } else if let Some(pid) = self.free_look_state.pointer_id.take() {
                            if let Some(pkt) = self.pool.release(pid) {
                                out.push(pkt);
                            }
                        }
                    }
                }
                MappingWidget::Tap {
                    id,
                    key: tap_key,
                    x,
                    y,
                    mode,
                    require_aim_mode,
                    contextual: false,
                    ..
                } => {
                    if !key_upper.eq_ignore_ascii_case(tap_key) {
                        continue;
                    }
                    if *require_aim_mode && !self.aim_mode {
                        continue;
                    }
                    if key_upper == "MOUSE_RIGHT" {
                        match mode {
                            TapMode::Hold => self.ads_active = down,
                            TapMode::Tap | TapMode::Toggle if down => self.ads_active = !self.ads_active,
                            _ => {}
                        }
                    }
                    match mode {
                        TapMode::Hold => {
                            if down {
                                if !self.tap_pointers.contains_key(id) {
                                    if let Some((pid, pkt)) = self.pool.acquire(*x, *y) {
                                        self.tap_pointers.insert(id.clone(), pid);
                                        out.push(pkt);
                                    }
                                }
                            } else if let Some(pid) = self.tap_pointers.remove(id) {
                                if let Some(pkt) = self.pool.release(pid) {
                                    out.push(pkt);
                                }
                            }
                        }
                        TapMode::Tap => {
                            if down {
                                if let Some((pid, down_pkt)) = self.pool.acquire(*x, *y) {
                                    out.push(down_pkt);
                                    if let Some(up_pkt) = self.pool.release(pid) {
                                        out.push(up_pkt);
                                    }
                                }
                            }
                        }
                        TapMode::Toggle => {
                            if down {
                                if let Some(pid) = self.tap_pointers.remove(id) {
                                    if let Some(pkt) = self.pool.release(pid) {
                                        out.push(pkt);
                                    }
                                } else if let Some((pid, pkt)) = self.pool.acquire(*x, *y) {
                                    self.tap_pointers.insert(id.clone(), pid);
                                    out.push(pkt);
                                }
                            }
                        }
                    }
                }
                MappingWidget::Tap { contextual: true, .. }
                | MappingWidget::AimArea { .. }
                | MappingWidget::LootList { .. } => {}
            }
        }

        // 4. Contextual Smart Priority Routing (only highest-priority visible widget for key)
        if down {
            if let Some(MappingWidget::Tap { x, y, .. }) = profile
                .mappings
                .iter()
                .filter(|w| {
                    matches!(
                        w,
                        MappingWidget::Tap {
                            id,
                            key: tap_key,
                            contextual: true,
                            require_aim_mode,
                            ..
                        } if key_upper.eq_ignore_ascii_case(tap_key)
                            && (!*require_aim_mode || self.aim_mode)
                            && self.active_contextual.contains(id)
                    )
                })
                .max_by_key(|w| match w {
                    MappingWidget::Tap { priority, .. } => *priority,
                    _ => i32::MIN,
                })
            {
                if let Some((pid, down_pkt)) = self.pool.acquire(*x, *y) {
                    out.push(down_pkt);
                    if let Some(up_pkt) = self.pool.release(pid) {
                        out.push(up_pkt);
                    }
                }
            } else {
                // 5. LootList sequential slot tap (F, G, H, J, K, L)
                for w in &profile.mappings {
                    if let MappingWidget::LootList {
                        id,
                        x,
                        y,
                        direction,
                        spacing,
                        keys,
                        contextual,
                        ..
                    } = w
                    {
                        if *contextual && !self.active_contextual.contains(id) {
                            continue;
                        }
                        if let Some(idx) = keys.iter().position(|k| k.eq_ignore_ascii_case(&key_upper)) {
                            let (tx, ty) = match direction {
                                LootDirection::Vertical => (*x, (*y + idx as f32 * *spacing).clamp(0.02, 0.98)),
                                LootDirection::Horizontal => ((*x + idx as f32 * *spacing).clamp(0.02, 0.98), *y),
                            };
                            if let Some((pid, down_pkt)) = self.pool.acquire(tx, ty) {
                                out.push(down_pkt);
                                if let Some(up_pkt) = self.pool.release(pid) {
                                    out.push(up_pkt);
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }

        out
    }

    pub fn on_scroll(&mut self, delta: i16, profile: &KeymapProfile) -> Vec<TouchPacket> {
        let key = if delta > 0 { "SCROLL_UP" } else { "SCROLL_DOWN" };
        let mut out = self.on_key_event(key, true, profile);
        out.extend(self.on_key_event(key, false, profile));
        out
    }

    /// Simulates a vertical touch swipe at (nx, ny) when scrolling in Free Cursor Mode (looting).
    pub fn on_scroll_swipe(&mut self, delta: i16, nx: f32, ny: f32, profile: &KeymapProfile) -> Vec<TouchPacket> {
        if self.aim_mode || delta == 0 {
            return Vec::new();
        }
        self.build_vertical_swipe(delta, nx, ny, profile.settings.scroll_swipe_distance)
    }

    /// In Aim Mode:
    /// - When Scoping (MOUSE_RIGHT held or ctx_scope_adjust visible), scroll swipes the Scope Adjust slider.
    /// - Otherwise, scroll swipes the Nearby LootList so new items scroll into F/G/H slots.
    /// - Falls back to explicit SCROLL_UP / SCROLL_DOWN keybinds if configured.
    pub fn on_aim_scroll_loot(&mut self, delta: i16, profile: &KeymapProfile) -> Vec<TouchPacket> {
        if delta == 0 {
            return Vec::new();
        }
        let has_explicit_scroll = profile.mappings.iter().any(|w| {
            matches!(w, MappingWidget::Tap { key, .. } if key.eq_ignore_ascii_case("SCROLL_UP") || key.eq_ignore_ascii_case("SCROLL_DOWN"))
        });
        if has_explicit_scroll {
            return self.on_scroll(delta, profile);
        }

        // Priority 1: Scope Adjust (6x/8x) when ADS/Scope is active or adjust icon is detected
        if self.ads_active
            || self.pressed_keys.contains("MOUSE_RIGHT")
            || self.active_contextual.contains("ctx_scope_adjust")
        {
            let (sx, sy) = profile
                .mappings
                .iter()
                .find_map(|w| match w {
                    MappingWidget::Tap { id, x, y, .. } if id == "ctx_scope_adjust" => Some((*x, *y)),
                    _ => None,
                })
                .unwrap_or((0.875, 0.450));
            return self.build_vertical_swipe(delta, sx, sy, 0.08);
        }

        // Priority 2: Nearby LootList scroll
        if let Some(MappingWidget::LootList {
            x,
            y,
            spacing,
            ..
        }) = profile.mappings.iter().find(|w| {
            matches!(w, MappingWidget::LootList { id, contextual, .. } if !*contextual || self.active_contextual.contains(id))
        }) {
            let swipe_y = (*y + *spacing * 1.2).clamp(0.15, 0.85);
            return self.build_vertical_swipe(delta, *x, swipe_y, profile.settings.scroll_swipe_distance);
        }
        Vec::new()
    }

    fn build_vertical_swipe(&mut self, delta: i16, nx: f32, ny: f32, raw_dist: f32) -> Vec<TouchPacket> {
        let mut out = Vec::new();
        let dist = raw_dist.clamp(0.03, 0.25);
        // Scroll down (delta < 0) -> swipe UP on screen (decreasing y) to scroll list down
        let dir = if delta < 0 { -1.0 } else { 1.0 };
        let steps = 10;
        if let Some((pid, down_pkt)) = self.pool.acquire(nx, ny) {
            out.push(down_pkt);
            for s in 1..=steps {
                let t = s as f32 / steps as f32;
                let cy = (ny + dir * dist * t).clamp(0.02, 0.98);
                if let Some(mv) = self.pool.move_pointer(pid, nx, cy) {
                    out.push(mv);
                }
            }
            if let Some(up_pkt) = self.pool.release(pid) {
                out.push(up_pkt);
            }
        }
        out
    }

    pub fn on_mouse_move_raw(
        &mut self,
        dx: i32,
        dy: i32,
        viewport_w: f32,
        viewport_h: f32,
        profile: &KeymapProfile,
    ) -> Vec<TouchPacket> {
        let mut out = Vec::new();
        if !self.aim_mode || (dx == 0 && dy == 0) {
            return out;
        }

        let alpha = 1.0 - profile.settings.mouse_smoothing.clamp(0.0, 0.75);
        self.smooth_dx = self.smooth_dx * (1.0 - alpha) + (dx as f32) * alpha;
        self.smooth_dy = self.smooth_dy * (1.0 - alpha) + (dy as f32) * alpha;

        let ads_mult = if self.ads_active || self.pressed_keys.contains("MOUSE_RIGHT") {
            profile.settings.ads_sensitivity_scale
        } else {
            1.0
        };
        let norm_dx = (self.smooth_dx / viewport_w.max(1.0)) * profile.settings.aim_sensitivity_x * ads_mult;
        let norm_dy = (self.smooth_dy / viewport_h.max(1.0)) * profile.settings.aim_sensitivity_y * ads_mult;

        // If Free-Look (Alt) is held, route mouse movement to Free-Look pointer
        if let Some(pid) = self.free_look_state.pointer_id {
            self.free_look_state.cur_x = (self.free_look_state.cur_x + norm_dx).clamp(0.02, 0.98);
            self.free_look_state.cur_y = (self.free_look_state.cur_y + norm_dy).clamp(0.02, 0.98);
            if let Some(pkt) =
                self.pool
                    .move_pointer(pid, self.free_look_state.cur_x, self.free_look_state.cur_y)
            {
                out.push(pkt);
            }
            return out;
        }

        // Otherwise route to AimArea with Seamless Touch Recentering
        let Some(MappingWidget::AimArea {
            x,
            y,
            width,
            height,
            recenter_margin,
            ..
        }) = profile
            .mappings
            .iter()
            .find(|w| matches!(w, MappingWidget::AimArea { .. }))
        else {
            return out;
        };

        let min_x = (x - width * 0.5 + recenter_margin).max(0.02);
        let max_x = (x + width * 0.5 - recenter_margin).min(0.98);
        let min_y = (y - height * 0.5 + recenter_margin).max(0.02);
        let max_y = (y + height * 0.5 - recenter_margin).min(0.98);

        if self.aim_state.pointer_id.is_none() {
            if let Some((pid, pkt)) = self.pool.acquire(*x, *y) {
                self.aim_state = AimState {
                    pointer_id: Some(pid),
                    cur_x: *x,
                    cur_y: *y,
                };
                out.push(pkt);
            }
        }

        let Some(pid) = self.aim_state.pointer_id else {
            return out;
        };

        let next_x = self.aim_state.cur_x + norm_dx;
        let next_y = self.aim_state.cur_y + norm_dy;

        // Seamless Touch Recentering if virtual finger hits edge of aim box
        if next_x < min_x || next_x > max_x || next_y < min_y || next_y > max_y {
            if let Some(up_pkt) = self.pool.release(pid) {
                out.push(up_pkt);
            }
            if let Some((new_pid, down_pkt)) = self.pool.acquire(*x, *y) {
                self.aim_state.pointer_id = Some(new_pid);
                self.aim_state.cur_x = (*x + norm_dx).clamp(min_x, max_x);
                self.aim_state.cur_y = (*y + norm_dy).clamp(min_y, max_y);
                out.push(down_pkt);
                if let Some(mv_pkt) =
                    self.pool
                        .move_pointer(new_pid, self.aim_state.cur_x, self.aim_state.cur_y)
                {
                    out.push(mv_pkt);
                }
            }
        } else {
            self.aim_state.cur_x = next_x;
            self.aim_state.cur_y = next_y;
            if let Some(mv_pkt) = self.pool.move_pointer(pid, next_x, next_y) {
                out.push(mv_pkt);
            }
        }

        out
    }

    pub fn on_direct_touch(&mut self, action: DirectTouchAction, nx: f32, ny: f32) -> Vec<TouchPacket> {
        let mut out = Vec::new();
        if self.aim_mode {
            return out;
        }
        match action {
            DirectTouchAction::Down => {
                if self.direct_touch_pointer.is_none() {
                    if let Some((pid, pkt)) = self.pool.acquire(nx, ny) {
                        self.direct_touch_pointer = Some(pid);
                        out.push(pkt);
                    }
                }
            }
            DirectTouchAction::Move => {
                if let Some(pid) = self.direct_touch_pointer {
                    if let Some(pkt) = self.pool.move_pointer(pid, nx, ny) {
                        out.push(pkt);
                    }
                }
            }
            DirectTouchAction::Up => {
                if let Some(pid) = self.direct_touch_pointer.take() {
                    if let Some(pkt) = self.pool.release(pid) {
                        out.push(pkt);
                    }
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn update_dpad(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        up: &str,
        dn: &str,
        left: &str,
        right: &str,
        walk_mod: Option<&str>,
        walk_scale: f32,
    ) -> Vec<TouchPacket> {
        let mut out = Vec::new();
        let mut vx = 0.0f32;
        let mut vy = 0.0f32;

        if self.auto_sprint {
            vy -= 1.0;
        } else if self.pressed_keys.contains(&up.to_uppercase()) {
            vy -= 1.0;
        }
        if self.pressed_keys.contains(&dn.to_uppercase()) {
            vy += 1.0;
        }
        if self.pressed_keys.contains(&left.to_uppercase()) {
            vx -= 1.0;
        }
        if self.pressed_keys.contains(&right.to_uppercase()) {
            vx += 1.0;
        }

        let len = (vx * vx + vy * vy).sqrt();
        if len < 0.001 {
            if let Some(pid) = self.dpad_state.pointer_id.take() {
                if let Some(pkt) = self.pool.release(pid) {
                    out.push(pkt);
                }
            }
            return out;
        }

        let walking = walk_mod
            .map(|m| self.pressed_keys.contains(&m.to_uppercase()))
            .unwrap_or(false);
        let scale = if walking { walk_scale } else { 1.0 };
        let tx = cx + (vx / len) * radius * scale;
        let ty = cy + (vy / len) * radius * scale;

        if let Some(pid) = self.dpad_state.pointer_id {
            if let Some(pkt) = self.pool.move_pointer(pid, tx, ty) {
                out.push(pkt);
            }
        } else if let Some((pid, down_pkt)) = self.pool.acquire(cx, cy) {
            self.dpad_state.pointer_id = Some(pid);
            out.push(down_pkt);
            if let Some(mv_pkt) = self.pool.move_pointer(pid, tx, ty) {
                out.push(mv_pkt);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DirectTouchAction {
    Down,
    Move,
    Up,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::profile::{BadgeOffset, ProfileSettings};

    fn test_profile() -> KeymapProfile {
        KeymapProfile {
            profile_name: "Test".to_string(),
            package_hint: "com.tencent.ig".to_string(),
            version: 1,
            settings: ProfileSettings::default(),
            mappings: vec![
                MappingWidget::Dpad {
                    id: "dpad".to_string(),
                    label: "Move".to_string(),
                    x: 0.16,
                    y: 0.72,
                    radius: 0.10,
                    up: "W".to_string(),
                    down: "S".to_string(),
                    left: "A".to_string(),
                    right: "D".to_string(),
                    walk_modifier: Some("LSHIFT".to_string()),
                    walk_radius_scale: 0.45,
                },
                MappingWidget::AimArea {
                    id: "aim".to_string(),
                    label: "Aim".to_string(),
                    x: 0.68,
                    y: 0.45,
                    width: 0.30,
                    height: 0.40,
                    recenter_margin: 0.05,
                },
                MappingWidget::Tap {
                    id: "fire".to_string(),
                    label: "Fire".to_string(),
                    key: "MOUSE_LEFT".to_string(),
                    x: 0.86,
                    y: 0.73,
                    mode: TapMode::Hold,
                    require_aim_mode: true,
                    contextual: false,
                    priority: 0,
                    badge_offset: BadgeOffset::Center,
                    icon_template: None,
                },
            ],
        }
    }

    #[test]
    fn ctrl_toggles_mode_tembak_and_recenter_works() {
        let prof = test_profile();
        let mut engine = KeymapEngine::new();
        assert!(!engine.is_aim_mode());

        // Press LCTRL -> Mode Tembak ON
        engine.on_key_event("LCTRL", true, &prof);
        engine.on_key_event("LCTRL", false, &prof);
        assert!(engine.is_aim_mode());

        // Mouse move triggers DOWN + MOVE, then big move triggers UP -> DOWN -> MOVE (recenter)
        let pkts1 = engine.on_mouse_move_raw(10, 0, 1280.0, 720.0, &prof);
        assert!(pkts1.len() >= 2);
        let pkts2 = engine.on_mouse_move_raw(500, 0, 1280.0, 720.0, &prof);
        assert_eq!(pkts2.len(), 3); // UP, DOWN (center), MOVE

        // Press LCTRL again -> Mode Tembak OFF and releases aim pointer
        let rel = engine.on_key_event("LCTRL", true, &prof);
        assert!(!engine.is_aim_mode());
        assert!(!rel.is_empty());
    }

    #[test]
    fn dpad_and_fire_run_concurrently() {
        let prof = test_profile();
        let mut engine = KeymapEngine::new();
        engine.on_key_event("LCTRL", true, &prof);
        engine.on_key_event("LCTRL", false, &prof);

        let w_pkts = engine.on_key_event("W", true, &prof);
        assert_eq!(w_pkts.len(), 2); // DOWN at center + MOVE up
        let fire_pkts = engine.on_key_event("MOUSE_LEFT", true, &prof);
        assert_eq!(fire_pkts.len(), 1);
        assert_ne!(w_pkts[0].pointer_id, fire_pkts[0].pointer_id);

        let panic = engine.panic_release(&prof);
        assert_eq!(panic.len(), 2);
    }

    #[test]
    fn ads_scale_and_scroll_wheel_work() {
        let mut prof = test_profile();
        prof.settings.ads_sensitivity_scale = 0.5;
        prof.mappings.push(MappingWidget::Tap {
            id: "swap".to_string(),
            label: "Swap".to_string(),
            key: "SCROLL_UP".to_string(),
            x: 0.42,
            y: 0.88,
            mode: TapMode::Tap,
            require_aim_mode: false,
            contextual: false,
            priority: 0,
            badge_offset: BadgeOffset::Center,
            icon_template: None,
        });

        let mut engine = KeymapEngine::new();
        engine.on_key_event("LCTRL", true, &prof);
        engine.on_key_event("LCTRL", false, &prof);

        // Hip-fire move (within recenter margin)
        let hip = engine.on_mouse_move_raw(20, 0, 1000.0, 500.0, &prof);
        let hip_dx = hip.last().unwrap().x - 0.68;

        // Hold MOUSE_RIGHT (ADS)
        engine.on_key_event("MOUSE_RIGHT", true, &prof);
        let ads = engine.on_mouse_move_raw(20, 0, 1000.0, 500.0, &prof);
        let ads_dx = ads.last().unwrap().x - hip.last().unwrap().x;
        assert!((ads_dx - hip_dx * 0.5).abs() < 0.005);

        // Scroll wheel
        let scroll_pkts = engine.on_scroll(120, &prof);
        assert_eq!(scroll_pkts.len(), 2); // DOWN + UP
    }

    #[test]
    fn smart_priority_routing_picks_visible_highest_priority() {
        let mut prof = test_profile();
        prof.mappings.push(MappingWidget::Tap {
            id: "open_door".to_string(),
            label: "Open".to_string(),
            key: "F".to_string(),
            x: 0.71,
            y: 0.72,
            mode: TapMode::Tap,
            require_aim_mode: false,
            contextual: true,
            priority: 20,
            badge_offset: BadgeOffset::Left,
            icon_template: None,
        });
        prof.mappings.push(MappingWidget::Tap {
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
            icon_template: None,
        });

        let mut engine = KeymapEngine::new();
        // Nothing visible -> pressing F does nothing
        assert!(engine.on_key_event("F", true, &prof).is_empty());
        engine.on_key_event("F", false, &prof);

        // Both visible -> highest priority (drive at x=0.70, y=0.48) wins
        let mut vis = HashSet::new();
        vis.insert("open_door".to_string());
        vis.insert("drive".to_string());
        engine.set_active_contextual(vis);

        let pkts = engine.on_key_event("F", true, &prof);
        assert_eq!(pkts.len(), 2);
        assert!((pkts[0].x - 0.70).abs() < 0.001);
        assert!((pkts[0].y - 0.48).abs() < 0.001);
    }

    #[test]
    fn loot_list_and_scroll_swipe_work() {
        let mut prof = test_profile();
        prof.mappings.push(MappingWidget::LootList {
            id: "loot".to_string(),
            label: "Loot".to_string(),
            x: 0.65,
            y: 0.30,
            direction: LootDirection::Vertical,
            spacing: 0.07,
            keys: vec!["F".to_string(), "G".to_string(), "H".to_string()],
            contextual: false,
            badge_offset: BadgeOffset::Left,
            icon_template: None,
        });

        let mut engine = KeymapEngine::new();
        let g_pkts = engine.on_key_event("G", true, &prof);
        assert_eq!(g_pkts.len(), 2);
        assert!((g_pkts[0].x - 0.65).abs() < 0.001);
        assert!((g_pkts[0].y - 0.37).abs() < 0.001);

        let swipe = engine.on_scroll_swipe(-120, 0.65, 0.50, &prof);
        assert!(swipe.len() >= 7); // Down + 5 Move + Up
        assert!(swipe[swipe.len() - 1].y < 0.50);

        // Aim mode scroll swipes inside LootList area
        engine.on_key_event("LCTRL", true, &prof);
        engine.on_key_event("LCTRL", false, &prof);
        let aim_swipe = engine.on_aim_scroll_loot(-120, &prof);
        assert!(aim_swipe.len() >= 7);
        assert!((aim_swipe[0].x - 0.65).abs() < 0.001);

        // When MOUSE_RIGHT (Scope/ADS) is held, scroll swipes Scope Adjust instead
        engine.on_key_event("MOUSE_RIGHT", true, &prof);
        let scope_swipe = engine.on_aim_scroll_loot(120, &prof);
        assert!(scope_swipe.len() >= 7);
        assert!((scope_swipe[0].x - 0.875).abs() < 0.001);
    }

    #[test]
    fn loot_list_prioritized_over_non_contextual_grenade_g() {
        let mut prof = test_profile();
        prof.mappings.push(MappingWidget::Tap {
            id: "grenade".to_string(),
            label: "Grenade".to_string(),
            key: "G".to_string(),
            x: 0.66,
            y: 0.895,
            mode: TapMode::Tap,
            require_aim_mode: false,
            contextual: false,
            priority: 0,
            badge_offset: BadgeOffset::Center,
            icon_template: None,
        });
        prof.mappings.push(MappingWidget::LootList {
            id: "smart_loot".to_string(),
            label: "Loot".to_string(),
            x: 0.685,
            y: 0.365,
            direction: LootDirection::Vertical,
            spacing: 0.09,
            keys: vec!["F".into(), "G".into(), "H".into()],
            contextual: true,
            badge_offset: BadgeOffset::Left,
            icon_template: None,
        });

        let mut engine = KeymapEngine::new();
        // When loot is NOT visible, G taps grenade (y=0.895)
        let g_nade = engine.on_key_event("G", true, &prof);
        assert_eq!(g_nade.len(), 2);
        assert!((g_nade[0].y - 0.895).abs() < 0.001);
        engine.on_key_event("G", false, &prof);

        // When loot IS visible, G ONLY taps loot row 2 (y=0.455), not grenade!
        let mut vis = HashSet::new();
        vis.insert("smart_loot".to_string());
        engine.set_active_contextual(vis);
        let g_loot = engine.on_key_event("G", true, &prof);
        assert_eq!(g_loot.len(), 2);
        assert!((g_loot[0].y - 0.455).abs() < 0.001);

        // Panic release resets auto_sprint and ads_active
        engine.on_key_event("EQUALS", true, &prof);
        engine.panic_release(&prof);
        assert!(!engine.is_aim_mode());
    }
}
