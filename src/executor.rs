use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

#[allow(dead_code)]
pub struct Executor;

#[allow(dead_code)]
impl Executor {
    pub fn run(command: &str) -> Result<(), String> {
        let parts = Self::parse_command(command);
        if parts.is_empty() {
            return Ok(());
        }

        let cmd = parts[0].as_str();
        let args: Vec<&str> = parts[1..].iter().map(|s| s.as_str()).collect();

        match cmd {
            "cd" => Self::cd(&args),
            "mkdir" => Self::mkdir(&args),
            "cp" => Self::cp(&args),
            "mv" => Self::mv(&args),
            "rm" => Self::rm(&args),
            "ln" => Self::ln(&args),
            "chmod" => Self::chmod(&args),
            "chown" => Self::chown(&args),
            "cat" => Self::cat(&args),
            "echo" => Self::echo(&args),
            "touch" => Self::touch(&args),
            "export" => Self::export(&args),
            "sed" => Self::sed(&args),
            "grep" => Self::grep(&args),
            "find" => Self::find(&args),
            "patch" => Self::patch(&args),
            "tar" => Self::tar(&args),
            "make" => Self::make(&args),
            _ => Self::sh(command),
        }
    }

    fn parse_command(cmd: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut current = String::new();
        let mut in_quote = false;
        let mut quote_char = ' ';

        for c in cmd.chars() {
            match c {
                '\'' | '"' if !in_quote => {
                    in_quote = true;
                    quote_char = c;
                }
                '\'' | '"' if in_quote && c == quote_char => {
                    in_quote = false;
                }
                ' ' | '\t' if !in_quote => {
                    if !current.is_empty() {
                        parts.push(current.clone());
                        current.clear();
                    }
                }
                _ => current.push(c),
            }
        }
        if !current.is_empty() {
            parts.push(current);
        }
        parts
    }

    fn cd(args: &[&str]) -> Result<(), String> {
        if args.is_empty() {
            return Err("cd: missing operand".to_string());
        }
        std::env::set_current_dir(args[0]).map_err(|e| e.to_string())
    }

    fn mkdir(args: &[&str]) -> Result<(), String> {
        let create_parents = args
            .iter()
            .any(|a| *a == "-p" || *a == "-pv" || *a == "-vp");
        let dirs: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        for dir in dirs {
            if create_parents {
                std::fs::create_dir_all(dir).map_err(|e| format!("mkdir: {}: {}", dir, e))?;
            } else {
                std::fs::create_dir(dir).map_err(|e| format!("mkdir: {}: {}", dir, e))?;
            }
        }
        Ok(())
    }

    fn cp(args: &[&str]) -> Result<(), String> {
        let recursive = args
            .iter()
            .any(|a| *a == "-r" || *a == "-R" || *a == "-rf" || *a == "-Rf");
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        if files.len() < 2 {
            return Err("cp: missing operand".to_string());
        }

        let (sources, dest) = (&files[..files.len() - 1], files.last().unwrap());
        let dest_path = Path::new(dest);

        for src in sources {
            let src_path = Path::new(src);
            if recursive && src_path.is_dir() {
                Self::copy_dir_all(src_path, dest_path)?;
            } else {
                let dest_file = if dest_path.is_dir() {
                    dest_path.join(src_path.file_name().unwrap())
                } else {
                    dest_path.to_path_buf()
                };
                std::fs::copy(src, &dest_file).map_err(|e| format!("cp: {}: {}", src, e))?;
            }
        }
        Ok(())
    }

