use std::path::{Path, PathBuf};
use std::process::Command;
use std::fs;
use crate::privilege;

pub struct BuildConfig {
    pub build_dir: String,
    pub rootfs: String,
    pub sources: String,
    pub logs: String,
    pub jobs: u32,
    pub lfs: String,
    pub create_stage3: bool,
    pub priv_esc: privilege::PrivilegeEscalation,
}

impl BuildConfig {
    pub fn new(build_dir: &str, jobs: u32, create_stage3: bool, priv_esc: privilege::PrivilegeEscalation) -> Self {
        Self {
            build_dir: build_dir.to_string(),
            rootfs: format!("{}/rootfs", build_dir),
            sources: format!("{}/sources", build_dir),
            logs: format!("{}/logs", build_dir),
            jobs,
            lfs: format!("{}/lfs", build_dir),
            create_stage3,
            priv_esc,
        }
    }
}

pub async fn run(dir: Option<String>, jobs: u32, stage: String, create_stage3: bool) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = dir.unwrap_or_else(|| format!("{}/LucyOS/build", home));
    
    // Detect and setup privilege escalation
    let config_path = std::path::PathBuf::from(format!("{}/.config/lucyos/lucyos.conf", home));
    let priv_esc = privilege::get_or_prompt(&config_path);
    
    let config = BuildConfig::new(&build_dir, jobs, create_stage3, priv_esc);
    
    println!("{}", "=== LucyOS Stage3 Build ===");
    println!("  Build directory: {}", config.build_dir);
    println!("  Rootfs: {}", config.rootfs);
    println!("  Jobs: {}", config.jobs);
    println!("  Stage: {}", stage);
    println!("  Privilege escalation: {}", config.priv_esc.as_str());
    if config.create_stage3 {
        println!("  Create Stage3: enabled");
    }
    println!("");
    
    // Check if we have root/sudo access
    if !privilege::is_root() {
        if config.priv_esc == privilege::PrivilegeEscalation::None {
            eprintln!("  [WARN] Not running as root and no sudo/doas available.");
            eprintln!("  [WARN] Some operations may fail.");
        } else {
            println!("  [INFO] Will use {} for privileged operations", config.priv_esc.as_str());
        }
    }
    
    // Create directory structure
    if !create_dirs(&config) {
        return;
    }
    
    // Set LFS environment variable
    std::env::set_var("LFS", &config.lfs);
    std::env::set_var("MAKEFLAGS", format!("-j{}", config.jobs));
    
    match stage.as_str() {
        "cross" => build_cross_toolchain(&config).await,
        "temp" => build_temp_tools(&config).await,
        "chroot" => build_chroot(&config).await,
        "final" => build_final(&config).await,
        "all" => build_all(&config).await,
        _ => {
            eprintln!("  [FAIL] Unknown stage: {}", stage);
            eprintln!("  Valid stages: cross, temp, chroot, final, all");
        }
    }
    
    if create_stage3 && stage != "final" && stage != "all" {
        create_stage3_tarball(&config);
    }
}

fn create_dirs(config: &BuildConfig) -> bool {
    let dirs = [
        &config.build_dir,
        &config.rootfs,
        &config.sources,
        &config.logs,
        &config.lfs,
        &format!("{}/tools", config.lfs),
    ];
    
    for dir in &dirs {
        if let Err(e) = fs::create_dir_all(dir) {
            eprintln!("  [FAIL] Failed to create {}: {}", dir, e);
            return false;
        }
        println!("  [OK] Created: {}", dir);
    }
    
    // Create symlink /tools -> $LFS/tools if running as root
    if privilege::is_root() && !Path::new("/tools").exists() {
        let _ = Command::new("ln")
            .args(["-sf", &format!("{}/tools", config.lfs), "/tools"])
            .status();
        println!("  [OK] Created symlink /tools -> {}/tools", config.lfs);
    }
    
    true
}

async fn build_cross_toolchain(config: &BuildConfig) {
    println!("\n{}", "=== Building Cross Toolchain ===");
    
    let packages = vec![
        ("binutils-pass1", "Binutils - Pass 1"),
        ("gcc-pass1", "GCC - Pass 1"),
        ("linux-headers", "Linux API Headers"),
        ("glibc", "Glibc"),
        ("gcc-libstdc++", "Libstdc++"),
    ];
    
    for (pkg, name) in packages {
        println!("\n  [{}] Building {}...", "BUILD", name);
        if !build_package(pkg, config).await {
            eprintln!("  [FAIL] Failed to build {}", name);
            return;
        }
    }
    
    println!("\n  [OK] Cross toolchain built successfully!");
}

async fn build_temp_tools(config: &BuildConfig) {
    println!("\n{}", "=== Building Temporary Tools ===");
    
    let packages = vec![
        ("m4", "M4"),
        ("ncurses", "Ncurses"),
        ("bash", "Bash"),
        ("coreutils", "Coreutils"),
        ("diffutils", "Diffutils"),
        ("file", "File"),
        ("findutils", "Findutils"),
        ("gawk", "Gawk"),
        ("grep", "Grep"),
        ("gzip", "Gzip"),
        ("make", "Make"),
        ("patch", "Patch"),
        ("sed", "Sed"),
        ("tar", "Tar"),
        ("xz", "Xz"),
        ("binutils-pass2", "Binutils - Pass 2"),
        ("gcc-pass2", "GCC - Pass 2"),
    ];
    
    for (pkg, name) in packages {
        println!("\n  [{}] Building {}...", "BUILD", name);
        if !build_package(pkg, config).await {
            eprintln!("  [FAIL] Failed to build {}", name);
            return;
        }
    }
    
    println!("\n  [OK] Temporary tools built successfully!");
}

