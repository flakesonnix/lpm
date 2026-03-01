use std::path::Path;

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let index_url = "https://linuxfromscratch.org/~thomas/multilib-m32/index.html";
    println!("  Fetching package list...\n");
    
    let packages = crate::package_list::get_package_list(index_url).await?;
    let total = packages.len() as u64;
    println!("  Found {} packages\n", total);
    
    let pb = indicatif::ProgressBar::new(total);
    pb.set_style(
        indicatif::ProgressStyle::default_bar()
            .template("  [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")
            .unwrap()
            .progress_chars("█▓░")
    );
    
    let output_dir = Path::new("output");
    std::fs::create_dir_all(output_dir)?;
    
    let mut generated = 0u64;
    
    for pkg_info in &packages {
        pb.set_message(pkg_info.name.clone());
        
        if let Some(pkg) = process_package(pkg_info).await {
            if write_package(output_dir, &pkg_info.name, &pkg) {
                generated += 1;
            }
        }
        pb.inc(1);
    }
    
    pb.finish_with_message(format!("Generated {} build scripts", generated));
    println!();
    
    Ok(())
}

async fn process_package(pkg_info: &crate::package_list::PackageInfo) -> Option<crate::parser::Package> {
    let mut pkg = crate::parser::Package::new(&pkg_info.name, "1.0.0");
    let mut has_commands = false;
    
    if let Some(ref url) = pkg_info.prepare_host {
        let cmds = crate::scraper::scrape_commands(url, "pre.userinput").await.unwrap_or_default();
        if !cmds.is_empty() {
            pkg.add_stage(crate::parser::BuildStage::PrepareHost, cmds);
            has_commands = true;
        }
    }
    
    if let Some(ref url) = pkg_info.temp_tools {
        let cmds = crate::scraper::scrape_commands(url, "pre.userinput").await.unwrap_or_default();
        if !cmds.is_empty() {
            pkg.add_stage(crate::parser::BuildStage::TempTools, cmds);
            has_commands = true;
        }
    }
    
    if let Some(ref url) = pkg_info.package {
        let cmds = crate::scraper::scrape_commands(url, "pre.userinput").await.unwrap_or_default();
        if !cmds.is_empty() {
            pkg.add_stage(crate::parser::BuildStage::Package, cmds);
            has_commands = true;
        }
    }
    
    if has_commands { Some(pkg) } else { None }
}

fn write_package(output_dir: &Path, name: &str, pkg: &crate::parser::Package) -> bool {
    let pkg_dir = output_dir.join(name);
    if std::fs::create_dir_all(&pkg_dir).is_err() {
        return false;
    }
    
    let (init_script, pkgbuild) = pkg.generate_all();
    std::fs::write(pkg_dir.join("init.sh"), &init_script).is_ok()
        && std::fs::write(pkg_dir.join("PKGBUILD"), &pkgbuild).is_ok()
}
