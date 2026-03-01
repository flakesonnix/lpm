use std::path::{Path, PathBuf};
use std::fs::File;

pub async fn run(build_dir: &str, sources_dir: &str, lpm_pkgs: &str, logs_dir: &str, jobs: u32, stage: &str) -> (usize, usize) {
    let config_path = PathBuf::from(format!("{}/.config/lpm/lpm.conf", 
        std::env::var("HOME").unwrap_or_else(|_| "/root".to_string())));
    let _priv_esc = crate::privilege::get_or_prompt(&config_path);
    
    std::env::set_var("JOBS", jobs.to_string());
    std::env::set_var("SOURCES", sources_dir);
    std::env::set_var("ROOTFS", format!("{}/rootfs", build_dir));
    std::env::set_var("LPM_PKGS", lpm_pkgs);
    std::env::set_var("LOGS", logs_dir);
    
    let packages = get_package_list(stage);
    let total = packages.len() as u64;
    
    let pb = indicatif::ProgressBar::new(total);
    pb.set_style(
        indicatif::ProgressStyle::default_bar()
            .template("  [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")
            .unwrap()
            .progress_chars("█▓░")
    );
    
    let mut success = 0;
    let mut fail = 0;
    
    for pkg in &packages {
        pb.set_message(pkg.display_name.clone());
        
        if build_package(&pkg, build_dir, sources_dir, lpm_pkgs, logs_dir, jobs) {
            success += 1;
        } else {
            fail += 1;
        }
        pb.inc(1);
    }
    
    pb.finish_with_message(format!("Success: {}  Failed: {}", success, fail));
    
    (success, fail)
}

fn get_package_list(stage: &str) -> Vec<PackageBuild> {
    match stage {
        "cross" => vec![
            PackageBuild::new("binutils-pass1", "Binutils", "binutils"),
            PackageBuild::new("gcc-pass1", "GCC", "gcc"),
            PackageBuild::new("linux-headers", "Linux Headers", "linux"),
            PackageBuild::new("glibc", "Glibc", "glibc"),
        ],
        _ => vec![
            PackageBuild::new("binutils-pass1", "Binutils", "binutils"),
            PackageBuild::new("gcc-pass1", "GCC", "gcc"),
            PackageBuild::new("linux-headers", "Linux Headers", "linux"),
            PackageBuild::new("glibc", "Glibc", "glibc"),
            PackageBuild::new("m4", "M4", "m4"),
            PackageBuild::new("ncurses", "Ncurses", "ncurses"),
            PackageBuild::new("bash", "Bash", "bash"),
            PackageBuild::new("coreutils", "Coreutils", "coreutils"),
            PackageBuild::new("gzip", "Gzip", "gzip"),
            PackageBuild::new("make", "Make", "make"),
        ],
    }
}

fn build_package(pkg: &PackageBuild, build_dir: &str, sources_dir: &str, lpm_pkgs: &str, logs_dir: &str, jobs: u32) -> bool {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let script_path = cwd.join("output").join(&pkg.name).join("init.sh");
    
    let pkg_dir = format!("{}/{}", lpm_pkgs, pkg.name);
    let src_dir = format!("{}/src", pkg_dir);
    let build_dir_inner = format!("{}/build", pkg_dir);
    
    let _ = std::fs::create_dir_all(&src_dir);
    let _ = std::fs::create_dir_all(&build_dir_inner);
    let _ = std::fs::create_dir_all(logs_dir);
    
    if let Some(source_path) = find_source(sources_dir, &pkg.source_pattern) {
        let _ = extract_tarball(&source_path, &src_dir);
    }
    
    if !script_path.exists() {
        return true;
    }
    
    std::process::Command::new("bash")
        .arg(&script_path)
        .env("SOURCES", sources_dir)
        .env("ROOTFS", format!("{}/rootfs", build_dir))
        .env("LPM_PKGS", lpm_pkgs)
        .env("LOGS", logs_dir)
        .env("JOBS", jobs.to_string())
        .current_dir(&pkg_dir)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn find_source(sources_dir: &str, pattern: &str) -> Option<PathBuf> {
    std::fs::read_dir(sources_dir).ok()?
        .filter_map(Result::ok)
        .find(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.contains(pattern) && is_tarball_name(&name)
        })
        .map(|e| e.path())
}

fn extract_tarball(path: &Path, dest: &str) -> Result<(), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    
    let result = if filename.ends_with(".tar.gz") || filename.ends_with(".tgz") {
        tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(dest)
    } else if filename.ends_with(".tar.xz") || filename.ends_with(".tar.lzma") {
        tar::Archive::new(xz2::read::XzDecoder::new(file)).unpack(dest)
    } else if filename.ends_with(".tar.zst") {
        tar::Archive::new(zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?).unpack(dest)
    } else if filename.ends_with(".tar.bz2") || filename.ends_with(".tbz2") {
        tar::Archive::new(bzip2::read::BzDecoder::new(file)).unpack(dest)
    } else if filename.ends_with(".tar") {
        tar::Archive::new(file).unpack(dest)
    } else {
        return Err(format!("Unknown archive format: {}", filename));
    };
    
    result.map_err(|e| e.to_string())
}

struct PackageBuild {
    name: String,
    display_name: String,
    source_pattern: String,
}

impl PackageBuild {
    fn new(name: &str, display_name: &str, source_pattern: &str) -> Self {
        Self {
            name: name.to_string(),
            display_name: display_name.to_string(),
            source_pattern: source_pattern.to_string(),
        }
    }
}

fn is_tarball_name(name: &str) -> bool {
    name.ends_with(".tar.gz") || name.ends_with(".tgz") ||
    name.ends_with(".tar.xz") || name.ends_with(".tar.lzma") ||
    name.ends_with(".tar.zst") ||
    name.ends_with(".tar.bz2") || name.ends_with(".tbz2") ||
    name.ends_with(".tar")
}
