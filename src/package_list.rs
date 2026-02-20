use scraper::{Html, Selector};

pub async fn get_package_list(url: &str) -> Result<Vec<PackageInfo>, Box<dyn std::error::Error>> {
    let html_content = crate::html::get(url).await?;
    let document = Html::parse_document(&html_content);
    
    let sel = Selector::parse("ul > li > a").map_err(|e| format!("Invalid selector: {}", e))?;
    
    let base_url = "https://linuxfromscratch.org/~thomas/multilib-m32/";
    let mut packages: Vec<PackageInfo> = Vec::new();
    
    for element in document.select(&sel) {
        let href = element.value().attr("href").unwrap_or("");
        
        // Look for chapter05 (temp_tools), chapter06 (temp_tools), chapter08 (final/package)
        if href.starts_with("chapter05/") && href.ends_with(".html") {
            let name = href.trim_start_matches("chapter05/").trim_end_matches(".html");
            packages.push(PackageInfo {
                name: name.to_string(),
                prepare_host: Some(format!("{}{}", base_url, href)),
                temp_tools: None,
                package: None,
            });
        } else if href.starts_with("chapter06/") && href.ends_with(".html") {
            let name = href.trim_start_matches("chapter06/").trim_end_matches(".html");
            // Find existing package or create new one
            if let Some(pkg) = packages.iter_mut().find(|p| p.name == name) {
                pkg.temp_tools = Some(format!("{}{}", base_url, href));
            } else {
                packages.push(PackageInfo {
                    name: name.to_string(),
                    prepare_host: None,
                    temp_tools: Some(format!("{}{}", base_url, href)),
                    package: None,
                });
            }
        } else if href.starts_with("chapter08/") && href.ends_with(".html") {
            let name = href.trim_start_matches("chapter08/").trim_end_matches(".html");
            if let Some(pkg) = packages.iter_mut().find(|p| p.name == name) {
                pkg.package = Some(format!("{}{}", base_url, href));
            } else {
                packages.push(PackageInfo {
                    name: name.to_string(),
                    prepare_host: None,
                    temp_tools: None,
                    package: Some(format!("{}{}", base_url, href)),
                });
            }
        }
    }
    
    // Filter packages that have at least one stage
    packages.retain(|p| p.prepare_host.is_some() || p.temp_tools.is_some() || p.package.is_some());
    
    Ok(packages)
}

#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub name: String,
    pub prepare_host: Option<String>,
    pub temp_tools: Option<String>,
    pub package: Option<String>,
}
