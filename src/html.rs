use crate::cache::Cache;
use std::sync::OnceLock;

static CACHE: OnceLock<Cache> = OnceLock::new();

fn get_cache() -> &'static Cache {
    CACHE.get_or_init(Cache::new)
}

pub async fn get(url: &str) -> Result<String, reqwest::Error> {
    if let Some(cached) = get_cache().get_http(url) {
        return Ok(cached);
    }

    let response = reqwest::get(url).await?;
    let body = response.text().await?;
    
    get_cache().set_http(url, &body);
    
    Ok(body)
}

pub fn clear_cache() -> Result<(), std::io::Error> {
    get_cache().clear()?;
    Ok(())
}
