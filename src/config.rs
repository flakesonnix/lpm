use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct LucyosConfig {
    pub output_dir: String,
    pub pkgbuild_template: String,
    pub lfs_index_url: String,
    pub arch: String,
    pub source_dir: Option<String>,
    pub log_dir: Option<String>,
    pub jobs: Option<u32>,
    pub parallel_build: Option<bool>,
    pub cache_enabled: Option<bool>,
    pub cache_max_age_secs: Option<u64>,
}

impl Default for LucyosConfig {
    fn default() -> Self {
        Self {
            output_dir: "output".to_string(),
            pkgbuild_template: "default".to_string(),
            lfs_index_url: "https://linuxfromscratch.org/~thomas/multilib-m32/index.html"
                .to_string(),
            arch: "x86_64".to_string(),
            source_dir: Some("sources".to_string()),
            log_dir: Some("logs".to_string()),
            jobs: Some(4),
            parallel_build: Some(true),
            cache_enabled: Some(true),
            cache_max_age_secs: Some(86400),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = LucyosConfig::default();
        assert_eq!(config.output_dir, "output");
        assert_eq!(config.arch, "x86_64");
        assert_eq!(config.jobs, Some(4));
        assert_eq!(config.parallel_build, Some(true));
    }

    #[test]
    fn test_config_serialization() {
        let config = LucyosConfig::default();
        let toml_str = toml::to_string_pretty(&config).unwrap();
        assert!(toml_str.contains("output_dir"));
        assert!(toml_str.contains("output"));
    }

    #[test]
    fn test_config_deserialization() {
        let toml_str = r#"
output_dir = "custom_output"
pkgbuild_template = "custom"
lfs_index_url = "https://example.com"
arch = "i686"
source_dir = "my_sources"
log_dir = "my_logs"
jobs = 8
parallel_build = false
"#;
        let config: LucyosConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.output_dir, "custom_output");
        assert_eq!(config.arch, "i686");
        assert_eq!(config.jobs, Some(8));
        assert_eq!(config.parallel_build, Some(false));
    }

    #[test]
    fn test_config_optional_fields() {
        let toml_str = r#"
output_dir = "output"
pkgbuild_template = "default"
lfs_index_url = "https://linuxfromscratch.org"
arch = "x86_64"
"#;
        let config: LucyosConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.source_dir, None);
        assert_eq!(config.log_dir, None);
    }
}
