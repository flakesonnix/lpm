use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Pkgbuild {
    pub pkgname: String,
    pub pkgver: String,
    pub pkgrel: String,
    pub pkgdesc: Option<String>,
    pub url: Option<String>,
    pub license: Option<String>,
    pub arch: Vec<String>,
    pub depends: Vec<String>,
    pub makedepends: Vec<String>,
    pub checkdepends: Vec<String>,
    pub optdepends: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub source: Vec<SourceEntry>,
    pub sha256sums: Vec<String>,
    pub sha512sums: Vec<String>,
    pub md5sums: Vec<String>,
    pub validpgpkeys: Vec<String>,
    pub prepare: Option<String>,
    pub build: Option<String>,
    pub check: Option<String>,
    pub package: Option<String>,
    pub options: Vec<String>,
    pub backup: Vec<String>,
    pub install: Option<String>,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SourceEntry {
    pub url: String,
    pub filename: Option<String>,
}

impl Pkgbuild {
    pub fn parse(content: &str) -> Result<Self, String> {
        let mut pkgbuild = Pkgbuild::default();
        let mut functions: HashMap<String, String> = HashMap::new();
        let mut current_function: Option<String> = None;
        let mut function_content = String::new();
        let mut brace_count = 0;

        for line in content.lines() {
            let trimmed = line.trim();

            if trimmed.starts_with('#') || trimmed.is_empty() {
                continue;
            }

            if let Some(func_name) = Self::detect_function_start(trimmed) {
                current_function = Some(func_name);
                function_content.clear();
                brace_count = 0;
                if trimmed.contains('{') {
                    brace_count += trimmed.matches('{').count() as i32;
                    brace_count -= trimmed.matches('}').count() as i32;
                    if brace_count == 0 {
                        functions.insert(current_function.take().unwrap(), function_content.clone());
                    }
                }
                continue;
            }

            if let Some(ref func) = current_function {
                brace_count += trimmed.matches('{').count() as i32;
                brace_count -= trimmed.matches('}').count() as i32;

                if brace_count <= 0 && trimmed.contains('}') {
                    function_content.push_str(trimmed.trim_end_matches('}'));
                    functions.insert(func.clone(), function_content.clone());
                    current_function = None;
                } else {
                    function_content.push_str(trimmed);
                    function_content.push('\n');
                }
                continue;
            }

            Self::parse_variable(trimmed, &mut pkgbuild);
        }

        pkgbuild.prepare = functions.get("prepare").cloned();
        pkgbuild.build = functions.get("build").cloned();
        pkgbuild.check = functions.get("check").cloned();
        pkgbuild.package = functions.get("package").cloned();

        Ok(pkgbuild)
    }

    fn detect_function_start(line: &str) -> Option<String> {
        for func in ["prepare", "build", "check", "package"] {
            if line.starts_with(&format!("{}()", func)) || line.starts_with(&format!("{} ()", func)) {
                return Some(func.to_string());
            }
        }
        None
    }

    fn parse_variable(line: &str, pkgbuild: &mut Pkgbuild) {
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = Self::parse_value(value.trim());

            match key {
                "pkgname" => pkgbuild.pkgname = value,
                "pkgver" => pkgbuild.pkgver = value,
                "pkgrel" => pkgbuild.pkgrel = value,
                "pkgdesc" => pkgbuild.pkgdesc = Some(Self::unquote(&value)),
                "url" => pkgbuild.url = Some(Self::unquote(&value)),
                "license" => pkgbuild.license = Some(Self::unquote(&value)),
                "arch" => pkgbuild.arch = Self::parse_array(&value),
                "depends" => pkgbuild.depends = Self::parse_array(&value),
                "makedepends" => pkgbuild.makedepends = Self::parse_array(&value),
                "checkdepends" => pkgbuild.checkdepends = Self::parse_array(&value),
                "optdepends" => {
                    pkgbuild.optdepends = Self::parse_array(&value)
                        .into_iter()
                        .map(|s| s.split(':').next().unwrap_or(&s).trim().to_string())
                        .collect()
                }
                "provides" => pkgbuild.provides = Self::parse_array(&value),
                "conflicts" => pkgbuild.conflicts = Self::parse_array(&value),
                "replaces" => pkgbuild.replaces = Self::parse_array(&value),
                "source" => pkgbuild.source = Self::parse_sources(&value),
                "sha256sums" => pkgbuild.sha256sums = Self::parse_array(&value),
                "sha512sums" => pkgbuild.sha512sums = Self::parse_array(&value),
                "md5sums" => pkgbuild.md5sums = Self::parse_array(&value),
                "validpgpkeys" => pkgbuild.validpgpkeys = Self::parse_array(&value),
                "options" => pkgbuild.options = Self::parse_array(&value),
                "backup" => pkgbuild.backup = Self::parse_array(&value),
                "install" => pkgbuild.install = Some(Self::unquote(&value)),
                "changelog" => pkgbuild.changelog = Some(Self::unquote(&value)),
                _ => {}
            }
        }
    }

    fn parse_value(value: &str) -> String {
        let mut result = String::new();
        let mut in_quote = false;
        let mut quote_char = ' ';
        let chars: Vec<char> = value.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            let c = chars[i];

            match c {
                '\'' | '"' if !in_quote => {
                    in_quote = true;
                    quote_char = c;
                }
                '\'' | '"' if in_quote && c == quote_char => {
                    in_quote = false;
                }
                '\\' if in_quote && i + 1 < chars.len() => {
                    i += 1;
                    result.push(chars[i]);
                }
                '$' if i + 1 < chars.len() && chars[i + 1] == '{' => {
                    i += 2;
                    let mut var_name = String::new();
                    while i < chars.len() && chars[i] != '}' {
                        var_name.push(chars[i]);
                        i += 1;
                    }
                    if let Ok(val) = std::env::var(&var_name) {
                        result.push_str(&val);
                    }
                }
                '$' if i + 1 < chars.len() && chars[i + 1].is_alphanumeric() => {
                    i += 1;
                    let mut var_name = String::new();
                    while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                        var_name.push(chars[i]);
                        i += 1;
                    }
                    i -= 1;
                    if let Ok(val) = std::env::var(&var_name) {
                        result.push_str(&val);
                    }
                }
                _ if !in_quote && (c == ' ' || c == '\t') => {}
                _ => result.push(c),
            }
            i += 1;
        }

        result
    }

    fn unquote(s: &str) -> String {
        s.trim_matches('"').trim_matches('\'').to_string()
    }

    fn parse_array(value: &str) -> Vec<String> {
        let value = value.trim();

        if value.starts_with('(') && value.ends_with(')') {
            let inner = &value[1..value.len() - 1];
            inner.split_whitespace().map(|s| Self::unquote(s)).filter(|s| !s.is_empty()).collect()
        } else if value.starts_with('(') {
            value[1..].split_whitespace().map(|s| Self::unquote(s)).filter(|s| !s.is_empty() && !s.starts_with(')')).collect()
        } else {
            value.split_whitespace().map(|s| Self::unquote(s)).filter(|s| !s.is_empty()).collect()
        }
    }

    fn parse_sources(value: &str) -> Vec<SourceEntry> {
        Self::parse_array(value).into_iter().map(|entry| {
            if let Some(pos) = entry.find("::") {
                SourceEntry {
                    filename: Some(entry[..pos].to_string()),
                    url: entry[pos + 2..].to_string(),
                }
            } else {
                SourceEntry { filename: None, url: entry }
            }
        }).collect()
    }

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path).map_err(|e| format!("Failed to read PKGBUILD: {}", e))?;
        Self::parse(&content)
    }

    pub async fn from_aur(package: &str) -> Result<Self, String> {
        let url = format!("https://aur.archlinux.org/cgit/aur.git/plain/PKGBUILD?h={}", package);
        
        let response = reqwest::get(&url).await.map_err(|e| format!("Failed to fetch from AUR: {}", e))?;
        
        if !response.status().is_success() {
            return Err(format!("Package not found in AUR: {}", package));
        }
        
        let content = response.text().await.map_err(|e| format!("Failed to read response: {}", e))?;
        Self::parse(&content)
    }

    pub fn generate_init_script(&self) -> String {
        let mut script = String::new();

        script.push_str("#!/bin/bash\n\nset -e\n\n");
        script.push_str(&format!("PKGNAME=\"{}\"\n", self.pkgname));
        script.push_str(&format!("PKGVER=\"{}\"\n", self.pkgver));
        script.push_str(&format!("PKGDIR=\"${{LPM_PKGS:-/var/lib/lpm/packages}}/{}\"\n", self.pkgname));
        script.push_str("SOURCES=\"${SOURCES:-$HOME/LPM/build/sources}\"\n");
        script.push_str("ROOTFS=\"${ROOTFS:-$HOME/LPM/build/rootfs}\"\n");
        script.push_str("LOGS=\"${LOGS:-$HOME/LPM/build/logs}\"\n");
        script.push_str("JOBS=\"${JOBS:-$(nproc)}\"\n\n");

        script.push_str("init_pkgdir() {\n    mkdir -p \"$PKGDIR\"/{src,pkg,build,logs}\n}\n\n");

        script.push_str("download_sources() {\n    cd \"$SOURCES\"\n");
        for src in &self.source {
            let default_name = src.url.split('/').last().unwrap_or("source").to_string();
            let filename = src.filename.as_ref().unwrap_or(&default_name);
            script.push_str(&format!("    [ -f \"{}\" ] || curl -LJO \"{}\"\n", filename, src.url));
        }
        script.push_str("}\n\n");

        script.push_str("extract_sources() {\n    cd \"$PKGDIR/src\"\n");
        for src in &self.source {
            let default_name = src.url.split('/').last().unwrap_or("source").to_string();
            let filename = src.filename.as_ref().unwrap_or(&default_name);
            script.push_str(&format!("    tar -xf \"$SOURCES/{}\"\n", filename));
        }
        script.push_str("}\n\n");

        if let Some(ref prepare) = self.prepare {
            script.push_str("prepare() {\n    cd \"$PKGDIR/src\"\n");
            for line in prepare.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    script.push_str(&format!("    {}\n", trimmed));
                }
            }
            script.push_str("}\n\n");
        }

        if let Some(ref build) = self.build {
            script.push_str("build() {\n    cd \"$PKGDIR/src\"\n");
            for line in build.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    script.push_str(&format!("    {}\n", trimmed));
                }
            }
            script.push_str("}\n\n");
        }

        if let Some(ref package) = self.package {
            script.push_str("package() {\n    cd \"$PKGDIR/src\"\n");
            for line in package.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    script.push_str(&format!("    {}\n", trimmed));
                }
            }
            script.push_str("}\n\n");
        }

        script.push_str("# Main\ninit_pkgdir\ndownload_sources\nextract_sources\n");
        if self.prepare.is_some() { script.push_str("prepare\n"); }
        if self.build.is_some() { script.push_str("build\n"); }
        if self.package.is_some() { script.push_str("package\n"); }
        script.push_str("\necho \"Package $PKGNAME built successfully!\"\n");

        script
    }
}

