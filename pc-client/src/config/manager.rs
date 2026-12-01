use crate::config::profile::{KeymapProfile, MappingWidget};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct KeyConflict {
    pub key: String,
    pub widget_ids: Vec<String>,
}

/// Manages keybind CRUD, conflict detection, undo/redo, and profile files.
pub struct ProfileManager {
    profiles_dir: PathBuf,
    active_file: PathBuf,
    pub active: KeymapProfile,
    undo_stack: Vec<KeymapProfile>,
    redo_stack: Vec<KeymapProfile>,
}

impl ProfileManager {
    pub fn new(profiles_dir: impl AsRef<Path>, default_file: impl AsRef<Path>) -> Result<Self, String> {
        let profiles_dir = profiles_dir.as_ref().to_path_buf();
        let active_file = default_file.as_ref().to_path_buf();
        let active = KeymapProfile::load_from_file(&active_file)?;
        Ok(Self {
            profiles_dir,
            active_file,
            active,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    fn snapshot_for_undo(&mut self) {
        self.undo_stack.push(self.active.clone());
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn add_widget(&mut self, widget: MappingWidget) {
        self.snapshot_for_undo();
        self.active.mappings.push(widget);
    }

    pub fn update_widget(&mut self, id: &str, updated: MappingWidget) -> bool {
        if let Some(pos) = self.active.mappings.iter().position(|w| w.id() == id) {
            self.snapshot_for_undo();
            self.active.mappings[pos] = updated;
            true
        } else {
            false
        }
    }

    pub fn remove_widget(&mut self, id: &str) -> bool {
        if let Some(pos) = self.active.mappings.iter().position(|w| w.id() == id) {
            self.snapshot_for_undo();
            self.active.mappings.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn duplicate_widget(&mut self, id: &str) -> Option<String> {
        let orig = self.active.mappings.iter().find(|w| w.id() == id)?.clone();
        self.snapshot_for_undo();
        let new_id = format!("{}_copy_{}", orig.id(), self.active.mappings.len() + 1);
        let (ox, oy) = orig.position();
        let mut cloned = orig;
        match &mut cloned {
            MappingWidget::Dpad { id, label, .. }
            | MappingWidget::AimArea { id, label, .. }
            | MappingWidget::Tap { id, label, .. }
            | MappingWidget::FreeLook { id, label, .. }
            | MappingWidget::LootList { id, label, .. } => {
                *id = new_id.clone();
                *label = format!("{label} (Copy)");
            }
        }
        cloned.set_position(ox + 0.03, oy + 0.03);
        self.active.mappings.push(cloned);
        Some(new_id)
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.active.clone());
            self.active = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.active.clone());
            self.active = next;
            true
        } else {
            false
        }
    }

    pub fn detect_conflicts(&self) -> Vec<KeyConflict> {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        map.entry(self.active.settings.aim_toggle_key.to_uppercase())
            .or_default()
            .push("__aim_toggle__".to_string());

        for w in &self.active.mappings {
            // Contextual smart widgets & LootList intentionally share keys (e.g. 'F'/'G') via priority routing
            if matches!(
                w,
                MappingWidget::Tap { contextual: true, .. } | MappingWidget::LootList { .. }
            ) {
                continue;
            }
            for k in w.bound_keys() {
                map.entry(k.to_uppercase())
                    .or_default()
                    .push(w.id().to_string());
            }
        }

        map.into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .map(|(key, widget_ids)| KeyConflict { key, widget_ids })
            .collect()
    }

    pub fn save_active(&self) -> Result<(), String> {
        self.active.save_to_file(&self.active_file)
    }

    pub fn list_profiles(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.profiles_dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect()
    }

    pub fn clone_profile(&mut self, new_name: &str, file_name: &str) -> Result<PathBuf, String> {
        if file_name.is_empty()
            || file_name.contains("..")
            || file_name.contains('/')
            || file_name.contains('\\')
            || file_name.starts_with('.')
            || !file_name.ends_with(".json")
        {
            return Err("Invalid profile filename".to_string());
        }
        let mut cloned = self.active.clone();
        cloned.profile_name = new_name.to_string();
        let target = self.profiles_dir.join(file_name);
        cloned.save_to_file(&target)?;
        self.active_file = target.clone();
        self.active = cloned;
        self.undo_stack.clear();
        self.redo_stack.clear();
        Ok(target)
    }

    pub fn switch_profile(&mut self, path: &Path) -> Result<(), String> {
        let loaded = KeymapProfile::load_from_file(path)?;
        self.active_file = path.to_path_buf();
        self.active = loaded;
        self.undo_stack.clear();
        self.redo_stack.clear();
        Ok(())
    }

    pub fn reload_active(&mut self) -> Result<(), String> {
        self.active = KeymapProfile::load_from_file(&self.active_file)?;
        self.undo_stack.clear();
        self.redo_stack.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::profile::{BadgeOffset, ProfileSettings, TapMode};

    fn sample_profile() -> KeymapProfile {
        KeymapProfile {
            profile_name: "Test".to_string(),
            package_hint: "com.tencent.ig".to_string(),
            version: 1,
            settings: ProfileSettings::default(),
            mappings: vec![MappingWidget::Tap {
                id: "jump".to_string(),
                label: "Jump".to_string(),
                key: "SPACE".to_string(),
                x: 0.9,
                y: 0.7,
                mode: TapMode::Hold,
                require_aim_mode: false,
                contextual: false,
                priority: 0,
                badge_offset: BadgeOffset::Center,
                icon_template: None,
            }],
        }
    }

    #[test]
    fn crud_and_undo_redo_work() {
        let tmp = std::env::temp_dir().join("pcremoteandro_test_profile.json");
        let prof = sample_profile();
        prof.save_to_file(&tmp).unwrap();

        let mut mgr = ProfileManager::new(std::env::temp_dir(), &tmp).unwrap();
        assert_eq!(mgr.active.mappings.len(), 1);

        mgr.add_widget(MappingWidget::Tap {
            id: "crouch".to_string(),
            label: "Crouch".to_string(),
            key: "C".to_string(),
            x: 0.85,
            y: 0.85,
            mode: TapMode::Tap,
            require_aim_mode: false,
            contextual: false,
            priority: 0,
            badge_offset: BadgeOffset::Center,
            icon_template: None,
        });
        assert_eq!(mgr.active.mappings.len(), 2);

        assert!(mgr.undo());
        assert_eq!(mgr.active.mappings.len(), 1);
        assert!(mgr.redo());
        assert_eq!(mgr.active.mappings.len(), 2);

        let dup_id = mgr.duplicate_widget("crouch").unwrap();
        assert_eq!(mgr.active.mappings.len(), 3);
        let conflicts = mgr.detect_conflicts();
        assert!(conflicts.iter().any(|c| c.key == "C"));

        assert!(mgr.remove_widget(&dup_id));
        assert!(mgr.detect_conflicts().is_empty());

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn default_pubg_profile_is_valid_and_conflict_free() {
        let path = PathBuf::from("../profiles/pubg_mobile_default.json");
        let prof = KeymapProfile::load_from_file(&path).expect("Load pubg_mobile_default.json");
        assert_eq!(prof.settings.aim_toggle_key, "LCTRL");
        let mgr = ProfileManager::new("../profiles", &path).unwrap();
        assert!(mgr.detect_conflicts().is_empty());
    }

    #[test]
    fn clone_profile_rejects_path_traversal() {
        let path = PathBuf::from("../profiles/pubg_mobile_default.json");
        let mut mgr = ProfileManager::new("../profiles", &path).unwrap();
        assert!(mgr.clone_profile("Evil", "../evil.json").is_err());
        assert!(mgr.clone_profile("Evil", "sub/evil.json").is_err());
        assert!(mgr.clone_profile("Evil", "evil.exe").is_err());
    }
}
