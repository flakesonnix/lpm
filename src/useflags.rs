use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum UseFlagState {
    On,
    Off,
}

impl UseFlagState {
    pub fn is_enabled(&self) -> bool {
        matches!(self, UseFlagState::On)
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct UseFlag {
    pub name: String,
    pub state: UseFlagState,
    pub description: Option<String>,
}

#[allow(dead_code)]
impl UseFlag {
    pub fn new(name: String, state: UseFlagState) -> Self {
        Self {
            name,
            state,
            description: None,
        }
    }

    pub fn on(name: &str) -> Self {
        Self::new(name.to_string(), UseFlagState::On)
    }

    pub fn off(name: &str) -> Self {
        Self::new(name.to_string(), UseFlagState::Off)
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct UseConfig {
    global_flags: HashMap<String, UseFlagState>,
    package_flags: HashMap<String, Vec<String>>,
    profiles: HashMap<String, Vec<String>>,
    active_profile: Option<String>,
}

impl UseConfig {
    pub fn new() -> Self {
        Self {
            global_flags: HashMap::new(),
            package_flags: HashMap::new(),
            profiles: HashMap::new(),
            active_profile: None,
        }
    }

    pub fn from_file(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let mut config = Self::new();

        if !path.exists() {
            // Create default config
            config.set_default_flags();
            config.save_to_file(path)?;
            return Ok(config);
        }

        let content = std::fs::read_to_string(path)?;
        config.parse_config(&content)?;

        Ok(config)
    }

    fn set_default_flags(&mut self) {
        // Enable common flags by default
        let default_on = vec![
            "gtk",
            "gtk3",
            "pulseaudio",
            "alsa",
            "curl",
            "openssl",
            "doc",
            "man",
            "python",
            "perl",
            "rust",
        ];

        for flag in default_on {
            self.global_flags.insert(flag.to_string(), UseFlagState::On);
        }

        // Disable less common flags
        let default_off = vec!["gtk4", "qt", "qt5", "qt6", "gstreamer", "optional", "test"];

        for flag in default_off {
            self.global_flags
                .insert(flag.to_string(), UseFlagState::Off);
        }
    }

    fn parse_config(&mut self, content: &str) -> Result<(), Box<dyn std::error::Error>> {
        let mut current_section = String::new();

        for line in content.lines() {
            let line = line.trim();

            // Skip comments and empty lines
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Section headers
            if line.starts_with('[') && line.ends_with(']') {
                current_section = line[1..line.len() - 1].to_string();
                continue;
            }

            // Parse key-value pairs
            if let Some(pos) = line.find('=') {
                let key = line[..pos].trim();
                let value = line[pos + 1..].trim();

                match current_section.as_str() {
                    "use" => {
                        let state = match value {
                            "on" | "yes" | "true" | "1" => UseFlagState::On,
                            _ => UseFlagState::Off,
                        };
                        self.global_flags.insert(key.to_string(), state);
                    }
                    "packages" => {
                        if key.ends_with(".use_flags") {
                            let pkg = key.trim_end_matches(".use_flags");
                            let flags: Vec<String> =
                                value.split_whitespace().map(|s| s.to_string()).collect();
                            self.package_flags.insert(pkg.to_string(), flags);
                        }
                    }
                    "profiles" => {
                        if key.starts_with('[') && key.ends_with(']') {
                            // Profile definition
                            let profile_name = &key[1..key.len() - 1];
                            let flags: Vec<String> =
                                value.split_whitespace().map(|s| s.to_string()).collect();
                            self.profiles.insert(profile_name.to_string(), flags);
                        } else {
                            // Profile flags
                            let flags: Vec<String> =
                                value.split_whitespace().map(|s| s.to_string()).collect();
                            self.profiles.insert(key.to_string(), flags);
                        }
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let mut content = String::new();

        content.push_str("[use]\n");
        content.push_str("# Global USE flags\n");

        let mut flags: Vec<_> = self.global_flags.iter().collect();
        flags.sort_by_key(|(k, _)| *k);

        for (flag, state) in flags {
            let state_str = match state {
                UseFlagState::On => "on",
                UseFlagState::Off => "off",
            };
            content.push_str(&format!("{} = {}\n", flag, state_str));
        }

        content.push_str("\n[packages]\n");
        content.push_str("# Package-specific USE flags\n");

        let mut pkgs: Vec<_> = self.package_flags.iter().collect();
        pkgs.sort_by_key(|(k, _)| *k);

        for (pkg, flags) in pkgs {
            content.push_str(&format!("{}.use_flags = {}\n", pkg, flags.join(" ")));
        }

        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn is_enabled(&self, flag: &str) -> bool {
        self.global_flags
            .get(flag)
            .map(|s| s.is_enabled())
            .unwrap_or(false)
    }

    pub fn get_package_flags(&self, package: &str) -> Vec<String> {
        let mut flags = Vec::new();

        // Start with global flags
        for (flag, state) in &self.global_flags {
            if state.is_enabled() {
                flags.push(flag.clone());
            }
        }

        // Apply package-specific overrides
        if let Some(pkg_flags) = self.package_flags.get(package) {
            for flag in pkg_flags {
                if flag.starts_with('-') {
                    // Remove flag
                    let flag_name = &flag[1..];
                    flags.retain(|f| f != flag_name);
                } else {
                    // Add flag
                    if !flags.contains(flag) {
                        flags.push(flag.clone());
                    }
                }
            }
        }

        flags
    }

    pub fn set_flag(&mut self, flag: &str, state: UseFlagState) {
        self.global_flags.insert(flag.to_string(), state);
    }

    pub fn set_package_flag(&mut self, package: &str, flags: Vec<String>) {
        self.package_flags.insert(package.to_string(), flags);
    }

    #[allow(dead_code)]
    pub fn should_include_dependency(
        &self,
        dep_name: &str,
        dep_type: &crate::dependency_resolver::DependencyType,
    ) -> bool {
        // Always include required dependencies
        if *dep_type == crate::dependency_resolver::DependencyType::Required {
            return true;
        }

        // Check if the dependency is related to any USE flag
        let flag_mappings = vec![
            ("pulseaudio", "pulseaudio"),
            ("gtk3", "gtk"),
            ("gtk4", "gtk"),
            ("qt5", "qt"),
            ("qt6", "qt"),
            ("ffmpeg", "ffmpeg"),
            ("gstreamer10", "gstreamer"),
            ("doc", "doc"),
            ("optional", "optional"),
        ];

        for (dep_part, flag_name) in flag_mappings {
            if dep_name.to_lowercase().contains(dep_part) {
                return self.is_enabled(flag_name);
            }
        }

        // For recommended dependencies, include by default
        if *dep_type == crate::dependency_resolver::DependencyType::Recommended {
            return true;
        }

        // For optional dependencies, only if optional flag is on
        if *dep_type == crate::dependency_resolver::DependencyType::Optional {
            return self.is_enabled("optional");
        }

        true
    }

    pub fn list_flags(&self) -> Vec<(String, UseFlagState)> {
        let mut flags: Vec<_> = self
            .global_flags
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        flags.sort_by(|a, b| a.0.cmp(&b.0));
        flags
    }
}

impl Default for UseConfig {
    fn default() -> Self {
        let mut config = Self::new();
        config.set_default_flags();
        config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_use_flag_state_is_enabled() {
        assert!(UseFlagState::On.is_enabled());
        assert!(!UseFlagState::Off.is_enabled());
    }

    #[test]
    fn test_use_flag_new() {
        let flag = UseFlag::new("test".to_string(), UseFlagState::On);
        assert_eq!(flag.name, "test");
        assert_eq!(flag.state, UseFlagState::On);
        assert!(flag.description.is_none());
    }

    #[test]
    fn test_use_flag_on() {
        let flag = UseFlag::on("gtk");
        assert_eq!(flag.name, "gtk");
        assert!(flag.state.is_enabled());
    }

    #[test]
    fn test_use_flag_off() {
        let flag = UseFlag::off("qt");
        assert_eq!(flag.name, "qt");
        assert!(!flag.state.is_enabled());
    }

    #[test]
    fn test_use_config_new() {
        let config = UseConfig::new();
        assert!(config.global_flags.is_empty());
        assert!(config.package_flags.is_empty());
    }

    #[test]
    fn test_use_config_default() {
        let config = UseConfig::default();
        assert!(config.is_enabled("gtk"));
        assert!(config.is_enabled("pulseaudio"));
        assert!(!config.is_enabled("qt"));
    }

    #[test]
    fn test_use_config_set_flag() {
        let mut config = UseConfig::new();
        config.set_flag("test", UseFlagState::On);

        assert!(config.is_enabled("test"));

        config.set_flag("test", UseFlagState::Off);
        assert!(!config.is_enabled("test"));
    }

    #[test]
    fn test_use_config_is_enabled_missing() {
        let config = UseConfig::new();
        assert!(!config.is_enabled("nonexistent"));
    }

    #[test]
    fn test_use_config_set_package_flag() {
        let mut config = UseConfig::new();
        config.set_package_flag("firefox", vec!["gtk".to_string(), "-qt".to_string()]);

        let flags = config.get_package_flags("firefox");
        assert!(flags.contains(&"gtk".to_string()));
        assert!(!flags.contains(&"qt".to_string()));
    }

    #[test]
    fn test_use_config_get_package_flags_global() {
        let mut config = UseConfig::new();
        config.set_flag("pulseaudio", UseFlagState::On);

        let flags = config.get_package_flags("somepackage");
        assert!(flags.contains(&"pulseaudio".to_string()));
    }

    #[test]
    fn test_use_config_list_flags() {
        let mut config = UseConfig::new();
        config.set_flag("alpha", UseFlagState::On);
        config.set_flag("beta", UseFlagState::Off);

        let flags = config.list_flags();
        assert_eq!(flags.len(), 2);
        assert_eq!(flags[0].0, "alpha");
        assert_eq!(flags[1].0, "beta");
    }

    #[test]
    fn test_use_config_list_flags_sorted() {
        let mut config = UseConfig::new();
        config.set_flag("zeta", UseFlagState::On);
        config.set_flag("alpha", UseFlagState::On);

        let flags = config.list_flags();
        assert_eq!(flags[0].0, "alpha");
        assert_eq!(flags[1].0, "zeta");
    }

    #[test]
    fn test_use_config_save_and_load() {
        let mut config = UseConfig::new();
        config.set_flag("test", UseFlagState::On);
        config.set_flag("disabled", UseFlagState::Off);

        let temp_dir = std::env::temp_dir();
        let config_path = temp_dir.join("lpm_test_useflags.conf");

        config.save_to_file(&config_path).unwrap();
        let loaded = UseConfig::from_file(&config_path).unwrap();

        assert!(loaded.is_enabled("test"));
        assert!(!loaded.is_enabled("disabled"));

        let _ = std::fs::remove_file(&config_path);
    }

    #[test]
    fn test_use_flag_state_serialization() {
        let on_state = UseFlagState::On;
        let off_state = UseFlagState::Off;

        let on_json = serde_json::to_string(&on_state).unwrap();
        let off_json = serde_json::to_string(&off_state).unwrap();

        assert_eq!(on_json, r#""On""#);
        assert_eq!(off_json, r#""Off""#);
    }

    #[test]
    fn test_use_flag_state_deserialization() {
        let on_state: UseFlagState = serde_json::from_str(r#""On""#).unwrap();
        let off_state: UseFlagState = serde_json::from_str(r#""Off""#).unwrap();

        assert!(on_state.is_enabled());
        assert!(!off_state.is_enabled());
    }
}
