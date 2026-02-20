use ncurses::*;

pub fn run() {
    initscr();
    raw();
    keypad(stdscr(), true);
    noecho();
    curs_set(CURSOR_VISIBILITY::CURSOR_INVISIBLE);

    if has_colors() {
        start_color();
        init_pair(1, COLOR_CYAN, COLOR_BLACK);
        init_pair(2, COLOR_GREEN, COLOR_BLACK);
    }

    let options = vec![
        "Initialize Project",
        "Generate Packages",
        "Create Stage3",
        "Build Stage3",
        "Check Dependencies",
        "View Config",
        "Exit",
    ];

    let mut selected = 0;
    let mut should_exit = false;

    loop {
        clear();

        attron(A_BOLD() | COLOR_PAIR(1));
        mvprintw(1, 2, "==========================================");
        mvprintw(2, 2, "         LucyOS Setup Wizard");
        mvprintw(3, 2, "==========================================");
        attroff(A_BOLD() | COLOR_PAIR(1));

        for (i, option) in options.iter().enumerate() {
            let y = 6 + i as i32;
            if i == selected {
                attron(A_BOLD());
                mvprintw(y, 4, &format!("> {}", option));
                attroff(A_BOLD());
            } else {
                mvprintw(y, 4, &format!("  {}", option));
            }
        }

        mvprintw(15, 2, "Arrow keys: Navigate | Enter: Select | q: Exit");
        refresh();

        let ch = getch();
        match ch {
            KEY_UP => {
                if selected > 0 {
                    selected -= 1;
                }
            }
            KEY_DOWN => {
                if selected < options.len() - 1 {
                    selected += 1;
                }
            }
            10 => {
                endwin();
                handle_selection(selected);
                if selected == options.len() - 1 {
                    should_exit = true;
                } else {
                    println!("\nPress Enter to continue...");
                    let _ = std::io::stdin().read_line(&mut String::new());
                    initscr();
                    raw();
                    keypad(stdscr(), true);
                    noecho();
                    curs_set(CURSOR_VISIBILITY::CURSOR_INVISIBLE);
                }
            }
            113 => {
                should_exit = true;
            }
            _ => {}
        }

        if should_exit {
            break;
        }
    }

    endwin();
}

fn handle_selection(selected: usize) {
    match selected {
        0 => {
            println!("\nRunning initialization...\n");
            crate::commands::init::run(None);
        }
        1 => {
            println!("\nGenerating packages...\n");
            println!("  Use 'lucyos generate' to generate packages");
        }
        2 => {
            println!("\nCreating stage3 tarball...\n");
            println!("  Use 'lucyos stage3' to create stage3 tarball");
        }
        3 => {
            println!("\nBuilding stage3...\n");
            println!("  Use 'lucyos build' to build a Gentoo-style stage3");
        }
        4 => check_dependencies(),
        5 => view_config(),
        6 => println!("\nGoodbye!\n"),
        _ => {}
    }
}

fn check_dependencies() {
    println!("\nDependency check:");

    let dependencies = vec![
        ("curl", "Download utilities"),
        ("tar", "Archive extraction"),
        ("xz", "XZ compression"),
        ("gzip", "Gzip compression"),
        ("bzip2", "Bzip2 compression"),
        ("zstd", "Zstd compression"),
        ("unzip", "ZIP extraction"),
        ("patch", "Patch application"),
        ("make", "Build tool"),
        ("gcc", "C compiler"),
    ];

    for (tool, desc) in dependencies.iter() {
        let found = std::process::Command::new("which")
            .arg(tool)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if found {
            println!("  [OK]     {:12} - {}", tool, desc);
        } else {
            println!("  [MISSING] {:12} - {}", tool, desc);
        }
    }
}

fn view_config() {
    let config = crate::config::LucyosConfig::default();
    println!("\nCurrent config:");
    println!("  output_dir:     {}", config.output_dir);
    println!("  source_dir:     {:?}", config.source_dir);
    println!("  log_dir:        {:?}", config.log_dir);
    println!("  jobs:           {:?}", config.jobs);
    println!("  parallel_build: {:?}", config.parallel_build);
}
