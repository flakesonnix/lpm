use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone)]
pub struct CacheEntry {
    pub url: String,
    pub content: String,
    pub timestamp: u64,
}

pub struct Cache {
    cache_dir: PathBuf,
    max_age_secs: Option<u64>,
}

impl Cache {
    pub fn new() -> Self {
        let cache_dir = Self::get_cache_dir();
        fs::create_dir_all(&cache_dir).ok();
        Self {
            cache_dir,
            max_age_secs: Some(86400),
        }
    }

    pub fn with_max_age(max_age_secs: Option<u64>) -> Self {
        let cache_dir = Self::get_cache_dir();
        fs::create_dir_all(&cache_dir).ok();
        Self {
            cache_dir,
            max_age_secs,
        }
    }

    fn get_cache_dir() -> PathBuf {
        directories::ProjectDirs::from("ai", "lucyos", "lucyos")
            .map(|dirs| dirs.cache_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".lucyos/cache"))
    }

    fn url_to_filename(url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        let hash = hasher.finalize();
        hex::encode(hash)
    }

    fn get_cache_path(&self, url: &str) -> PathBuf {
        self.cache_dir.join(Self::url_to_filename(url))
    }

    pub fn get(&self, url: &str) -> Option<String> {
        let path = self.get_cache_path(url);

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
                fs::remove_file(&path).ok();
                return None;
            }
        }

        Some(entry.content)
    }

    pub fn set(&self, url: &str, content: &str) {
        let path = self.get_cache_path(url);

        let entry = CacheEntry {
            url: url.to_string(),
            content: content.to_string(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        };

        if let Ok(json) = serde_json::to_string(&entry) {
            fs::write(&path, json).ok();
        }
    }

    pub fn clear(&self) -> Result<(), std::io::Error> {
        if self.cache_dir.exists() {
            fs::remove_dir_all(&self.cache_dir)?;
        }
        fs::create_dir_all(&self.cache_dir)?;
        Ok(())
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}
