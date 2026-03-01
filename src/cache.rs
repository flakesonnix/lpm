use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CacheEntry {
    pub url: String,
    pub content: String,
    pub timestamp: u64,
    pub hash: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[allow(dead_code)]
pub struct SourceCache {
    pub url: String,
    pub filename: String,
    pub size: u64,
    pub hash: String,
    pub timestamp: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[allow(dead_code)]
pub struct BuildCache {
    pub package: String,
    pub version: String,
    pub built_at: u64,
    pub duration_secs: u64,
    pub hash: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[allow(dead_code)]
pub struct DependencyCache {
    pub package: String,
    pub dependencies: Vec<String>,
    pub timestamp: u64,
    pub blfs_version: String,
}

pub struct Cache {
    cache_dir: PathBuf,
    sources_dir: PathBuf,
    builds_dir: PathBuf,
    deps_dir: PathBuf,
    http_dir: PathBuf,
    max_age_secs: Option<u64>,
}

#[allow(dead_code)]
impl Cache {
    pub fn new() -> Self {
        let base_dir = Self::cache_base_dir();
        Self {
            sources_dir: base_dir.join("sources"),
            builds_dir: base_dir.join("builds"),
            deps_dir: base_dir.join("dependencies"),
            http_dir: base_dir.join("http"),
            cache_dir: base_dir,
            max_age_secs: Some(86400 * 7),
        }
    }

    fn cache_base_dir() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        PathBuf::from(format!("{}/.cache/lpm", home))
    }

    pub fn init(&self) -> Result<(), std::io::Error> {
        fs::create_dir_all(&self.cache_dir)?;
        fs::create_dir_all(&self.sources_dir)?;
        fs::create_dir_all(&self.builds_dir)?;
        fs::create_dir_all(&self.deps_dir)?;
        fs::create_dir_all(&self.http_dir)?;
        Ok(())
    }

    // ===== HTTP Cache =====

    fn url_to_hash(url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        let hash = hasher.finalize();
        hex::encode(hash)
    }

    pub fn get_http(&self, url: &str) -> Option<String> {
        let path = self.http_dir.join(Self::url_to_hash(url));
        if !path.exists() {
            return None;
        }

        let content = fs::read_to_string(&path).ok()?;
        let entry: CacheEntry = serde_json::from_str(&content).ok()?;

        if let Some(max_age) = self.max_age_secs {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            if now - entry.timestamp > max_age {
                let _ = fs::remove_file(&path);
                return None;
            }
        }

        Some(entry.content)
    }

    pub fn set_http(&self, url: &str, content: &str) {
        let _ = self.init();
        let path = self.http_dir.join(Self::url_to_hash(url));

        let entry = CacheEntry {
            url: url.to_string(),
            content: content.to_string(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            hash: Self::url_to_hash(url),
        };

        if let Ok(json) = serde_json::to_string(&entry) {
            let _ = fs::write(&path, json);
        }
    }

    // ===== Source Cache =====

    pub fn has_source(&self, filename: &str) -> bool {
        let path = self.sources_dir.join(filename);
        path.exists()
    }

    pub fn get_source_path(&self, filename: &str) -> PathBuf {
        self.sources_dir.join(filename)
    }

    pub fn cache_source(&self, source_path: &Path, filename: &str) -> Result<(), std::io::Error> {
        let _ = self.init();
        let dest = self.sources_dir.join(filename);

        if !dest.exists() {
            fs::copy(source_path, &dest)?;

            // Save metadata
            let meta = fs::metadata(&dest)?;
            let cache_entry = SourceCache {
                url: String::new(),
                filename: filename.to_string(),
                size: meta.len(),
                hash: Self::hash_file(&dest)?,
                timestamp: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
            };

            let meta_path = dest.with_extension("meta");
            if let Ok(json) = serde_json::to_string(&cache_entry) {
                let _ = fs::write(&meta_path, json);
            }
        }

        Ok(())
    }

    fn hash_file(path: &Path) -> Result<String, std::io::Error> {
        let mut hasher = Sha256::new();
        let content = fs::read(path)?;
        hasher.update(&content);
        Ok(hex::encode(hasher.finalize()))
    }

    // ===== Build Cache =====

    pub fn has_build(&self, package: &str, version: &str) -> bool {
        let path = self
            .builds_dir
            .join(format!("{}-{}.tar.zst", package, version));
        path.exists()
    }

    pub fn cache_build(
        &self,
        package: &str,
        version: &str,
        pkg_dir: &Path,
    ) -> Result<PathBuf, std::io::Error> {
        let _ = self.init();
        let tarball = self
            .builds_dir
            .join(format!("{}-{}.tar.zst", package, version));

        let start = SystemTime::now();

        // Create tarball
        let status = std::process::Command::new("tar")
            .args(["-I", "zstd", "-cf", tarball.to_str().unwrap(), "."])
            .current_dir(pkg_dir)
            .status()?;

        if !status.success() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Failed to create tarball",
            ));
        }

        let duration = start
            .duration_since(SystemTime::now())
            .unwrap_or_default()
            .as_secs();

        // Save metadata
        let cache_entry = BuildCache {
            package: package.to_string(),
            version: version.to_string(),
            built_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            duration_secs: duration,
            hash: Self::hash_file(&tarball)?,
        };

        let meta_path = tarball.with_extension("meta");
        if let Ok(json) = serde_json::to_string(&cache_entry) {
            let _ = fs::write(&meta_path, json);
        }

        Ok(tarball)
    }

    pub fn get_build_path(&self, package: &str, version: &str) -> PathBuf {
        self.builds_dir
            .join(format!("{}-{}.tar.zst", package, version))
    }

    // ===== Dependency Cache =====

    pub fn get_dependencies(&self, package: &str) -> Option<Vec<String>> {
        let path = self.deps_dir.join(format!("{}.json", package));
        if !path.exists() {
            return None;
        }

        let content = fs::read_to_string(&path).ok()?;
        let entry: DependencyCache = serde_json::from_str(&content).ok()?;

        // Cache valid for 24 hours
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        if now - entry.timestamp > 86400 {
            let _ = fs::remove_file(&path);
            return None;
        }

        Some(entry.dependencies)
    }

    pub fn cache_dependencies(&self, package: &str, dependencies: Vec<String>, blfs_version: &str) {
        let _ = self.init();
        let path = self.deps_dir.join(format!("{}.json", package));

        let entry = DependencyCache {
            package: package.to_string(),
            dependencies,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            blfs_version: blfs_version.to_string(),
        };

        if let Ok(json) = serde_json::to_string(&entry) {
            let _ = fs::write(&path, json);
        }
    }

    // ===== Cache Management =====

    pub fn clear(&self) -> Result<CacheStats, std::io::Error> {
        let stats = self.stats()?;

        if self.cache_dir.exists() {
            fs::remove_dir_all(&self.cache_dir)?;
        }

        Ok(stats)
    }

    pub fn clear_http(&self) -> Result<u64, std::io::Error> {
        let mut count = 0;
        if self.http_dir.exists() {
            for entry in fs::read_dir(&self.http_dir)? {
                let entry = entry?;
                fs::remove_file(entry.path())?;
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn clear_sources(&self) -> Result<u64, std::io::Error> {
        let mut count = 0;
        if self.sources_dir.exists() {
            for entry in fs::read_dir(&self.sources_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map_or(true, |e| e != "meta") {
                    fs::remove_file(&path)?;
                    count += 1;
                }
            }
        }
        Ok(count)
    }

    pub fn clear_builds(&self) -> Result<u64, std::io::Error> {
        let mut count = 0;
        if self.builds_dir.exists() {
            for entry in fs::read_dir(&self.builds_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map_or(true, |e| e != "meta") {
                    fs::remove_file(&path)?;
                    count += 1;
                }
            }
        }
        Ok(count)
    }

    pub fn stats(&self) -> Result<CacheStats, std::io::Error> {
        let mut stats = CacheStats::default();

        // HTTP cache
        if self.http_dir.exists() {
            for entry in fs::read_dir(&self.http_dir)? {
                let entry = entry?;
                stats.http_count += 1;
                stats.http_size += entry.metadata()?.len();
            }
        }

        // Sources cache
        if self.sources_dir.exists() {
            for entry in fs::read_dir(&self.sources_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map_or(true, |e| e != "meta") {
                    stats.sources_count += 1;
                    stats.sources_size += entry.metadata()?.len();
                }
            }
        }

        // Builds cache
        if self.builds_dir.exists() {
            for entry in fs::read_dir(&self.builds_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map_or(true, |e| e != "meta") {
                    stats.builds_count += 1;
                    stats.builds_size += entry.metadata()?.len();
                }
            }
        }

        // Dependencies cache
        if self.deps_dir.exists() {
            for entry in fs::read_dir(&self.deps_dir)? {
                let _ = entry?;
                stats.deps_count += 1;
            }
        }

        stats.total_size = stats.http_size + stats.sources_size + stats.builds_size;

        Ok(stats)
    }

    pub fn get_cache_dir(&self) -> &Path {
        &self.cache_dir
    }
}

#[derive(Default, Debug)]
pub struct CacheStats {
    pub http_count: u64,
    pub http_size: u64,
    pub sources_count: u64,
    pub sources_size: u64,
    pub builds_count: u64,
    pub builds_size: u64,
    pub deps_count: u64,
    pub total_size: u64,
}

impl CacheStats {
    pub fn format_size(bytes: u64) -> String {
        const KB: u64 = 1024;
        const MB: u64 = KB * 1024;
        const GB: u64 = MB * 1024;

        if bytes >= GB {
            format!("{:.2} GB", bytes as f64 / GB as f64)
        } else if bytes >= MB {
            format!("{:.2} MB", bytes as f64 / MB as f64)
        } else if bytes >= KB {
            format!("{:.2} KB", bytes as f64 / KB as f64)
        } else {
            format!("{} B", bytes)
        }
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_new() {
        let cache = Cache::new();
        assert!(cache.cache_dir.to_str().unwrap().contains(".cache/lpm"));
    }

    #[test]
    fn test_cache_default() {
        let cache = Cache::default();
        assert!(cache.cache_dir.to_str().unwrap().contains(".cache/lpm"));
    }

    #[test]
    fn test_cache_stats_default() {
        let stats = CacheStats::default();
        assert_eq!(stats.http_count, 0);
        assert_eq!(stats.http_size, 0);
        assert_eq!(stats.sources_count, 0);
        assert_eq!(stats.sources_size, 0);
        assert_eq!(stats.builds_count, 0);
        assert_eq!(stats.builds_size, 0);
        assert_eq!(stats.deps_count, 0);
        assert_eq!(stats.total_size, 0);
    }

    #[test]
    fn test_cache_stats_format_size_bytes() {
        assert_eq!(CacheStats::format_size(500), "500 B");
    }

    #[test]
    fn test_cache_stats_format_size_kb() {
        assert_eq!(CacheStats::format_size(2048), "2.00 KB");
    }

    #[test]
    fn test_cache_stats_format_size_mb() {
        assert_eq!(CacheStats::format_size(2 * 1024 * 1024), "2.00 MB");
    }

    #[test]
    fn test_cache_stats_format_size_gb() {
        assert_eq!(CacheStats::format_size(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn test_url_to_hash() {
        let hash1 = Cache::url_to_hash("https://example.com/page1");
        let hash2 = Cache::url_to_hash("https://example.com/page2");

        assert_ne!(hash1, hash2);
        assert_eq!(hash1.len(), 64); // SHA-256 produces 64 hex chars
    }

    #[test]
    fn test_cache_http_set_and_get() {
        let cache = Cache::new();
        let url = "https://test.example.com/test";
        let content = "test content";

        cache.set_http(url, content);
        let result = cache.get_http(url);

        assert_eq!(result, Some(content.to_string()));
    }

    #[test]
    fn test_cache_http_not_found() {
        let cache = Cache::new();
        let result = cache.get_http("https://nonexistent.example.com/test");
        assert!(result.is_none());
    }

    #[test]
    fn test_cache_init() {
        let cache = Cache::new();
        assert!(cache.init().is_ok());
    }

    #[test]
    fn test_cache_has_source_false() {
        let cache = Cache::new();
        assert!(!cache.has_source("nonexistent.tar.gz"));
    }

    #[test]
    fn test_cache_has_build_false() {
        let cache = Cache::new();
        assert!(!cache.has_build("nonexistent", "1.0.0"));
    }

    #[test]
    fn test_cache_entry_serialization() {
        let entry = CacheEntry {
            url: "https://example.com".to_string(),
            content: "content".to_string(),
            timestamp: 1234567890,
            hash: "abc123".to_string(),
        };

        let json = serde_json::to_string(&entry).unwrap();
        let parsed: CacheEntry = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.url, entry.url);
        assert_eq!(parsed.content, entry.content);
        assert_eq!(parsed.timestamp, entry.timestamp);
        assert_eq!(parsed.hash, entry.hash);
    }

    #[test]
    fn test_source_cache_serialization() {
        let entry = SourceCache {
            url: "https://example.com/source.tar.gz".to_string(),
            filename: "source.tar.gz".to_string(),
            size: 1024,
            hash: "def456".to_string(),
            timestamp: 1234567890,
        };

        let json = serde_json::to_string(&entry).unwrap();
        let parsed: SourceCache = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.filename, entry.filename);
        assert_eq!(parsed.size, entry.size);
    }

    #[test]
    fn test_build_cache_serialization() {
        let entry = BuildCache {
            package: "testpkg".to_string(),
            version: "1.0.0".to_string(),
            built_at: 1234567890,
            duration_secs: 60,
            hash: "ghi789".to_string(),
        };

        let json = serde_json::to_string(&entry).unwrap();
        let parsed: BuildCache = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.package, entry.package);
        assert_eq!(parsed.duration_secs, 60);
    }

    #[test]
    fn test_dependency_cache_serialization() {
        let entry = DependencyCache {
            package: "testpkg".to_string(),
            dependencies: vec!["dep1".to_string(), "dep2".to_string()],
            timestamp: 1234567890,
            blfs_version: "svn".to_string(),
        };

        let json = serde_json::to_string(&entry).unwrap();
        let parsed: DependencyCache = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.dependencies.len(), 2);
        assert_eq!(parsed.blfs_version, "svn");
    }
}
