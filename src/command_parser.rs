use crate::parser::ParsedCommand;
use regex::Regex;

pub struct CommandParser;

#[allow(dead_code)]
impl CommandParser {
    pub fn new() -> Self {
        Self
    }

    pub fn parse(&self, command_text: &str) -> Vec<ParsedCommand> {
        let normalized = Self::normalize_multiline_command(command_text);

        normalized
            .split('\n')
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .map(|line| {
                let parts: Vec<&str> = line.split_whitespace().collect();
                let cmd = parts.first().unwrap_or(&"").to_string();
                let args: Vec<String> = parts[1..].iter().map(|s| s.to_string()).collect();
                let options: Vec<String> = args
                    .iter()
                    .filter(|a| a.starts_with('-'))
                    .cloned()
                    .collect();

                ParsedCommand {
                    original: line.to_string(),
                    cmd: cmd.clone(),
                    args,
                    options,
                    cmd_type: Self::detect_type(&cmd),
                    multiline: command_text.contains('\\'),
                }
            })
            .collect()
    }

    pub fn generate(&self, parsed: &ParsedCommand) -> String {
        match parsed.cmd_type.as_str() {
            "mkdir" => Self::handle_mkdir(parsed),
            "cd" => Self::handle_cd(parsed),
            "configure" => Self::handle_configure(parsed),
            "make" => Self::handle_make(parsed),
            "tar" => Self::handle_tar(parsed),
            "cp" => Self::handle_cp(parsed),
            "rm" => Self::handle_rm(parsed),
            "chown" => Self::handle_chown(parsed),
            "export" => Self::handle_export(parsed),
            _ => Self::handle_generic(parsed),
        }
    }

    fn detect_type(cmd: &str) -> String {
        match cmd {
            "mkdir" => "mkdir".to_string(),
            "cd" => "cd".to_string(),
            "make" => "make".to_string(),
            "tar" => "tar".to_string(),
            "cp" => "cp".to_string(),
            "rm" => "rm".to_string(),
            "chown" => "chown".to_string(),
            s if s.starts_with("export") => "export".to_string(),
            s if s.contains("configure") => "configure".to_string(),
            _ => "generic".to_string(),
        }
    }

    fn normalize_multiline_command(command_text: &str) -> String {
        let mut result = String::new();
        let mut current = String::new();

        for line in command_text.lines() {
            let trimmed = line.trim();
            if trimmed.ends_with('\\') {
                current.push_str(&trimmed[..trimmed.len() - 1]);
                current.push(' ');
            } else {
                current.push_str(trimmed);
                if !current.trim().is_empty() {
                    result.push_str(&current.trim());
                    result.push('\n');
                }
                current.clear();
            }
        }

        if !current.trim().is_empty() {
            result.push_str(&current.trim());
        }

        result
    }

    fn safe_name(s: &str) -> String {
        s.chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect()
    }

