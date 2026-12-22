mod complete;
mod config;
mod gitignore;
mod templates;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{ArgValueCompleter, CompleteEnv};
use config::Config;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use templates::{Catalog, Source};

const AFTER_HELP: &str = "\
templates:
  Templates are kept in the .gitignore between marker lines, so they can be
  updated and removed later:

    ### gig: Python ###
    ...
    ### end gig: Python ###

  A template can be named in full, e.g. Global/macOS, or by the last part of
  its name, e.g. macos. Names are case-insensitive.

configuration:
  gig reads ~/.config/gig/config.toml, or $XDG_CONFIG_HOME/gig/config.toml,
  or the file named by $GIG_CONFIG. Every setting is optional:

    # use the github/gitignore templates built into gig (default: true)
    builtin = true

    # directories of NAME.gitignore files, searched in order before the
    # built-in templates. A template here replaces a built-in template with
    # the same name. (default: the templates directory next to config.toml)
    template_dirs = [\"~/.config/gig/templates\", \"~/work/gitignores\"]

    # templates used by gig init when none are given (default: none)
    default = [\"Global/Linux\", \"Global/Vim\"]

  Run gig config to see the settings in use.

shell completion:
  Completes commands, options and template names, including templates from
  your template directories. For gig remove it offers only the templates
  already in the .gitignore. Add one line to your shell's startup file:

    bash  ~/.bashrc                    source <(COMPLETE=bash gig)
    zsh   ~/.zshrc                     source <(COMPLETE=zsh gig)
    fish  ~/.config/fish/config.fish   COMPLETE=fish gig | source";

#[derive(Parser)]
#[command(name = "gig", version, about = "Manage .gitignore files from templates", after_help = AFTER_HELP)]
struct Cli {
    /// The .gitignore to use, instead of the one at the root of the git repository
    #[arg(long, global = true, value_name = "PATH")]
    file: Option<PathBuf>,

    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the available templates
    List {
        /// Only list templates whose name contains this
        filter: Option<String>,
        /// Also show where each template comes from
        #[arg(short, long)]
        verbose: bool,
    },
    /// Print a template
    Show {
        #[arg(add = ArgValueCompleter::new(complete::template_names))]
        name: String,
    },
    /// Create a .gitignore from templates, or from the default templates in the config
    Init {
        /// Replace an existing .gitignore
        #[arg(short, long)]
        force: bool,
        #[arg(add = ArgValueCompleter::new(complete::template_names))]
        names: Vec<String>,
    },
    /// Add templates to the .gitignore
    Add {
        #[arg(required = true, add = ArgValueCompleter::new(complete::template_names))]
        names: Vec<String>,
    },
    /// Remove templates from the .gitignore
    Remove {
        #[arg(required = true, add = ArgValueCompleter::new(complete::block_names))]
        names: Vec<String>,
    },
    /// Update the templates in the .gitignore to their current versions
    Update,
    /// Add the untracked files in the git repository to the .gitignore
    AddUntracked,
    /// Show the config file and where templates come from
    Config,
}

fn main() -> ExitCode {
    CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("gig: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let config = Config::load()?;
    let catalog = Catalog::load(&config)?;
    let target = || target_file(cli.file.clone());

    match cli.command {
        Cmd::List { filter, verbose } => list(&catalog, filter, verbose),
        Cmd::Show { name } => {
            let template = catalog.find(&name)?;
            print!("{}", template.content);
            if !template.content.ends_with('\n') {
                println!();
            }
            Ok(())
        }
        Cmd::Init { force, names } => {
            init(&catalog, &config, &target(), force, names)
        }
        Cmd::Add { names } => add(&catalog, &target(), &names),
        Cmd::Remove { names } => remove(&target(), &names),
        Cmd::Update => update(&catalog, &target()),
        Cmd::AddUntracked => add_untracked(&target()),
        Cmd::Config => show_config(&config, &catalog),
    }
}

fn repo_root() -> Option<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8(output.stdout).ok()?;
    Some(PathBuf::from(root.trim_end()))
}

fn target_file(file: Option<PathBuf>) -> PathBuf {
    file.or_else(|| repo_root().map(|root| root.join(".gitignore")))
        .unwrap_or_else(|| PathBuf::from(".gitignore"))
}

fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn list(
    catalog: &Catalog,
    filter: Option<String>,
    verbose: bool,
) -> Result<(), String> {
    let filter = filter.map(|f| f.to_lowercase());
    let shown: Vec<_> = catalog
        .all()
        .iter()
        .filter(|t| {
            filter
                .as_ref()
                .is_none_or(|f| t.name.to_lowercase().contains(f))
        })
        .collect();
    let width = shown.iter().map(|t| t.name.len()).max().unwrap_or(0);
    for template in shown {
        if verbose {
            println!(
                "{:width$}  {}",
                template.name,
                template.source.describe()
            );
        } else {
            println!("{}", template.name);
        }
    }
    Ok(())
}

fn init(
    catalog: &Catalog,
    config: &Config,
    path: &Path,
    force: bool,
    names: Vec<String>,
) -> Result<(), String> {
    if path.exists() && !force {
        return Err(format!(
            "{} already exists, use gig add, or gig init --force to replace it",
            path.display()
        ));
    }
    let names = if names.is_empty() {
        config.default.clone()
    } else {
        names
    };
    let found = names
        .iter()
        .map(|n| catalog.find(n))
        .collect::<Result<Vec<_>, _>>()?;

    let mut text = String::new();
    let mut added: Vec<&str> = Vec::new();
    for template in found {
        if !gitignore::has_block(&text, &template.name) {
            text =
                gitignore::add_block(&text, &template.name, &template.content);
            added.push(&template.name);
        }
    }
    write(path, &text)?;
    if added.is_empty() {
        println!("created empty {}", path.display());
    } else {
        println!("created {} with {}", path.display(), added.join(", "));
    }
    Ok(())
}

fn add(catalog: &Catalog, path: &Path, names: &[String]) -> Result<(), String> {
    let found = names
        .iter()
        .map(|n| catalog.find(n))
        .collect::<Result<Vec<_>, _>>()?;
    let mut text = read(path)?;
    let mut changed = false;
    for template in found {
        if gitignore::has_block(&text, &template.name) {
            println!("{} is already in {}", template.name, path.display());
        } else {
            text =
                gitignore::add_block(&text, &template.name, &template.content);
            println!("added {}", template.name);
            changed = true;
        }
    }
    if changed {
        write(path, &text)?;
    }
    Ok(())
}

/// Find a block by its full name, or by the last part of its name when only
/// one block matches.
fn find_block(text: &str, name: &str) -> Option<String> {
    let blocks = gitignore::blocks(text);
    if let Some(block) = blocks.iter().find(|b| b.eq_ignore_ascii_case(name)) {
        return Some(block.clone());
    }
    let matches: Vec<&String> = blocks
        .iter()
        .filter(|b| {
            b.rsplit('/')
                .next()
                .is_some_and(|last| last.eq_ignore_ascii_case(name))
        })
        .collect();
    match matches.as_slice() {
        [one] => Some((*one).clone()),
        _ => None,
    }
}

fn remove(path: &Path, names: &[String]) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    let mut text = read(path)?;
    let mut missing = Vec::new();
    let mut changed = false;
    for name in names {
        match find_block(&text, name).and_then(|block| {
            gitignore::remove_block(&text, &block)
                .map(|removed| (block, removed))
        }) {
            Some((block, removed)) => {
                text = removed;
                println!("removed {block}");
                changed = true;
            }
            None => missing.push(name.as_str()),
        }
    }
    if changed {
        write(path, &text)?;
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("not in {}: {}", path.display(), missing.join(", ")))
    }
}

