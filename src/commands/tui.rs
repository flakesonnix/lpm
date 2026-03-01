use crate::useflags::{UseConfig, UseFlagState};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Gauge, List, ListItem, ListState, Paragraph, Tabs},
    Frame, Terminal,
};
use std::io;
use std::path::PathBuf;

// Common BLFS packages organized by category
const BLFS_PACKAGES: &[&str] = &[
    // xsoft - Graphical Web Browsers & Office
    "xsoft/firefox",
    "xsoft/chromium",
    "xsoft/thunderbird",
    "xsoft/libreoffice",
    "xsoft/abiword",
    "xsoft/gnumeric",
    "xsoft/inkscape",
    "xsoft/gimp",
    "xsoft/vlc",
    "xsoft/xdg-utils",
    // general - General utilities
    "general/cmake",
    "general/curl",
    "general/wget",
    "general/git",
    "general/subversion",
    "general/llvm",
    "general/clang",
    "general/rust",
    "general/python-modules",
    "general/python3",
    "general/perl-modules",
    "general/perl",
    "general/nodejs",
    "general/ruby",
    "general/go",
    "general/vala",
    "general/libxml2",
    "general/libxslt",
    "general/libarchive",
    "general/openssl",
    "general/glib2",
    "general/dbus",
    "general/icu",
    "general/boost",
    "general/qt6",
    "general/qt5",
    "general/gtk3",
    "general/gtk4",
    "general/cairo",
    "general/pango",
    "general/fontconfig",
    "general/freetype2",
    "general/harfbuzz",
    "general/libjpeg",
    "general/libpng",
    "general/libtiff",
    "general/giflib",
    "general/nasm",
    "general/yasm",
    "general/cbindgen",
    "general/which",
    "general/libuv",
    "general/libevent",
    "general/libpsl",
    "general/libssh2",
    "general/libwebp",
    "general/speex",
    "general/flac",
    "general/libvorbis",
    "general/opus",
    // multimedia - Multimedia libraries
    "multimedia/alsa-lib",
    "multimedia/pulseaudio",
    "multimedia/pipewire",
    "multimedia/ffmpeg",
    "multimedia/gstreamer10",
    "multimedia/gst10-plugins-base",
    "multimedia/gst10-plugins-good",
    "multimedia/gst10-plugins-bad",
    "multimedia/libvpx",
    "multimedia/libaom",
    "multimedia/dav1d",
    "multimedia/x264",
    "multimedia/x265",
    "multimedia/lame",
    "multimedia/libsndfile",
    // postlfs - Post LFS packages
    "postlfs/nss",
    "postlfs/nspr",
    "postlfs/openssl",
    "postlfs/gnutls",
    "postlfs/linux-pam",
    "postlfs/shadow",
    "postlfs/polkit",
    "postlfs/elogind",
    "postlfs/make-ca",
    "postlfs/p11-kit",
    // basicnet - Basic networking
    "basicnet/curl",
    "basicnet/wget",
    "basicnet/openssh",
    "basicnet/rsync",
    "basicnet/libevent",
    "basicnet/nghttp2",
    "basicnet/c-ares",
    // x - X Window System
    "x/gtk3",
    "x/gtk4",
    "x/libnotify",
    "x/startup-notification",
    "x/mesa",
    "x/xorg-server",
    "x/x7lib",
    "x/xkeyboard-config",
    // pst - Printing, scanning, typesetting
    "pst/cups",
    "pst/docbook",
    "pst/docbook-xsl",
    "pst/xmlto",
    // gnome - GNOME packages
    "gnome/libsecret",
    "gnome/gsettings-desktop-schemas",
    // server - Server software
    "server/apache",
    "server/openssh",
    "server/openldap",
    "server/postgresql",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tab {
    Main,
    UseFlags,
    Resolve,
    Build,
    Config,
}

#[derive(Debug)]
#[allow(dead_code)]
enum AppState {
    Running,
    ShouldQuit,
    Resolving(String),
    Building,
}

pub struct App {
    current_tab: Tab,
    state: AppState,

    // Main menu
    menu_items: Vec<&'static str>,
    menu_state: ListState,

    // USE flags
    use_config: UseConfig,
    use_config_path: PathBuf,
    use_flags: Vec<(String, UseFlagState)>,
    use_flags_state: ListState,
    use_flags_search: String,
    use_flags_search_active: bool,

    // Resolve
    resolve_url: String,
    resolve_input_active: bool,
    resolve_optional: bool,
    resolve_results: Vec<String>,

    // Autocomplete
    autocomplete_suggestions: Vec<String>,
    autocomplete_selected: Option<usize>,
    autocomplete_active: bool,

    // Build
    build_progress: u16,
    build_current: String,
    build_total: usize,
    build_current_idx: usize,

    // Messages
    message: Option<String>,
    message_type: MessageType,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum MessageType {
    Info,
    Success,
    Error,
}

impl App {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        let config_path = PathBuf::from(format!("{}/.config/lpm/lpm.conf", home));

        // Ensure config exists
        if let Some(parent) = config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let use_config = UseConfig::from_file(&config_path).unwrap_or_else(|_| {
            let config = UseConfig::new();
            let _ = config.save_to_file(&config_path);
            config
        });

        let flags = use_config.list_flags();

        let mut menu_state = ListState::default();
        menu_state.select(Some(0));

        let mut use_flags_state = ListState::default();
        use_flags_state.select(Some(0));

        Ok(Self {
            current_tab: Tab::Main,
            state: AppState::Running,
            menu_items: vec![
                "📦  Resolve Package Dependencies",
                "🔨  Build Packages",
                "⚙️   Configure USE Flags",
                "📋  View Configuration",
                "🔍  Check System Dependencies",
                "❌  Exit",
            ],
            menu_state,
            use_config,
            use_config_path: config_path,
            use_flags: flags,
            use_flags_state,
            use_flags_search: String::new(),
            use_flags_search_active: false,
            resolve_url: String::new(),
            resolve_input_active: false,
            resolve_optional: false,
            resolve_results: Vec::new(),
            autocomplete_suggestions: Vec::new(),
            autocomplete_selected: None,
            autocomplete_active: false,
            build_progress: 0,
            build_current: String::new(),
            build_total: 0,
            build_current_idx: 0,
            message: None,
            message_type: MessageType::Info,
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let res = self.run_app(&mut terminal);

        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        terminal.show_cursor()?;

        if let Err(err) = res {
            println!("{:?}", err)
        }

        Ok(())
    }

    fn run_app(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        loop {
            terminal.draw(|f| self.ui(f))?;

            if let Event::Key(key) = event::read()? {
                if self.handle_input(key.code, key.modifiers) {
                    return Ok(());
                }
            }
        }
    }

    fn handle_input(&mut self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        // Global keys
        if key == KeyCode::Char('q') && modifiers.contains(KeyModifiers::NONE) {
            return true;
        }

        // Tab navigation
        if key == KeyCode::Tab {
            self.next_tab();
            return false;
        }

        if key == KeyCode::BackTab {
            self.prev_tab();
            return false;
        }

        // Handle tab-specific input
        match self.current_tab {
            Tab::Main => self.handle_main_input(key),
            Tab::UseFlags => self.handle_useflags_input(key),
            Tab::Resolve => self.handle_resolve_input(key),
            Tab::Build => self.handle_build_input(key),
            Tab::Config => self.handle_config_input(key),
        }

        false
    }

    fn next_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Main => Tab::UseFlags,
            Tab::UseFlags => Tab::Resolve,
            Tab::Resolve => Tab::Build,
            Tab::Build => Tab::Config,
            Tab::Config => Tab::Main,
        };
    }

    fn prev_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Main => Tab::Config,
            Tab::UseFlags => Tab::Main,
            Tab::Resolve => Tab::UseFlags,
            Tab::Build => Tab::Resolve,
            Tab::Config => Tab::Build,
        };
    }

    fn handle_main_input(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('k') => {
                let i = self.menu_state.selected().unwrap_or(0);
                if i > 0 {
                    self.menu_state.select(Some(i - 1));
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let i = self.menu_state.selected().unwrap_or(0);
                if i < self.menu_items.len() - 1 {
                    self.menu_state.select(Some(i + 1));
                }
            }
            KeyCode::Enter => {
                self.execute_menu_item();
            }
            _ => {}
        }
    }

    fn execute_menu_item(&mut self) {
        match self.menu_state.selected().unwrap_or(0) {
            0 => self.current_tab = Tab::Resolve,
            1 => self.current_tab = Tab::Build,
            2 => self.current_tab = Tab::UseFlags,
            3 => self.current_tab = Tab::Config,
            4 => self.check_dependencies(),
            5 => self.state = AppState::ShouldQuit,
            _ => {}
        }
    }

    fn check_dependencies(&mut self) {
        // Already set message, will be shown in UI
        let tools = vec![
            ("curl", "Download utilities"),
            ("tar", "Archive extraction"),
            ("gcc", "C compiler"),
            ("make", "Build tool"),
        ];

        let mut missing = 0;
        for (tool, _) in tools {
            let found = std::process::Command::new("which")
                .arg(tool)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);

            if !found {
                missing += 1;
            }
        }

        if missing == 0 {
            self.set_message("All dependencies are installed!", MessageType::Success);
        } else {
            self.set_message(
                &format!("{} dependencies are missing", missing),
                MessageType::Error,
            );
        }
    }

    fn handle_useflags_input(&mut self, key: KeyCode) {
        if self.use_flags_search_active {
            match key {
                KeyCode::Esc => self.use_flags_search_active = false,
                KeyCode::Backspace => {
                    self.use_flags_search.pop();
                    self.filter_use_flags();
                }
                KeyCode::Char(c) => {
                    self.use_flags_search.push(c);
                    self.filter_use_flags();
                }
                _ => {}
            }
            return;
        }

        match key {
            KeyCode::Up | KeyCode::Char('k') => {
                let i = self.use_flags_state.selected().unwrap_or(0);
                if i > 0 {
                    self.use_flags_state.select(Some(i - 1));
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let i = self.use_flags_state.selected().unwrap_or(0);
                if i < self.use_flags.len() - 1 {
                    self.use_flags_state.select(Some(i + 1));
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.toggle_use_flag();
            }
            KeyCode::Char('/') => {
                self.use_flags_search_active = true;
                self.use_flags_search.clear();
            }
            _ => {}
        }
    }

    fn filter_use_flags(&mut self) {
        let all_flags = self.use_config.list_flags();
        if self.use_flags_search.is_empty() {
            self.use_flags = all_flags;
        } else {
            self.use_flags = all_flags
                .into_iter()
                .filter(|(flag, _)| flag.contains(&self.use_flags_search))
                .collect();
        }
        self.use_flags_state.select(Some(0));
    }

    fn toggle_use_flag(&mut self) {
        if let Some(i) = self.use_flags_state.selected() {
            if let Some((flag, state)) = self.use_flags.get(i).cloned() {
                let new_state = match state {
                    UseFlagState::On => UseFlagState::Off,
                    UseFlagState::Off => UseFlagState::On,
                };
                self.use_config.set_flag(&flag, new_state);
                if let Err(e) = self.use_config.save_to_file(&self.use_config_path) {
                    self.set_message(&format!("Failed to save: {}", e), MessageType::Error);
                } else {
                    self.use_flags[i].1 = new_state;
                    self.set_message(&format!("{}: {:?}", flag, new_state), MessageType::Success);
                }
            }
        }
    }

    fn handle_resolve_input(&mut self, key: KeyCode) {
        if self.resolve_input_active {
            match key {
                KeyCode::Esc => {
                    self.resolve_input_active = false;
                    self.autocomplete_active = false;
                    self.autocomplete_suggestions.clear();
                }
                KeyCode::Tab => {
                    // Accept current autocomplete suggestion
                    if self.autocomplete_active {
                        if let Some(idx) = self.autocomplete_selected {
                            if let Some(suggestion) = self.autocomplete_suggestions.get(idx) {
                                self.resolve_url = suggestion.to_string();
                                self.autocomplete_active = false;
                                self.autocomplete_suggestions.clear();
                            }
                        }
                    }
                }
                KeyCode::Down => {
                    // Navigate autocomplete suggestions
                    if self.autocomplete_active && !self.autocomplete_suggestions.is_empty() {
                        let next = self.autocomplete_selected.map_or(0, |i| {
                            if i < self.autocomplete_suggestions.len() - 1 {
                                i + 1
                            } else {
                                i
                            }
                        });
                        self.autocomplete_selected = Some(next);
                    }
                }
                KeyCode::Up => {
                    // Navigate autocomplete suggestions
                    if self.autocomplete_active && !self.autocomplete_suggestions.is_empty() {
                        let prev =
                            self.autocomplete_selected
                                .map_or(0, |i| if i > 0 { i - 1 } else { 0 });
                        self.autocomplete_selected = Some(prev);
                    }
                }
                KeyCode::Backspace => {
                    self.resolve_url.pop();
                    self.update_autocomplete();
                }
                KeyCode::Enter => {
                    // If autocomplete is active, accept the selection
                    if self.autocomplete_active && self.autocomplete_selected.is_some() {
                        if let Some(idx) = self.autocomplete_selected {
                            if let Some(suggestion) = self.autocomplete_suggestions.get(idx) {
                                self.resolve_url = suggestion.to_string();
                            }
                        }
                    }
                    self.resolve_input_active = false;
                    self.autocomplete_active = false;
                    self.autocomplete_suggestions.clear();
                    self.set_message("Resolution started...", MessageType::Info);
                }
                KeyCode::Char(c) => {
                    self.resolve_url.push(c);
                    self.update_autocomplete();
                }
                _ => {}
            }
            return;
        }

        match key {
            KeyCode::Char('i') | KeyCode::Enter => {
                self.resolve_input_active = true;
                self.update_autocomplete();
            }
            KeyCode::Char('o') => {
                self.resolve_optional = !self.resolve_optional;
            }
            _ => {}
        }
    }

    fn update_autocomplete(&mut self) {
        let input = self
            .resolve_url
            .trim_end_matches(".html")
            .trim_end_matches('/');

        if input.is_empty() {
            self.autocomplete_active = false;
            self.autocomplete_suggestions.clear();
            self.autocomplete_selected = None;
            return;
        }

        let input_lower = input.to_lowercase();

        self.autocomplete_suggestions = BLFS_PACKAGES
            .iter()
            .filter(|pkg| pkg.to_lowercase().contains(&input_lower))
            .take(10)
            .map(|s| s.to_string())
            .collect();

        self.autocomplete_active = !self.autocomplete_suggestions.is_empty();
        self.autocomplete_selected = if self.autocomplete_active {
            Some(0)
        } else {
            None
        };
    }

    fn handle_build_input(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('s') => {
                // Simulate build start
                self.build_progress = 0;
                self.build_total = 50;
                self.build_current_idx = 0;
                self.build_current = "Preparing...".to_string();
            }
            _ => {}
        }
    }

    fn handle_config_input(&mut self, key: KeyCode) {
        match key {
            KeyCode::Esc => self.current_tab = Tab::Main,
            _ => {}
        }
    }

    fn set_message(&mut self, msg: &str, msg_type: MessageType) {
        self.message = Some(msg.to_string());
        self.message_type = msg_type;
    }

    fn ui(&mut self, f: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(2)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(2),
                Constraint::Length(3),
            ])
            .split(f.area());

        // Tabs
        let titles: Vec<Line> = vec![
            Line::from("Main"),
            Line::from("USE Flags"),
            Line::from("Resolve"),
            Line::from("Build"),
            Line::from("Config"),
        ];

        let tabs = Tabs::new(titles)
            .block(Block::default().borders(Borders::ALL).title("LPM"))
            .select(self.current_tab as usize)
            .style(Style::default().fg(Color::Cyan))
            .highlight_style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            );

        f.render_widget(tabs, chunks[0]);

        // Main content
        match self.current_tab {
            Tab::Main => self.render_main(f, chunks[1]),
            Tab::UseFlags => self.render_useflags(f, chunks[1]),
            Tab::Resolve => self.render_resolve(f, chunks[1]),
            Tab::Build => self.render_build(f, chunks[1]),
            Tab::Config => self.render_config(f, chunks[1]),
        }

        // Status bar
        let status = self.render_status();
        f.render_widget(status, chunks[2]);

        // Message popup
        if let Some(ref msg) = self.message.clone() {
            self.render_message(f, &msg);
        }
    }

    fn render_main(&self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .menu_items
            .iter()
            .map(|i| ListItem::new(*i).style(Style::default()))
            .collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title("Menu"))
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("► ");

        f.render_stateful_widget(list, area, &mut self.menu_state.clone());
    }

    fn render_useflags(&self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(2)])
            .split(area);

        // Search bar
        let search_text = if self.use_flags_search_active {
            format!("Search: {}_", self.use_flags_search)
        } else {
            format!("Search: {} (press / to search)", self.use_flags_search)
        };

        let search = Paragraph::new(search_text)
            .block(Block::default().borders(Borders::ALL).title("Filter"));
        f.render_widget(search, chunks[0]);

        // Flags list
        let items: Vec<ListItem> = self
            .use_flags
            .iter()
            .map(|(flag, state)| {
                let status = match state {
                    UseFlagState::On => Span::styled(" [ON]  ", Style::default().fg(Color::Green)),
                    UseFlagState::Off => Span::styled(" [OFF] ", Style::default().fg(Color::Red)),
                };
                ListItem::new(Line::from(vec![Span::raw(flag), status]))
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("USE Flags (Space to toggle)"),
            )
            .highlight_style(Style::default().bg(Color::DarkGray));

        f.render_stateful_widget(list, chunks[1], &mut self.use_flags_state.clone());
    }

    fn render_resolve(&self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(8), Constraint::Min(2)])
            .split(area);

        // Input area
        let url_display = if self.resolve_input_active {
            format!("{}_", self.resolve_url)
        } else {
            if self.resolve_url.is_empty() {
                "Enter package (e.g., xsoft/firefox)".to_string()
            } else {
                self.resolve_url.clone()
            }
        };

        let input = Paragraph::new(url_display).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Package (i to edit, Tab to autocomplete)"),
        );
        f.render_widget(input, chunks[0]);

        // Autocomplete suggestions
        if self.autocomplete_active && !self.autocomplete_suggestions.is_empty() {
            let suggestions: Vec<ListItem> = self
                .autocomplete_suggestions
                .iter()
                .enumerate()
                .map(|(i, suggestion)| {
                    let style = if Some(i) == self.autocomplete_selected {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Gray)
                    };
                    ListItem::new(Line::from(Span::styled(suggestion, style)))
                })
                .collect();

            let suggestions_list = List::new(suggestions).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Suggestions (↑↓ navigate, Tab accept)"),
            );

            let suggestions_area = Rect::new(
                chunks[0].x,
                chunks[0].y + 3,
                chunks[0].width,
                std::cmp::min(self.autocomplete_suggestions.len() as u16 + 2, 5),
            );
            f.render_widget(suggestions_list, suggestions_area);
        }

        // Options
        let optional_text = format!(
            "Optional deps: {}",
            if self.resolve_optional { "ON" } else { "OFF" }
        );
        let options = Paragraph::new(format!(
            "{}\n(o) Toggle optional | (Enter) Resolve",
            optional_text
        ))
        .block(Block::default().borders(Borders::ALL));
        f.render_widget(
            options,
            Rect::new(chunks[0].x, chunks[0].y + 6, chunks[0].width, 2),
        );

        // Results
        let results: Vec<ListItem> = self
            .resolve_results
            .iter()
            .enumerate()
            .map(|(i, pkg)| ListItem::new(format!("{:3}. {}", i + 1, pkg)))
            .collect();

        let list =
            List::new(results).block(Block::default().borders(Borders::ALL).title("Dependencies"));
        f.render_widget(list, chunks[1]);
    }

    fn render_build(&self, f: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(5), Constraint::Min(2)])
            .split(area);

        // Progress
        let progress = Gauge::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Build Progress"),
            )
            .gauge_style(Style::default().fg(Color::Cyan))
            .percent(self.build_progress)
            .label(format!(
                "{}/{} - {}",
                self.build_current_idx, self.build_total, self.build_current
            ));
        f.render_widget(progress, chunks[0]);

        // Build info
        let info = Paragraph::new(vec![
            Line::from("Controls:"),
            Line::from("  (s) Start build"),
            Line::from("  (p) Pause"),
            Line::from("  (a) Abort"),
        ])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Build Controls"),
        );
        f.render_widget(info, chunks[1]);
    }

    fn render_config(&self, f: &mut Frame, area: Rect) {
        let config_path = self.use_config_path.to_string_lossy();
        let flags = self.use_config.list_flags();
        let enabled = flags.iter().filter(|(_, s)| *s == UseFlagState::On).count();

        let content = vec![
            Line::from(Span::styled(
                "Configuration",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(format!("Config file: {}", config_path)),
            Line::from(format!("Total flags: {}", flags.len())),
            Line::from(format!("Enabled:     {}", enabled)),
            Line::from(format!("Disabled:    {}", flags.len() - enabled)),
        ];

        let config =
            Paragraph::new(content).block(Block::default().borders(Borders::ALL).title("Config"));
        f.render_widget(config, area);
    }

    fn render_status(&self) -> Paragraph<'_> {
        let status = match self.current_tab {
            Tab::Main => "↑↓ Navigate | Enter Select | Tab Switch | q Quit",
            Tab::UseFlags => "↑↓ Navigate | Space Toggle | / Search | Tab Switch | q Quit",
            Tab::Resolve => "i Input | o Optional | Tab Switch | q Quit",
            Tab::Build => "s Start | p Pause | Tab Switch | q Quit",
            Tab::Config => "Esc Back | Tab Switch | q Quit",
        };

        Paragraph::new(status)
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL))
    }

    fn render_message(&mut self, f: &mut Frame, msg: &str) {
        let color = match self.message_type {
            MessageType::Info => Color::Blue,
            MessageType::Success => Color::Green,
            MessageType::Error => Color::Red,
        };

        let popup = Paragraph::new(msg)
            .style(Style::default().fg(Color::White).bg(color))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL));

        let area = Rect::new(
            f.area().width / 4,
            f.area().height / 2 - 3,
            f.area().width / 2,
            5,
        );

        f.render_widget(Clear, area);
        f.render_widget(popup, area);

        // Auto-clear message after a short time (in real app, use timer)
        self.message = None;
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()?;
    app.run()
}
