use crate::package_list::{get_package_list, PackageInfo};
use crate::parser::{Package, BuildStage};

async fn scrape_stage(url: &str) -> Vec<crate::parser::ParsedCommand> {
    match crate::scraper::scrape_commands(url, "pre.userinput").await {
        Ok(commands) => commands,
        Err(e) => {
            eprintln!("  Error: {}", e);
            Vec::new()
        }
    }
}

async fn process_package(pkg_info: &PackageInfo) -> Option<Package> {
    println!("Processing: {}", pkg_info.name);
    
    let mut prepare_host = Vec::new();
    let mut temp_tools = Vec::new();
    let mut package = Vec::new();
    
    if let Some(ref url) = pkg_info.prepare_host {
        println!("  - prepare_host: {}", url);
        prepare_host = scrape_stage(url).await;
    }
    
    if let Some(ref url) = pkg_info.temp_tools {
        println!("  - temp_tools: {}", url);
        temp_tools = scrape_stage(url).await;
    }
    
    if let Some(ref url) = pkg_info.package {
        println!("  - package: {}", url);
        package = scrape_stage(url).await;
    }
    
    if prepare_host.is_empty() && temp_tools.is_empty() && package.is_empty() {
        println!("  No commands found, skipping...");
        return None;
    }
    
    let mut pkg = Package::new(&pkg_info.name, "1.0.0");
    pkg.set_description(&format!("Package: {}", pkg_info.name));
    
    if !prepare_host.is_empty() {
        pkg.add_stage(BuildStage::PrepareHost, prepare_host);
    }
    if !temp_tools.is_empty() {
        pkg.add_stage(BuildStage::TempTools, temp_tools);
    }
    if !package.is_empty() {
        pkg.add_stage(BuildStage::Package, package);
    }
    
    Some(pkg)
}

pub async fn run() {
    let index_url = "https://linuxfromscratch.org/~thomas/multilib-m32/index.html";
    println!("Fetching package list from: {}\n", index_url);

    match get_package_list(index_url).await {
        Ok(packages) => {
            println!("Found {} packages\n", packages.len());

            for pkg_info in &packages {
                if let Some(pkg) = process_package(pkg_info).await {
                    let (init_script, pkgbuild) = pkg.generate_all();
                    let output_dir = format!("output/{}", pkg_info.name);
                    std::fs::create_dir_all(&output_dir).ok();
                    std::fs::write(format!("{}/PKGBUILD", output_dir), &pkgbuild).ok();
                    std::fs::write(format!("{}/init.sh", output_dir), &init_script).ok();
                    println!("  -> Written to {}/\n", output_dir);
                }
            }
            println!("\nDone! All packages written to output/");
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }
}
