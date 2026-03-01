use indicatif::{ProgressBar, ProgressStyle};

pub async fn run(sources_dir: &str) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(sources_dir)?;
    
    let wget_list_url = "https://linuxfromscratch.org/mlfs/view/dev/wget-list-systemd";
    println!("  Fetching wget list from MLFS...\n");
    
    let sources = fetch_wget_list(wget_list_url).await?;
    let total = sources.len() as u64;
    println!("  Found {} sources\n", total);
    
    let pb = ProgressBar::new(total);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("  [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")
            .unwrap()
            .progress_chars("█▓░")
    );
    
    let mut downloaded = 0u64;
    let mut skipped = 0u64;
    let mut failed = 0u64;
    
    for url in &sources {
        let filename = url.rsplit('/').next().unwrap_or("unknown");
        let dest_path = format!("{}/{}", sources_dir, filename);
        
        pb.set_message(filename.to_string());
        
        if std::path::Path::new(&dest_path).exists() {
            skipped += 1;
        } else if download_file(url, &dest_path).await.is_ok() {
            downloaded += 1;
        } else {
            failed += 1;
        }
        pb.inc(1);
    }
    
    pb.finish_with_message(format!("Downloaded: {}  Skipped: {}  Failed: {}", downloaded, skipped, failed));
    println!();
    
    Ok(())
}

async fn fetch_wget_list(url: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let content = crate::html::get(url).await?;
    Ok(content.lines()
        .filter(|l| l.starts_with("http"))
        .map(|l| l.trim().to_string())
        .collect())
}

async fn download_file(url: &str, dest: &str) -> Result<(), Box<dyn std::error::Error>> {
    let response = reqwest::get(url).await?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()).into());
    }
    std::fs::write(dest, response.bytes().await?)?;
    Ok(())
}