async fn build_chroot(config: &BuildConfig) {
    println!("\n{}", "=== Setting up Chroot Environment ===");
    
    // Create virtual filesystems
    let vfs_dirs = ["proc", "sys", "dev", "dev/pts", "run", "tmp"];
    for dir in &vfs_dirs {
        let path = format!("{}/{}", config.rootfs, dir);
        if let Err(e) = fs::create_dir_all(&path) {
            eprintln!("  [FAIL] Failed to create {}: {}", path, e);
            return;
        }
    }
    println!("  [OK] Created virtual filesystem directories");
    
    // Mount virtual filesystems
    if privilege::is_root() {
        let mounts = [
            ("proc", "proc", &format!("{}/proc", config.rootfs)),
            ("sysfs", "sysfs", &format!("{}/sys", config.rootfs)),
            ("devtmpfs", "devtmpfs", &format!("{}/dev", config.rootfs)),
        ];
        
        for (fstype, src, dst) in &mounts {
            let result = Command::new("mount")
                .args(["-t", fstype, src, dst])
                .status();
            
            match result {
                Ok(s) if s.success() => println!("  [OK] Mounted {}", dst),
                _ => eprintln!("  [WARN] Failed to mount {} (may already be mounted)", dst),
            }
        }
    }
    
    // Build chroot packages
    let packages = [
        ("gettext", "Gettext"),
        ("bison", "Bison"),
        ("perl", "Perl"),
        ("python", "Python"),
        ("texinfo", "Texinfo"),
        ("util-linux", "Util-linux"),
    ];
    
    for (pkg, name) in packages {
        println!("\n  [{}] Building {}...", "BUILD", name);
        if !build_package(pkg, config).await {
            eprintln!("  [FAIL] Failed to build {}", name);
            return;
        }
    }
    
    println!("\n  [OK] Chroot environment ready!");
}

async fn build_final(config: &BuildConfig) {
    println!("\n{}", "=== Building Final System ===");
    
    let packages = [
        ("man-pages", "Man-pages"),
        ("iana-etc", "Iana-Etc"),
        ("glibc", "Glibc"),
        ("zlib", "Zlib"),
        ("bzip2", "Bzip2"),
        ("xz", "Xz"),
        ("zstd", "Zstd"),
        ("file", "File"),
        ("readline", "Readline"),
        ("ncurses", "Ncurses"),
        ("shadow", "Shadow"),
        ("gcc", "GCC"),
        ("bash", "Bash"),
        ("coreutils", "Coreutils"),
        ("util-linux", "Util-linux"),
    ];
    
    for (pkg, name) in packages {
        println!("\n  [{}] Building {}...", "BUILD", name);
        if !build_package(pkg, config).await {
            eprintln!("  [FAIL] Failed to build {}", name);
            return;
        }
    }
    
    if config.create_stage3 {
        create_stage3_tarball(config);
    }
}

async fn build_all(config: &BuildConfig) {
    build_cross_toolchain(config).await;
    build_temp_tools(config).await;
    build_chroot(config).await;
    build_final(config).await;
}

async fn build_package(name: &str, config: &BuildConfig) -> bool {
    // Get absolute path to script from current working directory
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let script_path = cwd.join("output").join(name).join("init.sh");
    
    if !script_path.exists() {
        eprintln!("  [WARN] No build script found for {}, skipping", name);
        return true; // Continue even if script doesn't exist
    }
    
    // Set package directory inside build directory
    let lucyos_pkgs = format!("{}/packages", config.build_dir);
    
    // Execute the build script
    let result = Command::new("bash")
        .arg(&script_path)
        .env("LFS", &config.lfs)
        .env("JOBS", config.jobs.to_string())
        .env("ROOTFS", &config.rootfs)
        .env("SOURCES", &config.sources)
        .env("LOGS", &config.logs)
        .env("LUCYOS_PKGS", &lucyos_pkgs)
        .env("PKGDIR", format!("{}/{}", lucyos_pkgs, name))
        .current_dir(&config.build_dir)
        .status();
    
    match result {
        Ok(s) if s.success() => {
            println!("  [OK] {} built successfully", name);
            true
        }
        Ok(s) => {
            eprintln!("  [FAIL] {} build failed with status: {}", name, s);
            false
        }
        Err(e) => {
            eprintln!("  [FAIL] Failed to execute build script: {}", e);
            false
        }
    }
}

fn create_stage3_tarball(config: &BuildConfig) {
    println!("\n{}", "=== Creating Stage3 Tarball ===");
    
    let tarball = format!("{}/lucyos-stage3-{}.tar.xz", 
        config.build_dir, 
        chrono::Local::now().format("%Y%m%d")
    );
    
    let result = Command::new("tar")
        .args([
            "-C", &config.rootfs,
            "-cJf", &tarball,
            "--exclude=proc/*",
            "--exclude=sys/*", 
            "--exclude=dev/*",
            "--exclude=run/*",
            "--exclude=tmp/*",
            "."
        ])
        .status();
    
    match result {
        Ok(s) if s.success() => {
            if let Ok(meta) = fs::metadata(&tarball) {
                let size_mb = meta.len() as f64 / 1_048_576.0;
                println!("  [OK] Stage3 tarball created: {}", tarball);
                println!("  [INFO] Size: {:.2} MB", size_mb);
            }
        }
        _ => {
            eprintln!("  [FAIL] Failed to create stage3 tarball");
        }
    }
}
