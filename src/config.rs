use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    builtin: Option<bool>,
    template_dirs: Option<Vec<String>>,
    default: Option<Vec<String>>,
}

#[derive(Debug)]
pub struct Config {
    pub path: PathBuf,
    pub exists: bool,
    pub builtin: bool,
    pub template_dirs: Vec<PathBuf>,
    pub default: Vec<String>,
}

pub fn config_path() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("GIG_CONFIG") {
        return Ok(PathBuf::from(path));
    }
    Ok(config_dir()?.join("config.toml"))
}

fn config_dir() -> Result<PathBuf, String> {
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty())
    {
        return Ok(PathBuf::from(dir).join("gig"));
    }
    Ok(home()?.join(".config").join("gig"))
}

fn home() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())
}

fn expand(dir: &str, base: &Path) -> Result<PathBuf, String> {
    let path = if dir == "~" {
        home()?
    } else if let Some(rest) = dir.strip_prefix("~/") {
        home()?.join(rest)
    } else {
        PathBuf::from(dir)
    };
    Ok(if path.is_absolute() {
        path
    } else {
        base.join(path)
    })
}

impl Config {
    pub fn load() -> Result<Config, String> {
        let path = config_path()?;
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();

        let file = match fs::read_to_string(&path) {
            Ok(text) => {
                Some(toml::from_str::<ConfigFile>(&text).map_err(|e| {
                    format!("invalid config {}: {e}", path.display())
                })?)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                return Err(format!(
                    "cannot read config {}: {e}",
                    path.display()
                ));
            }
        };
        let exists = file.is_some();
        let file = file.unwrap_or(ConfigFile {
            builtin: None,
            template_dirs: None,
            default: None,
        });

        let template_dirs = match file.template_dirs {
            Some(dirs) => dirs
                .iter()
                .map(|d| expand(d, &base))
                .collect::<Result<_, _>>()?,
            None => vec![base.join("templates")],
        };

        Ok(Config {
            path,
            exists,
            builtin: file.builtin.unwrap_or(true),
            template_dirs,
            default: file.default.unwrap_or_default(),
        })
    }
}