    fn handle_mkdir(parsed: &ParsedCommand) -> String {
        let dirs: Vec<&str> = parsed
            .args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .map(|s| s.as_str())
            .collect();
        let verbose = parsed.options.contains(&"-v".to_string());
        let dirs_json = serde_json::to_string(&dirs).unwrap_or_default();

        format!(
            r#"async function mkdir_{}() {{
    const dirs = {dirs_json};
    for (const dir of dirs) {{
        await fs.mkdir(dir, {{ recursive: true }});
        {verbose_stmt}
    }}
}}"#,
            Self::safe_name(&dirs.join("_")),
            dirs_json = dirs_json,
            verbose_stmt = if verbose {
                "console.log(`Created: ${{dir}}`);"
            } else {
                ""
            }
        )
    }

    fn handle_cd(parsed: &ParsedCommand) -> String {
        let target = parsed.args.first().map(|s| s.as_str()).unwrap_or(".");

        format!(
            r#"async function cd_{}() {{
    process.chdir('{target}');
}}"#,
            Self::safe_name(target),
            target = target
        )
    }

    fn handle_configure(parsed: &ParsedCommand) -> String {
        let opts_json = serde_json::to_string(&parsed.options).unwrap_or_default();

        format!(
            r#"async function configure() {{
    const {{ exec }} = await import('child_process');
    const {{ promisify }} = await import('util');
    const execAsync = promisify(exec);
    const opts = {opts_json};
    const {{ stdout, stderr }} = await execAsync(`../configure ${{opts.join(' ')}}`);
    console.log(stdout || stderr);
}}"#,
            opts_json = opts_json
        )
    }

    fn handle_make(parsed: &ParsedCommand) -> String {
        let target = parsed.args.first().map(|s| s.as_str()).unwrap_or("");

        format!(
            r#"async function make_{}() {{
    const {{ exec }} = await import('child_process');
    const {{ promisify }} = await import('util');
    const execAsync = promisify(exec);
    const cmd = 'make{target}';
    const {{ stdout, stderr }} = await execAsync(cmd);
    console.log(stdout || stderr);
}}"#,
            Self::safe_name(target),
            target = if target.is_empty() {
                "".to_string()
            } else {
                format!(" {}", target)
            }
        )
    }

    fn handle_tar(parsed: &ParsedCommand) -> String {
        let flags = parsed.args.get(0).map(|s| s.as_str()).unwrap_or("");
        let file = parsed.args.get(1).map(|s| s.as_str()).unwrap_or("");

        format!(
            r#"async function tar_{}() {{
    const {{ exec }} = await import('child_process');
    const {{ promisify }} = await import('util');
    const execAsync = promisify(exec);
    const {{ stdout, stderr }} = await execAsync('tar {flags} {file}');
    console.log(stdout || stderr);
}}"#,
            Self::safe_name(file),
            flags = flags,
            file = file
        )
    }

    fn handle_cp(parsed: &ParsedCommand) -> String {
        let src = parsed.args.get(0).map(|s| s.as_str()).unwrap_or("");
        let dest = parsed.args.get(1).map(|s| s.as_str()).unwrap_or("file");

        format!(
            r#"async function cp_{}() {{
    const {{ copyFile }} = await import('fs/promises');
    await copyFile('{src}', '{dest}');
}}"#,
            Self::safe_name(dest),
            src = src,
            dest = dest
        )
    }

    fn handle_rm(parsed: &ParsedCommand) -> String {
        let recursive = parsed.options.contains(&"-rf".to_string())
            || parsed.options.contains(&"-r".to_string());
        let force = parsed.options.contains(&"-f".to_string());
        let target = parsed.args.join(" ");

        format!(
            r#"async function rm_{}() {{
    const {{ rm }} = await import('fs/promises');
    await rm('{target}', {{ recursive: {recursive}, force: {force} }});
}}"#,
            Self::safe_name(&target),
            target = target,
            recursive = recursive,
            force = force
        )
    }

    fn handle_chown(parsed: &ParsedCommand) -> String {
        let owner = parsed.args.get(0).map(|s| s.as_str()).unwrap_or("");
        let target = parsed.args.get(1).map(|s| s.as_str()).unwrap_or("");

        format!(
            r#"async function chown_{}() {{
    const {{ exec }} = await import('child_process');
    const {{ promisify }} = await import('util');
    const execAsync = promisify(exec);
    await execAsync('chown {owner} {target}');
}}"#,
            Self::safe_name(target),
            owner = owner,
            target = target
        )
    }

    fn handle_export(parsed: &ParsedCommand) -> String {
        let re = Regex::new(r"export\s+(.+?)=(.+)").unwrap();

        if let Some(caps) = re.captures(&parsed.original) {
            let key = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            let value = caps.get(2).map(|m| m.as_str().trim()).unwrap_or("");

            return format!(
                r#"function set_{}() {{
    process.env['{key}'] = '{value}';
}}"#,
                Self::safe_name(key),
                key = key,
                value = value
            );
        }

        Self::handle_generic(parsed)
    }

    fn handle_generic(parsed: &ParsedCommand) -> String {
        let original_json = serde_json::to_string(&parsed.original).unwrap_or_default();

        format!(
            r#"async function {}_exec() {{
    const {{ exec }} = await import('child_process');
    const {{ promisify }} = await import('util');
    const execAsync = promisify(exec);
    const {{ stdout, stderr }} = await execAsync({original_json});
    console.log(stdout || stderr);
}}"#,
            Self::safe_name(&parsed.cmd),
            original_json = original_json
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_parser_new() {
        let parser = CommandParser::new();
        let result = parser.parse("echo hello");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].cmd, "echo");
        assert_eq!(result[0].args, vec!["hello"]);
    }

    #[test]
    fn test_parse_simple_command() {
        let parser = CommandParser::new();
        let result = parser.parse("ls -la /home");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].original, "ls -la /home");
        assert_eq!(result[0].cmd, "ls");
        assert_eq!(result[0].args, vec!["-la", "/home"]);
        assert_eq!(result[0].options, vec!["-la"]);
    }

    #[test]
    fn test_parse_multiple_commands() {
        let parser = CommandParser::new();
        let result = parser.parse("mkdir -p build\ncd build");

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].cmd, "mkdir");
        assert_eq!(result[1].cmd, "cd");
    }

    #[test]
    fn test_parse_multiline_command() {
        let parser = CommandParser::new();
        let result = parser.parse("echo hello \\\n  world");

        assert_eq!(result.len(), 1);
        assert!(result[0].multiline);
        assert!(result[0].original.contains("hello"));
        assert!(result[0].original.contains("world"));
    }

    #[test]
    fn test_parse_empty_lines() {
        let parser = CommandParser::new();
        let result = parser.parse("ls\n\n\ncd ..");

        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_parse_whitespace_trimming() {
        let parser = CommandParser::new();
        let result = parser.parse("   ls   -la   ");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].cmd, "ls");
    }

    #[test]
    fn test_detect_type_mkdir() {
        let parser = CommandParser::new();
        let result = parser.parse("mkdir -p test");
        assert_eq!(result[0].cmd_type, "mkdir");
    }

    #[test]
    fn test_detect_type_cd() {
        let parser = CommandParser::new();
        let result = parser.parse("cd /home");
        assert_eq!(result[0].cmd_type, "cd");
    }

    #[test]
    fn test_detect_type_make() {
        let parser = CommandParser::new();
        let result = parser.parse("make -j4");
        assert_eq!(result[0].cmd_type, "make");
    }

    #[test]
    fn test_detect_type_configure() {
        let parser = CommandParser::new();
        let result = parser.parse("./configure --prefix=/usr");
        assert_eq!(result[0].cmd_type, "configure");
    }

    #[test]
    fn test_detect_type_export() {
        let parser = CommandParser::new();
        let result = parser.parse("export PATH=/usr/bin");
        assert_eq!(result[0].cmd_type, "export");
    }

    #[test]
    fn test_detect_type_generic() {
        let parser = CommandParser::new();
        let result = parser.parse("somecommand arg1 arg2");
        assert_eq!(result[0].cmd_type, "generic");
    }

    #[test]
    fn test_generate_mkdir() {
        let parser = CommandParser::new();
        let parsed = parser.parse("mkdir -p test")[0].clone();
        let generated = parser.generate(&parsed);

        assert!(generated.contains("mkdir"));
        assert!(generated.contains("test"));
    }

    #[test]
    fn test_generate_cd() {
        let parser = CommandParser::new();
        let parsed = parser.parse("cd build")[0].clone();
        let generated = parser.generate(&parsed);

        assert!(generated.contains("chdir"));
        assert!(generated.contains("build"));
    }

    #[test]
    fn test_safe_name() {
        assert_eq!(CommandParser::safe_name("test-dir"), "test_dir");
        assert_eq!(CommandParser::safe_name("test.dir"), "test_dir");
        assert_eq!(CommandParser::safe_name("test123"), "test123");
    }
}