pub struct AurConverter;

impl AurConverter {
    pub async fn convert_package(package: &str, output_dir: &Path) -> Result<(), String> {
        println!("Fetching {} from AUR...", package);

        let pkgbuild = Pkgbuild::from_aur(package).await?;

        println!("  Package: {} {}", pkgbuild.pkgname, pkgbuild.pkgver);
        println!("  Description: {}", pkgbuild.pkgdesc.as_deref().unwrap_or("N/A"));
        println!("  Dependencies: {}", pkgbuild.depends.join(", "));

        let pkg_dir = output_dir.join(&pkgbuild.pkgname);
        std::fs::create_dir_all(&pkg_dir).map_err(|e| format!("Failed to create output directory: {}", e))?;

        std::fs::write(pkg_dir.join("init.sh"), pkgbuild.generate_init_script())
            .map_err(|e| format!("Failed to write init.sh: {}", e))?;

        println!("  Written to {}/", pkg_dir.display());

        Ok(())
    }

    pub fn convert_local(pkgbuild_path: &Path, output_dir: &Path) -> Result<(), String> {
        println!("Converting local PKGBUILD...");

        let pkgbuild = Pkgbuild::from_file(pkgbuild_path)?;

        println!("  Package: {} {}", pkgbuild.pkgname, pkgbuild.pkgver);

        let pkg_dir = output_dir.join(&pkgbuild.pkgname);
        std::fs::create_dir_all(&pkg_dir).map_err(|e| format!("Failed to create output directory: {}", e))?;

        std::fs::write(pkg_dir.join("init.sh"), pkgbuild.generate_init_script())
            .map_err(|e| format!("Failed to write init.sh: {}", e))?;

        println!("  Written to {}/", pkg_dir.display());

        Ok(())
    }
}