fn update(catalog: &Catalog, path: &Path) -> Result<(), String> {
    let mut text = read(path)?;
    let mut changed = false;
    for block in gitignore::blocks(&text) {
        match catalog.find(&block) {
            Ok(template) => {
                if let Some(updated) =
                    gitignore::replace_block(&text, &block, &template.content)
                    && updated != text
                {
                    text = updated;
                    println!("updated {block}");
                    changed = true;
                }
            }
            Err(_) => eprintln!(
                "gig: no template named {block} any more, left it unchanged"
            ),
        }
    }
    if changed {
        write(path, &text)?;
    } else {
        println!("{} is up to date", path.display());
    }
    Ok(())
}

fn add_untracked(path: &Path) -> Result<(), String> {
    let root = repo_root().ok_or("not in a git repository")?;
    let output = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args([
            "ls-files",
            "--others",
            "--exclude-standard",
            "--directory",
            "--no-empty-directory",
        ])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let gitignore_path = root.join(".gitignore");
    let patterns: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| {
            !line.is_empty() && Path::new(&root.join(line)) != gitignore_path
        })
        .map(|line| format!("/{line}"))
        .collect();

    let text = read(path)?;
    let (text, added) = gitignore::add_lines(
        &text,
        "# untracked files added by gig",
        &patterns,
    );
    if added.is_empty() {
        println!("no untracked files to add");
        return Ok(());
    }
    write(path, &text)?;
    for pattern in added {
        println!("added {pattern}");
    }
    Ok(())
}

fn show_config(config: &Config, catalog: &Catalog) -> Result<(), String> {
    let state = if config.exists {
        ""
    } else {
        " (not found, using defaults)"
    };
    println!("config file: {}{state}", config.path.display());

    if config.builtin {
        println!(
            "built-in templates: on ({} templates)",
            templates::builtin_count()
        );
    } else {
        println!("built-in templates: off");
    }

    println!("template directories, searched first to last:");
    if config.template_dirs.is_empty() {
        println!("  (none)");
    }
    for dir in &config.template_dirs {
        if dir.is_dir() {
            let count = catalog
                .all()
                .iter()
                .filter(|t| t.source == Source::Dir(dir.clone()))
                .count();
            let plural = if count == 1 {
                ""
            } else {
                "s"
            };
            println!("  {} ({count} template{plural})", dir.display());
        } else {
            println!("  {} (does not exist)", dir.display());
        }
    }

    if config.default.is_empty() {
        println!("default templates for gig init: (none)");
    } else {
        println!(
            "default templates for gig init: {}",
            config.default.join(", ")
        );
    }
    Ok(())
}
