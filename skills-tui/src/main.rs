use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::prelude::*;
use skills_tui::{
    discover_skills, discover_skills_from_sources, install_to_claude_code,
    install_to_claude_desktop, ui, ui::AppState, zip_skill, FeedManager, Skill,
};
use std::io;
use std::path::{Path, PathBuf};

fn main() -> Result<()> {
    // Parse command line arguments
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && (args[1] == "--help" || args[1] == "-h") {
        print_help();
        return Ok(());
    }

    // Check for --update-feeds flag
    let update_feeds = args.iter().any(|a| a == "--update-feeds" || a == "-u");

    // Check for --feeds-config flag
    let feeds_config_path = args
        .iter()
        .position(|a| a == "--feeds-config")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("feeds.json"));

    // Get skills path (first positional argument that doesn't start with -)
    let skills_path = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with('-') && *a != "feeds.json")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    if !skills_path.exists() {
        eprintln!("Error: Path does not exist: {:?}", skills_path);
        std::process::exit(1);
    }

    // Load skills from local directory and feeds
    let skills = load_skills(&skills_path, &feeds_config_path, update_feeds)?;

    if skills.is_empty() {
        println!("No skills found in {:?}", skills_path);
        println!("Ensure the directory contains folders with SKILL.md files");
        println!("\nTip: Use --update-feeds to fetch skills from configured git repositories");
        return Ok(());
    }

    // Setup TUI
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Run the app
    let result = run_app(&mut terminal, skills, feeds_config_path);

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

/// Load skills from local directory and configured feeds
fn load_skills(
    local_path: &Path,
    feeds_config_path: &Path,
    update_feeds: bool,
) -> Result<Vec<Skill>> {
    // Try to load feed manager
    let feed_manager = FeedManager::new(feeds_config_path.to_path_buf()).ok();

    if let Some(ref manager) = feed_manager {
        // Update feeds if requested, or on the first run, when nothing has been fetched yet and
        // the skills would otherwise not be found at all.
        if update_feeds || manager.needs_first_fetch() {
            println!("Updating feeds...");
            match manager.update_feeds() {
                Ok(results) => {
                    for (name, skills) in results {
                        println!("  {} - {} skills", name, skills.len());
                    }
                }
                Err(e) => {
                    eprintln!("Warning: Failed to update feeds: {}", e);
                }
            }
        }

        // Get all skills from all sources
        let sources = manager.get_all_skill_paths(Some(local_path))?;
        discover_skills_from_sources(sources)
    } else {
        // Fall back to local-only discovery
        discover_skills(local_path)
    }
}

