use com::distro;
use com::install;
use com::library;
use com::shell_init;
use com::state;
use com::template;
use com::tui;
use com::validate;
use std::env;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process;

const HELP: &str = r#"COM — Command Manager

Usage:
  com [--library <path>] <command> [arguments...]

Browsing:
  com l                          Open the interactive command browser (TUI)
  com categories                 List all categories and command counts
  com use <category|index>       Set the active category context
  com current                    Show the active category
  com search <query>             Search category names and command templates
  com validate [path]            Validate a command library
  com json [--force] [path]      Create an editable library from the default
  com distro                     Show detected distribution and package manager

Command generation (never executes; prints the prepared command):
  com <id> [args...]             Use the active category
  com <category> <id> [args...]  Explicit category
  com <category>/<id> [args...]  Explicit category with slash syntax

Quick package operations (printed, not executed):
  com i <package...>             Install packages (apt, dnf or pacman family)
  com r [package...]             Remove packages, or autoremove when supported
  com u                          Upgrade the system

Shell integration:
  com init bash                  Print Bash integration snippet
  com init zsh                   Print Zsh integration snippet
  com init fish                  Print Fish integration snippet

Options:
  --library <path>               Use a specific library JSON file
  -h, --help                     Show this help
  -V, --version                  Show version

Environment:
  COM_LIBRARY                    Library JSON path (same as --library)
  COM_CONFIG_DIR                 Config directory (default: ~/.config/com)
  COM_OS_RELEASE                 os-release file used by quick commands
"#;

fn main() {
    match install::bootstrap() {
        Ok(install::Outcome::Installed {
            target,
            bashrc_updated,
            binary_updated,
        }) => {
            if binary_updated {
                println!("COM installed/updated at {}", target.display());
            } else {
                println!("COM is already installed at {}", target.display());
            }
            if bashrc_updated {
                println!("Added Bash integration to ~/.bashrc");
            }
            println!("Reload your current shell with:");
            println!("  . ~/.bashrc");
            println!("Verify with: type -t com   (it must print: function)");
            println!("Then use: com l");
            return;
        }
        Ok(install::Outcome::Skipped) => {}
        Err(err) => {
            eprintln!("com: {err}");
            process::exit(1);
        }
    }

    match run() {
        Ok(Some(output)) => println!("{output}"),
        Ok(None) => {}
        Err(err) => {
            eprintln!("com: {err}");
            process::exit(1);
        }
    }
}

fn run() -> Result<Option<String>, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut library_path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--library" {
            index += 1;
            let value = args
                .get(index)
                .ok_or_else(|| "--library requires a path".to_string())?;
            library_path = Some(PathBuf::from(value));
            index += 1;
        } else if let Some(value) = arg.strip_prefix("--library=") {
            if value.is_empty() {
                return Err("--library requires a path".to_string());
            }
            library_path = Some(PathBuf::from(value));
            index += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("{HELP}");
            return Ok(None);
        } else if arg == "-V" || arg == "--version" {
            println!("com {}", env!("CARGO_PKG_VERSION"));
            return Ok(None);
        } else {
            break;
        }
    }

    let rest = &args[index..];
    if rest.is_empty() {
        println!("{HELP}");
        return Ok(None);
    }

    let command = rest[0].as_str();
    let tail = &rest[1..];

    match command {
        "help" => {
            println!("{HELP}");
            Ok(None)
        }
        "l" => run_tui(library_path.as_deref()),
        "categories" => list_categories(library_path.as_deref()),
        "use" => use_category(library_path.as_deref(), tail),
        "current" => show_current(),
        "search" => search_command(library_path.as_deref(), tail),
        "validate" => validate_command(library_path.as_deref(), tail),
        "json" => generate_json_command(tail),
        "distro" => show_distro(),
        "init" => init_shell(tail),
        "i" | "r" | "u" => quick_command(command, tail),
        _ => generate_command(library_path.as_deref(), command, tail),
    }
}

fn load(explicit: Option<&Path>) -> Result<library::LoadedLibrary, String> {
    library::load_library(explicit)
}

fn run_tui(explicit: Option<&Path>) -> Result<Option<String>, String> {
    let loaded = load(explicit)?;
    let active = state::load_state().active_category;
    let selection =
        tui::run(&loaded.library, active.as_deref()).map_err(|e| format!("terminal error: {e}"))?;
    match selection {
        Some(selection) => {
            let _ = state::set_active_category(&selection.category);
            if std::io::stdout().is_terminal() {
                eprintln!(
                    "com: the command was printed because the shell integration was not active for this invocation."
                );
                eprintln!(
                    "com: load it with `. ~/.bashrc` and run `com l` (not `./com l` or an absolute path)."
                );
            }
            Ok(Some(selection.command))
        }
        None => Ok(None),
    }
}

fn list_categories(explicit: Option<&Path>) -> Result<Option<String>, String> {
    let loaded = load(explicit)?;
    let active = state::load_state().active_category;
    for (index, category) in loaded.library.categories.iter().enumerate() {
        let marker = if active.as_deref() == Some(category.category.as_str()) {
            "*"
        } else {
            " "
        };
        println!(
            "{marker} {:>2}. {:<38} {:>4} commands",
            index + 1,
            category.category,
            category.scripts.len()
        );
    }
    Ok(None)
}

