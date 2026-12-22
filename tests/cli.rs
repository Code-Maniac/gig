use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A temporary directory holding a git repository in repo/ and a config
/// directory in config/, removed when dropped.
struct Sandbox {
    root: PathBuf,
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Sandbox {
    fn new() -> Sandbox {
        let root = std::env::temp_dir().join(format!(
            "gig-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("repo")).unwrap();
        fs::create_dir_all(root.join("config")).unwrap();
        fs::create_dir_all(root.join("home")).unwrap();
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(root.join("repo"))
            .status()
            .unwrap();
        assert!(status.success());
        Sandbox { root }
    }

    fn repo(&self) -> PathBuf {
        self.root.join("repo")
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap_or_default()
    }

    fn gitignore(&self) -> String {
        self.read("repo/.gitignore")
    }

    fn config(&self, text: &str) {
        self.write("config/config.toml", text);
    }

    fn run_in(&self, dir: &Path, args: &[&str]) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_gig"))
            .args(args)
            .current_dir(dir)
            .env("HOME", self.path("home"))
            .env("GIG_CONFIG", self.path("config/config.toml"))
            .env_remove("XDG_CONFIG_HOME")
            .output()
            .unwrap();
        Output {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_in(&self.repo(), args)
    }

    fn complete(&self, words: &[&str]) -> Vec<String> {
        let mut args = vec!["--", "gig"];
        args.extend(words);
        let output = Command::new(env!("CARGO_BIN_EXE_gig"))
            .args(&args)
            .current_dir(self.repo())
            .env("HOME", self.path("home"))
            .env("GIG_CONFIG", self.path("config/config.toml"))
            .env_remove("XDG_CONFIG_HOME")
            .env("COMPLETE", "bash")
            .env("_CLAP_COMPLETE_INDEX", words.len().to_string())
            .env("_CLAP_IFS", "\n")
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn completion_script(&self, shell: &str) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_gig"))
            .env("COMPLETE", shell)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).to_string()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn blocks(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("### gig: "))
        .map(|l| l.trim_end_matches(" ###").to_string())
        .collect()
}

#[test]
fn init_creates_gitignore_from_templates() {
    let sb = Sandbox::new();
    let out = sb.run(&["init", "python", "macos"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = sb.gitignore();
    assert_eq!(blocks(&text), vec!["Python", "Global/macOS"]);
    assert!(text.contains("__pycache__/"));
    assert!(text.contains(".DS_Store"));
    assert!(text.contains("### end gig: Global/macOS ###"));
}

#[test]
fn init_refuses_to_replace_without_force() {
    let sb = Sandbox::new();
    sb.write("repo/.gitignore", "mine\n");
    let out = sb.run(&["init", "python"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("already exists"));
    assert_eq!(sb.gitignore(), "mine\n");

    let out = sb.run(&["init", "--force", "python"]);
    assert_eq!(out.code, 0);
    assert_eq!(blocks(&sb.gitignore()), vec!["Python"]);
    assert!(!sb.gitignore().contains("mine"));
}

#[test]
fn init_uses_default_templates_from_config() {
    let sb = Sandbox::new();
    sb.config("default = [\"node\", \"linux\"]\n");
    let out = sb.run(&["init"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(blocks(&sb.gitignore()), vec!["Node", "Global/Linux"]);
}

#[test]
fn init_without_templates_creates_empty_file() {
    let sb = Sandbox::new();
    let out = sb.run(&["init"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("created empty"));
    assert_eq!(sb.gitignore(), "");
}

#[test]
fn add_appends_and_skips_existing() {
    let sb = Sandbox::new();
    sb.write("repo/.gitignore", "secret.txt\n");
    let out = sb.run(&["add", "python"]);
    assert_eq!(out.code, 0);
    let out = sb.run(&["add", "node", "python"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("added Node"));
    assert!(out.stdout.contains("Python is already in"));
    let text = sb.gitignore();
    assert!(text.starts_with("secret.txt\n\n### gig: Python ###"));
    assert_eq!(blocks(&text), vec!["Python", "Node"]);
}

#[test]
fn add_unknown_template_changes_nothing() {
    let sb = Sandbox::new();
    sb.write("repo/.gitignore", "mine\n");
    let out = sb.run(&["add", "python", "no-such-template"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("no template named no-such-template"));
    assert_eq!(sb.gitignore(), "mine\n");
}

#[test]
fn ambiguous_name_lists_choices() {
    let sb = Sandbox::new();
    sb.write("config/templates/a/Thing.gitignore", "a\n");
    sb.write("config/templates/b/Thing.gitignore", "b\n");
    let out = sb.run(&["add", "thing"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("a/Thing") && out.stderr.contains("b/Thing"));
}

#[test]
fn remove_by_short_name_and_reports_missing() {
    let sb = Sandbox::new();
    sb.run(&["init", "python", "macos", "node"]);
    let out = sb.run(&["remove", "macos"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("removed Global/macOS"));
    assert_eq!(blocks(&sb.gitignore()), vec!["Python", "Node"]);

    let out = sb.run(&["remove", "node", "rust"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("rust"));
    assert_eq!(blocks(&sb.gitignore()), vec!["Python"]);
}

#[test]
fn update_restores_changed_blocks() {
    let sb = Sandbox::new();
    sb.write("repo/.gitignore", "mine\n");
    sb.run(&["add", "python"]);
    let original = sb.gitignore();
    sb.write(
        "repo/.gitignore",
        &original.replace("__pycache__/", "EDITED"),
    );

    let out = sb.run(&["update"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("updated Python"));
    assert_eq!(sb.gitignore(), original);

    let out = sb.run(&["update"]);
    assert!(out.stdout.contains("up to date"));
}

#[test]
fn update_leaves_unknown_blocks_alone() {
    let sb = Sandbox::new();
    let text = "### gig: Gone ###\nkeep me\n### end gig: Gone ###\n";
    sb.write("repo/.gitignore", text);
    let out = sb.run(&["update"]);
    assert_eq!(out.code, 0);
    assert!(out.stderr.contains("no template named Gone"));
    assert_eq!(sb.gitignore(), text);
}

#[test]
fn add_untracked_adds_new_files_once() {
    let sb = Sandbox::new();
    sb.run(&["init", "python"]);
    sb.write("repo/notes.txt", "x");
    sb.write("repo/data/file.csv", "x");
    sb.write("repo/__pycache__/cached.pyc", "x");
    fs::create_dir_all(sb.path("repo/empty")).unwrap();

    let out = sb.run(&["add-untracked"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = sb.gitignore();
    assert!(text.contains("# untracked files added by gig\n"));
    assert!(text.contains("\n/notes.txt\n"));
    assert!(text.contains("\n/data/\n"));
    assert!(!text.contains("/__pycache__/\n/"), "already ignored");
    assert!(!text.contains("/empty"));
    assert!(!text.contains("/.gitignore"));

    let out = sb.run(&["add-untracked"]);
    assert!(out.stdout.contains("no untracked files to add"));
    assert_eq!(sb.gitignore(), text);
}

#[test]
fn works_from_a_subdirectory() {
    let sb = Sandbox::new();
    fs::create_dir_all(sb.path("repo/src/deep")).unwrap();
    let out = sb.run_in(&sb.path("repo/src/deep"), &["init", "rust"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(blocks(&sb.gitignore()), vec!["Rust"]);
    assert!(!sb.path("repo/src/deep/.gitignore").exists());
}

#[test]
fn outside_a_repository() {
    let sb = Sandbox::new();
    fs::create_dir_all(sb.path("plain")).unwrap();
    let out = sb.run_in(&sb.path("plain"), &["init", "node"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(blocks(&sb.read("plain/.gitignore")), vec!["Node"]);

    let out = sb.run_in(&sb.path("plain"), &["add-untracked"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("not in a git repository"));
}

#[test]
fn file_option() {
    let sb = Sandbox::new();
    let other = sb.path("elsewhere.gitignore");
    let out = sb.run(&["--file", other.to_str().unwrap(), "init", "node"]);
    assert_eq!(out.code, 0);
    assert_eq!(blocks(&sb.read("elsewhere.gitignore")), vec!["Node"]);
    assert!(!sb.path("repo/.gitignore").exists());
}

#[test]
fn list_and_show() {
    let sb = Sandbox::new();
    let out = sb.run(&["list", "python"]);
    assert_eq!(out.code, 0);
    let names: Vec<&str> = out.stdout.lines().collect();
    assert!(names.contains(&"Python"));
    assert!(names.iter().all(|n| n.to_lowercase().contains("python")));

    let out = sb.run(&["list", "-v", "rust"]);
    assert!(out.stdout.contains("built-in"));

    let out = sb.run(&["show", "rust"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("target"));
}

#[test]
fn template_dir_shadows_builtin() {
    let sb = Sandbox::new();
    sb.write("config/templates/Python.gitignore", "# mine\n*.mine\n");
    sb.write("config/templates/Work/Project.gitignore", "/secrets\n");

    let out = sb.run(&["show", "python"]);
    assert_eq!(out.stdout, "# mine\n*.mine\n");

    let out = sb.run(&["init", "python", "project"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(blocks(&sb.gitignore()), vec!["Python", "Work/Project"]);
    assert!(sb.gitignore().contains("*.mine"));

    let out = sb.run(&["list", "-v", "python"]);
    let python = out
        .stdout
        .lines()
        .find(|l| l.starts_with("Python "))
        .unwrap();
    assert!(python.ends_with("templates"), "{python}");
}

#[test]
fn template_dirs_relative_and_home() {
    let sb = Sandbox::new();
    sb.write("config/mine/One.gitignore", "one\n");
    sb.write("home/gi/Two.gitignore", "two\n");
    sb.config("template_dirs = [\"mine\", \"~/gi\"]\n");
    assert_eq!(sb.run(&["show", "one"]).stdout, "one\n");
    assert_eq!(sb.run(&["show", "two"]).stdout, "two\n");
}

#[test]
fn builtin_can_be_turned_off() {
    let sb = Sandbox::new();
    sb.write("config/templates/Mine.gitignore", "mine\n");
    sb.config("builtin = false\n");
    let out = sb.run(&["list"]);
    assert_eq!(out.stdout, "Mine\n");
    let out = sb.run(&["add", "python"]);
    assert_eq!(out.code, 1);
}

#[test]
fn config_command_shows_settings() {
    let sb = Sandbox::new();
    let out = sb.run(&["config"]);
    assert!(out.stdout.contains("not found, using defaults"));
    assert!(out.stdout.contains("built-in templates: on"));

    sb.write("config/templates/Mine.gitignore", "mine\n");
    sb.config("default = [\"node\"]\n");
    let out = sb.run(&["config"]);
    assert!(!out.stdout.contains("not found"));
    assert!(out.stdout.contains("(1 template)"));
    assert!(out.stdout.contains("default templates for gig init: node"));
}

#[test]
fn invalid_config_is_reported() {
    let sb = Sandbox::new();
    sb.config("bogus = 1\n");
    let out = sb.run(&["list"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("invalid config"));
    assert!(out.stderr.contains("bogus"));
}

#[test]
fn help_documents_configuration() {
    let sb = Sandbox::new();
    let out = sb.run(&["--help"]);
    assert_eq!(out.code, 0);
    for text in ["template_dirs", "builtin", "default", "### gig: Python ###"] {
        assert!(out.stdout.contains(text), "help is missing {text}");
    }
}

#[test]
fn completes_subcommands_and_options() {
    let sb = Sandbox::new();
    assert_eq!(sb.complete(&["a"]), vec!["add", "add-untracked"]);
    assert!(
        sb.complete(&["init", "--"])
            .contains(&"--force".to_string())
    );
}

#[test]
fn completes_template_names() {
    let sb = Sandbox::new();
    assert_eq!(sb.complete(&["add", "Pyth"]), vec!["Python"]);
    assert_eq!(sb.complete(&["add", "pyth"]), vec!["Python"]);
    assert_eq!(sb.complete(&["show", "mac"]), vec!["Global/macOS"]);
    assert_eq!(sb.complete(&["init", "Python", "pyth"]), vec!["Python"]);
    let global = sb.complete(&["add", "Global/"]);
    assert!(global.len() > 10);
    assert!(global.iter().all(|n| n.starts_with("Global/")));
}

#[test]
fn completes_templates_from_template_dirs() {
    let sb = Sandbox::new();
    sb.write("config/templates/MyStack.gitignore", "mine\n");
    sb.write("config/templates/work/Service.gitignore", "work\n");
    assert_eq!(sb.complete(&["add", "mys"]), vec!["MyStack"]);
    assert_eq!(sb.complete(&["add", "serv"]), vec!["work/Service"]);
    sb.config("builtin = false\n");
    let names: Vec<String> = sb
        .complete(&["add", ""])
        .into_iter()
        .filter(|n| !n.starts_with('-'))
        .collect();
    assert_eq!(names, vec!["MyStack", "work/Service"]);
}

#[test]
fn completes_remove_from_gitignore_blocks() {
    let sb = Sandbox::new();
    assert!(sb.complete(&["remove", "py"]).is_empty());
    assert_eq!(sb.run(&["add", "python", "macos"]).code, 0);
    assert_eq!(sb.complete(&["remove", "py"]), vec!["Python"]);
    assert_eq!(sb.complete(&["remove", "mac"]), vec!["Global/macOS"]);
    assert!(sb.complete(&["remove", "node"]).is_empty());
}

#[test]
fn completion_survives_invalid_config() {
    let sb = Sandbox::new();
    sb.config("bogus = 1\n");
    assert!(sb.complete(&["add", "py"]).is_empty());
}

#[test]
fn prints_completion_scripts() {
    let sb = Sandbox::new();
    assert!(sb.completion_script("bash").contains("complete -o"));
    assert!(sb.completion_script("zsh").contains("#compdef gig"));
    assert!(
        sb.completion_script("fish")
            .contains("complete --keep-order")
    );
}

#[test]
fn help_documents_completion() {
    let sb = Sandbox::new();
    let out = sb.run(&["--help"]);
    assert!(out.stdout.contains("source <(COMPLETE=zsh gig)"));
}