fn run_app<B>(
    terminal: &mut Terminal<B>,
    skills: Vec<Skill>,
    feeds_config_path: PathBuf,
) -> Result<()>
where
    B: Backend,
    B::Error: Send + Sync + 'static,
{
    let mut app_state = AppState::new(skills);

    loop {
        terminal.draw(|f| {
            ui::render(f, &mut app_state);
        })?;

        // Handle events
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                // Windows reports key release as well as press; act once.
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if key.code == KeyCode::Char('c')
                    && key.modifiers.contains(event::KeyModifiers::CONTROL)
                {
                    break;
                }

                if app_state.filter_editing {
                    match key.code {
                        KeyCode::Esc => {
                            app_state.clear_filter();
                            app_state.status_message = "Filter cleared".to_string();
                        }
                        KeyCode::Enter => app_state.finish_filter(),
                        KeyCode::Backspace => app_state.pop_filter_char(),
                        KeyCode::Up => app_state.move_up(),
                        KeyCode::Down => app_state.move_down(),
                        KeyCode::Char(c) => app_state.push_filter_char(c),
                        _ => {}
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Up | KeyCode::Char('k') => app_state.move_up(),
                    KeyCode::Down | KeyCode::Char('j') => app_state.move_down(),
                    KeyCode::Char('f') | KeyCode::Char('/') => {
                        app_state.start_filter();
                        app_state.status_message = "Filtering".to_string();
                    }
                    KeyCode::Esc if app_state.filter.is_some() => {
                        app_state.clear_filter();
                        app_state.status_message = "Filter cleared".to_string();
                    }
                    KeyCode::Char('i') => {
                        if let Some(skill) = app_state.selected_skill() {
                            app_state.status_message =
                                match install_to_claude_code(skill.path.as_path(), None) {
                                    Ok(path) => format!(
                                        "✓ Installed to {}. Start a new Claude Code session to load it.",
                                        path.display()
                                    ),
                                    Err(e) => format!("✗ Error: {:#}", e),
                                };
                        }
                    }
                    KeyCode::Char('d') => {
                        if let Some(skill) = app_state.selected_skill() {
                            app_state.status_message =
                                match install_to_claude_desktop(skill.path.as_path(), None) {
                                    Ok(path) => format!(
                                        "✓ Wrote {}. Upload it in Claude Desktop: Settings, Capabilities, Skills.",
                                        path.display()
                                    ),
                                    Err(e) => format!("✗ Error: {:#}", e),
                                };
                        }
                    }
                    KeyCode::Char('z') => {
                        if let Some(skill) = app_state.selected_skill() {
                            let output_path = PathBuf::from("./downloads");
                            app_state.status_message =
                                match zip_skill(skill.path.as_path(), &output_path) {
                                    Ok(path) => format!("✓ Zipped to: {}", path.display()),
                                    Err(e) => format!("✗ Error: {:#}", e),
                                };
                        }
                    }
                    KeyCode::Char('u') => {
                        app_state.status_message = match FeedManager::new(feeds_config_path.clone())
                        {
                            Ok(manager) => match manager.update_feeds() {
                                Ok(_) => "✓ Feeds updated. Restart to see new skills.".to_string(),
                                Err(e) => format!("✗ Update failed: {:#}", e),
                            },
                            Err(e) => format!("✗ Could not read feeds config: {:#}", e),
                        };
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(())
}

/// Prints help information
fn print_help() {
    println!("Skills TUI - Claude Skills Browser and Manager");
    println!();
    println!("USAGE:");
    println!("    skills-tui [OPTIONS] [SKILLS_PATH]");
    println!();
    println!("ARGUMENTS:");
    println!("    SKILLS_PATH           Path to directory containing skills (default: current directory)");
    println!();
    println!("OPTIONS:");
    println!("    -h, --help            Print help information");
    println!("    -u, --update-feeds    Update skills from configured git repositories");
    println!("    --feeds-config FILE   Path to feeds configuration file (default: feeds.json)");
    println!();
    println!("KEYBINDINGS:");
    println!("    ↑/↓ or k/j     Navigate through skills");
    println!("    i              Install skill to Claude Code (~/.claude/skills, or $CLAUDE_CONFIG_DIR/skills)");
    println!("    d              Write a zip to Downloads for upload in Claude Desktop");
    println!("    z              Write a zip to ./downloads");
    println!("    f or /         Type a filter (Enter keeps it, Esc clears it)");
    println!("    u              Update feeds from git repositories");
    println!("    q              Quit the application");
    println!("    Ctrl+C         Quit the application");
    println!();
    println!("FEED CONFIGURATION:");
    println!("    Create a feeds.json file to configure git repository sources:");
    println!();
    println!("    {{");
    println!("      \"feeds\": [");
    println!("        {{");
    println!("          \"name\": \"claude-skills-api\",");
    println!("          \"url\": \"https://github.com/markpitt/claude-skills-api.git\",");
    println!("          \"enabled\": true,");
    println!("          \"description\": \"API skills\"");
    println!("        }}");
    println!("      ],");
    println!("      \"cache_dir\": \".skill-cache\"");
    println!("    }}");
    println!();
    println!("    Without a feeds.json, the seven claude-skills groups are the feeds.");
    println!("    Names are lowercase letters, digits, '-' and '_'. URLs must start with");
    println!("    https://, ssh:// or git@.");
}