fn use_category(explicit: Option<&Path>, tail: &[String]) -> Result<Option<String>, String> {
    let selector = tail
        .first()
        .ok_or_else(|| "usage: com use <category|index>".to_string())?;
    let loaded = load(explicit)?;
    let category = loaded
        .library
        .category_by_selector(selector)
        .ok_or_else(|| format!("unknown category '{selector}'"))?;
    state::set_active_category(&category.category)?;
    println!("Active category: {}", category.category);
    Ok(None)
}

fn show_current() -> Result<Option<String>, String> {
    match state::load_state().active_category {
        Some(category) => println!("{category}"),
        None => println!("(none)"),
    }
    Ok(None)
}

fn search_command(explicit: Option<&Path>, tail: &[String]) -> Result<Option<String>, String> {
    if tail.is_empty() {
        return Err("usage: com search <query>".to_string());
    }
    let query = tail.join(" ");
    let loaded = load(explicit)?;
    let hits = loaded.library.search(&query);
    if hits.is_empty() {
        eprintln!("com: no matches for '{query}'");
        return Ok(None);
    }
    for hit in hits {
        println!("{}/{}\t{}", hit.category, hit.id, hit.template);
    }
    Ok(None)
}

fn validate_command(explicit: Option<&Path>, tail: &[String]) -> Result<Option<String>, String> {
    let path = tail
        .first()
        .map(PathBuf::from)
        .or_else(|| explicit.map(Path::to_path_buf));
    let loaded = match &path {
        Some(path) => library::load_from_path(path)?,
        None => load(None)?,
    };
    let report = validate::validate_library(&loaded.library);
    println!("Library: {}", loaded.source);
    println!(
        "Categories: {}, commands: {}",
        loaded.library.categories.len(),
        loaded.library.total_commands()
    );
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    for error in &report.errors {
        eprintln!("error: {error}");
    }
    if report.is_ok() {
        println!("Validation passed ({} warning(s)).", report.warnings.len());
        Ok(None)
    } else {
        Err(format!(
            "validation failed with {} error(s)",
            report.errors.len()
        ))
    }
}

fn generate_json_command(tail: &[String]) -> Result<Option<String>, String> {
    let mut overwrite = false;
    let mut path: Option<PathBuf> = None;
    for arg in tail {
        match arg.as_str() {
            "--force" | "-f" => overwrite = true,
            other if other.starts_with('-') => {
                return Err(format!(
                    "unknown option '{other}' for `com json`; usage: com json [--force] [path]"
                ));
            }
            other => {
                if path.is_some() {
                    return Err("usage: com json [--force] [path]".to_string());
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.unwrap_or_else(library::user_library_path);
    library::generate_default_library(&path, overwrite)?;
    let library = library::Library::parse(library::DEFAULT_LIBRARY_JSON)?;
    println!(
        "Created {} ({} categories, {} commands)",
        path.display(),
        library.categories.len(),
        library.total_commands()
    );
    Ok(None)
}

fn show_distro() -> Result<Option<String>, String> {
    let (manager, release) = distro::detect_package_manager()?;
    let name = release
        .pretty_name
        .clone()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| release.id.clone());
    println!("Distribution: {name}");
    println!("Package manager: {}", manager.name());
    Ok(None)
}

fn init_shell(tail: &[String]) -> Result<Option<String>, String> {
    let shell = tail
        .first()
        .ok_or_else(|| "usage: com init <bash|zsh|fish>".to_string())?;
    let snippet = shell_init::snippet(shell)?;
    print!("{snippet}");
    Ok(None)
}

fn quick_command(command: &str, tail: &[String]) -> Result<Option<String>, String> {
    let (manager, _release) = distro::detect_package_manager()?;
    let packages: Vec<String> = tail.to_vec();
    let generated = match command {
        "i" => manager.install_command(&packages)?,
        "r" => manager.remove_command(&packages)?,
        "u" => {
            if !packages.is_empty() {
                return Err("com u does not take arguments".to_string());
            }
            manager.update_command()
        }
        _ => unreachable!(),
    };
    Ok(Some(generated))
}

fn generate_command(
    explicit: Option<&Path>,
    command: &str,
    tail: &[String],
) -> Result<Option<String>, String> {
    let loaded = load(explicit)?;
    let library = &loaded.library;

    let (category_name, id, arguments): (String, String, &[String]) = if let Some((category, id)) =
        command.split_once('/').or_else(|| command.split_once(':'))
    {
        if category.is_empty() || id.is_empty() {
            return Err(format!("invalid command reference '{command}'"));
        }
        (category.to_string(), id.to_string(), tail)
    } else if library.category(command).is_some() {
        let Some(id) = tail.first() else {
            return Err(format!(
                    "missing command identifier for category '{command}'; usage: com {command} <id> [args...]"
                ));
        };
        (command.to_string(), id.clone(), &tail[1..])
    } else {
        let active = state::load_state().active_category.ok_or_else(|| {
            "no active category; run `com use <category>` or `com <category> <id> [args...]`"
                .to_string()
        })?;
        (active, command.to_string(), tail)
    };

    if library.category(&category_name).is_none() {
        return Err(format!(
            "unknown category '{category_name}'; run `com categories` to list categories"
        ));
    }

    let template = library
        .script(&category_name, &id)
        .ok_or_else(|| format!("command '{id}' not found in category '{category_name}'"))?;

    let rendered = template::render(template, arguments)?;
    if !rendered.missing.is_empty() {
        eprintln!(
            "com: missing parameters: {} (left as placeholders for editing)",
            rendered.missing.join(", ")
        );
    }
    Ok(Some(rendered.command))
}