    fn copy_dir_all(src: &Path, dest: &Path) -> Result<(), String> {
        let dest = if dest.is_dir() {
            dest.join(src.file_name().unwrap())
        } else {
            dest.to_path_buf()
        };
        std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;

        for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let ty = entry.file_type().map_err(|e| e.to_string())?;

            if ty.is_dir() {
                Self::copy_dir_all(&entry.path(), &dest)?;
            } else {
                std::fs::copy(entry.path(), dest.join(entry.file_name()))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn mv(args: &[&str]) -> Result<(), String> {
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        if files.len() < 2 {
            return Err("mv: missing operand".to_string());
        }

        let (sources, dest) = (&files[..files.len() - 1], files.last().unwrap());

        for src in sources {
            std::fs::rename(src, dest).map_err(|e| format!("mv: {}: {}", src, e))?;
        }
        Ok(())
    }

    fn rm(args: &[&str]) -> Result<(), String> {
        let recursive = args
            .iter()
            .any(|a| *a == "-r" || *a == "-R" || *a == "-rf" || *a == "-Rf" || *a == "-fr");
        let force = args
            .iter()
            .any(|a| *a == "-f" || *a == "-rf" || *a == "-Rf" || *a == "-fr");
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        for file in files {
            let path = Path::new(file);
            if path.is_dir() {
                if recursive {
                    std::fs::remove_dir_all(path)
                        .or_else(|e| if force { Ok(()) } else { Err(e) })
                        .map_err(|e| format!("rm: {}: {}", file, e))?;
                } else if force {
                    std::fs::remove_dir(path).ok();
                } else {
                    return Err(format!("rm: cannot remove '{}': Is a directory", file));
                }
            } else {
                std::fs::remove_file(path)
                    .or_else(|e| if force { Ok(()) } else { Err(e) })
                    .map_err(|e| format!("rm: {}: {}", file, e))?;
            }
        }
        Ok(())
    }

    fn ln(args: &[&str]) -> Result<(), String> {
        let symbolic = args
            .iter()
            .any(|a| *a == "-s" || *a == "-sf" || *a == "-sv");
        let force = args
            .iter()
            .any(|a| *a == "-f" || *a == "-sf" || *a == "-fv");
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        if files.len() < 2 {
            return Err("ln: missing operand".to_string());
        }

        let (target, link) = (files[0], files[1]);

        if force {
            let _ = std::fs::remove_file(link);
        }

        if symbolic {
            std::os::unix::fs::symlink(target, link).map_err(|e| format!("ln: {}", e))?;
        } else {
            std::fs::hard_link(target, link).map_err(|e| format!("ln: {}", e))?;
        }
        Ok(())
    }

    fn chmod(args: &[&str]) -> Result<(), String> {
        let recursive = args.iter().any(|a| *a == "-R");
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        if files.len() < 2 {
            return Err("chmod: missing operand".to_string());
        }

        let mode = files[0];
        let mode_int = u32::from_str_radix(mode.trim_start_matches('0'), 8)
            .map_err(|_| format!("chmod: invalid mode: {}", mode))?;

        for file in &files[1..] {
            let path = Path::new(file);
            if recursive && path.is_dir() {
                Self::chmod_recursive(path, mode_int)?;
            } else {
                std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode_int))
                    .map_err(|e| format!("chmod: {}: {}", file, e))?;
            }
        }
        Ok(())
    }

