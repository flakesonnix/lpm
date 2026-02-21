use std::path::PathBuf;

pub async fn run(dir: Option<String>) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = dir.unwrap_or_else(|| format!("{}/LucyOS/build", home));
    let sources_dir = format!("{}/sources", build_dir);
    
    println!("{}", "=== Downloading MLFS Sources ===");
    println!("  Build directory: {}", build_dir);
    println!("  Sources directory: {}", sources_dir);
    println!("");
    
    // Create sources directory
    if let Err(e) = std::fs::create_dir_all(&sources_dir) {
        eprintln!("  [FAIL] Failed to create sources directory: {}", e);
        return;
    }
    
    let wget_list_url = "https://linuxfromscratch.org/mlfs/view/dev/wget-list-systemd";
    println!("  Fetching wget list from: {}", wget_list_url);
    
    // Fetch the wget list
    let sources = match fetch_wget_list(wget_list_url).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("  [FAIL] Failed to fetch wget list: {}", e);
            return;
        }
    };
    
    println!("  Found {} sources to download\n", sources.len());
    
    let mut downloaded = 0;
    let mut skipped = 0;
    let mut failed = 0;
    
    for (i, url) in sources.iter().enumerate() {
        let filename = url.split('/').last().unwrap_or("unknown");
        let dest_path = format!("{}/{}", sources_dir, filename);
        
        // Skip if already downloaded
        if std::path::Path::new(&dest_path).exists() {
            println!("  [{}/{}] SKIP {} (exists)", i + 1, sources.len(), filename);
            skipped += 1;
            continue;
        }
        
        println!("  [{}/{}] Downloading {}...", i + 1, sources.len(), filename);
        
        match download_file(url, &dest_path).await {
            Ok(_) => {
                println!("             ✓ Downloaded");
                downloaded += 1;
            }
            Err(e) => {
                eprintln!("             ✗ Failed: {}", e);
                failed += 1;
            }
        }
    }
    
    println!("\n{}", "=== Download Summary ===");
    println!("  Downloaded: {}", downloaded);
    println!("  Skipped:    {}", skipped);
    println!("  Failed:     {}", failed);
    println!("\n  Sources saved to: {}", sources_dir);
}

async fn fetch_wget_list(url: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let html_content = crate::html::get(url).await?;
    
    // Parse URLs - one per line
    let urls: Vec<String> = html_content
        .lines()
        .filter(|line| line.starts_with("http"))
        .map(|line| line.trim().to_string())
        .collect();
    
    Ok(urls)
}

async fn download_file(url: &str, dest: &str) -> Result<(), Box<dyn std::error::Error>> {
    let response = reqwest::get(url).await?;
    
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()).into());
    }
    
    let bytes = response.bytes().await?;
    std::fs::write(dest, bytes)?;
    
    Ok(())
}