    fn chmod_recursive(path: &Path, mode: u32) -> Result<(), String> {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
            .map_err(|e| e.to_string())?;

        if path.is_dir() {
            for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                Self::chmod_recursive(&entry.path(), mode)?;
            }
        }
        Ok(())
    }

    fn chown(args: &[&str]) -> Result<(), String> {
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        if files.len() < 2 {
            return Err("chown: missing operand".to_string());
        }

        Self::sh(&format!("chown {} {}", files[0], files[1..].join(" ")))
    }

    fn cat(args: &[&str]) -> Result<(), String> {
        for file in args.iter().filter(|a| !a.starts_with('-')) {
            let content =
                std::fs::read_to_string(file).map_err(|e| format!("cat: {}: {}", file, e))?;
            print!("{}", content);
        }
        Ok(())
    }

    fn echo(args: &[&str]) -> Result<(), String> {
        let interpret_escapes = args.iter().any(|a| *a == "-e");
        let no_newline = args.iter().any(|a| *a == "-n");
        let text: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();
        let output = text.join(" ");

        let output = if interpret_escapes {
            output
                .replace("\\n", "\n")
                .replace("\\t", "\t")
                .replace("\\r", "\r")
                .replace("\\\\", "\\")
        } else {
            output
        };

        if no_newline {
            print!("{}", output);
        } else {
            println!("{}", output);
        }
        Ok(())
    }

    fn touch(args: &[&str]) -> Result<(), String> {
        for file in args.iter().filter(|a| !a.starts_with('-')) {
            let path = Path::new(file);
            if path.exists() {
                let now = std::time::SystemTime::now();
                let file_time = filetime::FileTime::from_system_time(now);
                filetime::set_file_times(file, file_time, file_time)
                    .map_err(|e| format!("touch: {}: {}", file, e))?;
            } else {
                std::fs::File::create(file).map_err(|e| format!("touch: {}: {}", file, e))?;
            }
        }
        Ok(())
    }

    fn export(args: &[&str]) -> Result<(), String> {
        for arg in args {
            if let Some((key, value)) = arg.split_once('=') {
                std::env::set_var(key, value);
            }
        }
        Ok(())
    }

    fn sed(args: &[&str]) -> Result<(), String> {
        let in_place = args.iter().any(|a| *a == "-i");
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-') && !a.starts_with('s'))
            .copied()
            .collect();
        let script = args
            .iter()
            .find(|a| a.starts_with('s'))
            .ok_or("sed: missing script")?;

        for file in files {
            let content =
                std::fs::read_to_string(file).map_err(|e| format!("sed: {}: {}", file, e))?;
            let result = Self::apply_sed(&content, script)?;

            if in_place {
                std::fs::write(file, result).map_err(|e| e.to_string())?;
            } else {
                print!("{}", result);
            }
        }
        Ok(())
    }

    fn apply_sed(content: &str, script: &str) -> Result<String, String> {
        if !script.starts_with('s') {
            return Err(format!("sed: unsupported script: {}", script));
        }

        let delim = script.chars().nth(1).unwrap_or('/');
        let parts: Vec<&str> = script[2..].split(delim).collect();

        if parts.len() < 2 {
            return Err(format!("sed: invalid script: {}", script));
        }

        let pattern = parts[0];
        let replacement = parts[1];
        let flags = parts.get(2).unwrap_or(&"");

        let re = regex::Regex::new(pattern).map_err(|e| format!("sed: {}", e))?;
        let global = flags.contains('g');

        if global {
            Ok(re.replace_all(content, replacement).to_string())
        } else {
            Ok(re.replace(content, replacement).to_string())
        }
    }

    fn grep(args: &[&str]) -> Result<(), String> {
        let files: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();

        if files.is_empty() {
            return Err("grep: missing pattern".to_string());
        }

        let pattern = files[0];
        let re = regex::Regex::new(pattern).map_err(|e| format!("grep: {}", e))?;

        for file in &files[1..] {
            let content =
                std::fs::read_to_string(file).map_err(|e| format!("grep: {}: {}", file, e))?;
            for line in content.lines() {
                if re.is_match(line) {
                    println!("{}", line);
                }
            }
        }
        Ok(())
    }

    fn find(args: &[&str]) -> Result<(), String> {
        let mut paths = vec![Path::new(".")];
        let mut name_pattern: Option<String> = None;
        let mut exec_cmd: Option<Vec<String>> = None;
        let mut delete = false;

        let mut i = 0;
        while i < args.len() {
            match args[i] {
                "-name" => {
                    name_pattern = Some(args[i + 1].to_string());
                    i += 2;
                }
                "-delete" => {
                    delete = true;
                    i += 1;
                }
                "-exec" => {
                    let mut cmd_parts = Vec::new();
                    i += 1;
                    while i < args.len() && args[i] != ";" && args[i] != "\\;" {
                        cmd_parts.push(args[i].to_string());
                        i += 1;
                    }
                    exec_cmd = Some(cmd_parts);
                    i += 1;
                }
                p if !p.starts_with('-') => {
                    paths = vec![Path::new(p)];
                    i += 1;
                }
                _ => i += 1,
            }
        }

        for path in paths {
            Self::find_recursive(path, &name_pattern, delete, &exec_cmd)?;
        }
        Ok(())
    }

    fn find_recursive(
        path: &Path,
        pattern: &Option<String>,
        delete: bool,
        exec_cmd: &Option<Vec<String>>,
    ) -> Result<(), String> {
        let entries: Vec<_> = std::fs::read_dir(path)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .collect();

        for entry in entries {
            let entry_path = entry.path();
            let matches = if let Some(ref p) = pattern {
                let re = regex::Regex::new(&p.replace("*", ".*").replace("?", ".")).unwrap();
                entry_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| re.is_match(n))
                    .unwrap_or(false)
            } else {
                true
            };

            if matches {
                if delete {
                    if entry_path.is_dir() {
                        std::fs::remove_dir_all(&entry_path).map_err(|e| e.to_string())?;
                    } else {
                        std::fs::remove_file(&entry_path).map_err(|e| e.to_string())?;
                    }
                } else if let Some(ref cmd) = exec_cmd {
                    let cmd_str = cmd
                        .join(" ")
                        .replace("{}", entry_path.to_str().unwrap_or(""));
                    Self::sh(&cmd_str)?;
                } else {
                    println!("{}", entry_path.display());
                }
            }

            if entry_path.is_dir() {
                Self::find_recursive(&entry_path, pattern, delete, exec_cmd)?;
            }
        }
        Ok(())
    }

    fn patch(args: &[&str]) -> Result<(), String> {
        let strip = args
            .iter()
            .find(|a| a.starts_with("-p"))
            .and_then(|a| a[2..].parse::<usize>().ok())
            .unwrap_or(0);

        let patch_file = args
            .iter()
            .find(|a| a.ends_with(".patch") || a.ends_with(".diff"))
            .ok_or("patch: missing patch file")?;

        let _patch_content = std::fs::read_to_string(patch_file)
            .map_err(|e| format!("patch: {}: {}", patch_file, e))?;

        Self::sh(&format!("patch -p{}", strip))
    }

    fn tar(args: &[&str]) -> Result<(), String> {
        let extract = args.iter().any(|a| *a == "-x" || a.starts_with("-x"));
        let create = args.iter().any(|a| *a == "-c" || a.starts_with("-c"));
        let gzip = args.iter().any(|a| *a == "-z" || a.contains('z'));
        let bzip2 = args.iter().any(|a| *a == "-j" || a.contains('j'));
        let xz = args.iter().any(|a| *a == "-J" || a.contains('J'));
        let zstd = args.iter().any(|a| *a == "--zstd");

        let file_idx = args.iter().position(|a| *a == "-f");
        let file = file_idx
            .and_then(|i| args.get(i + 1).copied())
            .or_else(|| args.iter().find(|a| a.starts_with("-f")).map(|s| &s[2..]));

        let dir_idx = args.iter().position(|a| *a == "-C");
        let directory = dir_idx.and_then(|i| args.get(i + 1).copied());

        let targets: Vec<&str> = args
            .iter()
            .filter(|a| {
                !a.starts_with('-')
                    && **a != "-f"
                    && **a != "-C"
                    && Some(**a) != file
                    && Some(**a) != directory
            })
            .copied()
            .collect();

        if extract {
            let file = file.ok_or("tar: missing archive file")?;
            let dest = directory.unwrap_or(".");
            Self::extract_archive(file, dest, gzip, bzip2, xz, zstd)
        } else if create {
            let file = file.ok_or("tar: missing archive file")?;
            let src = directory.unwrap_or(".");
            let target = targets.first().copied().unwrap_or(".");
            Self::create_archive(file, src, target, gzip, bzip2, xz, zstd)
        } else {
            Err("tar: missing operation".to_string())
        }
    }

    fn extract_archive(
        file: &str,
        dest: &str,
        gzip: bool,
        bzip2: bool,
        xz: bool,
        zstd: bool,
    ) -> Result<(), String> {
        std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        let f = std::fs::File::open(file).map_err(|e| format!("tar: {}: {}", file, e))?;

        let result = if gzip {
            tar::Archive::new(flate2::read::GzDecoder::new(f)).unpack(dest)
        } else if bzip2 {
            tar::Archive::new(bzip2::read::BzDecoder::new(f)).unpack(dest)
        } else if xz {
            tar::Archive::new(xz2::read::XzDecoder::new(f)).unpack(dest)
        } else if zstd {
            tar::Archive::new(zstd::stream::read::Decoder::new(f).map_err(|e| e.to_string())?)
                .unpack(dest)
        } else {
            tar::Archive::new(f).unpack(dest)
        };

        result.map_err(|e| format!("tar: {}", e))
    }

    fn create_archive(
        file: &str,
        src: &str,
        target: &str,
        gzip: bool,
        _bzip2: bool,
        xz: bool,
        zstd: bool,
    ) -> Result<(), String> {
        let f = std::fs::File::create(file).map_err(|e| format!("tar: {}: {}", file, e))?;
        let src_path = Path::new(src).join(target);

        if gzip {
            let mut ar = tar::Builder::new(flate2::write::GzEncoder::new(
                f,
                flate2::Compression::default(),
            ));
            ar.append_dir_all(".", &src_path)
                .map_err(|e| e.to_string())?;
            ar.finish().map_err(|e| e.to_string())
        } else if xz {
            let mut ar = tar::Builder::new(xz2::write::XzEncoder::new(f, 6));
            ar.append_dir_all(".", &src_path)
                .map_err(|e| e.to_string())?;
            ar.finish().map_err(|e| e.to_string())
        } else if zstd {
            let mut ar = tar::Builder::new(
                zstd::stream::write::Encoder::new(f, 0)
                    .map_err(|e| e.to_string())?
                    .auto_finish(),
            );
            ar.append_dir_all(".", &src_path)
                .map_err(|e| e.to_string())?;
            ar.finish().map_err(|e| e.to_string())
        } else {
            let mut ar = tar::Builder::new(f);
            ar.append_dir_all(".", &src_path)
                .map_err(|e| e.to_string())?;
            ar.finish().map_err(|e| e.to_string())
        }
    }

    fn make(args: &[&str]) -> Result<(), String> {
        let jobs = std::env::var("JOBS").unwrap_or_else(|_| num_cpus::get().to_string());
        let mut cmd = Command::new("make");
        cmd.args(["-j", &jobs]);

        for arg in args {
            if arg.starts_with("-j") {
                continue;
            }
            cmd.arg(arg);
        }

        let status = cmd.status().map_err(|e| format!("make: {}", e))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("make: failed with status {}", status))
        }
    }

    fn sh(command: &str) -> Result<(), String> {
        let status = Command::new("sh")
            .arg("-c")
            .arg(command)
            .status()
            .map_err(|e| format!("sh: {}", e))?;

        if status.success() {
            Ok(())
        } else {
            Err(format!("command failed: {}", command))
        }
    }
}
