use crate::config::Config;
use std::fs;
use std::path::{Path, PathBuf};

mod builtin {
    include!(concat!(env!("OUT_DIR"), "/builtin.rs"));
}

pub fn builtin_count() -> usize {
    builtin::BUILTIN.len()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Builtin,
    Dir(PathBuf),
}

impl Source {
    pub fn describe(&self) -> String {
        match self {
            Source::Builtin => "built-in".to_string(),
            Source::Dir(dir) => dir.display().to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Template {
    pub name: String,
    pub source: Source,
    pub content: String,
}

/// Every available template, in priority order: template directories first,
/// in the order configured, then the built-in templates. A template whose name
/// matches an earlier one is shadowed and left out.
pub struct Catalog {
    templates: Vec<Template>,
}

fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

impl Catalog {
    pub fn load(config: &Config) -> Result<Catalog, String> {
        let mut all = Vec::new();
        for dir in &config.template_dirs {
            if dir.is_dir() {
                let mut found = Vec::new();
                collect_dir(dir, dir, &mut found)?;
                found.sort_by(|a, b| a.name.cmp(&b.name));
                all.extend(found);
            }
        }
        if config.builtin {
            all.extend(builtin::BUILTIN.iter().map(|(name, content)| {
                Template {
                    name: name.to_string(),
                    source: Source::Builtin,
                    content: content.to_string(),
                }
            }));
        }
        Ok(Catalog::new(all))
    }

    pub fn new(all: Vec<Template>) -> Catalog {
        let mut templates: Vec<Template> = Vec::new();
        for template in all {
            if !templates
                .iter()
                .any(|t| t.name.eq_ignore_ascii_case(&template.name))
            {
                templates.push(template);
            }
        }
        Catalog { templates }
    }

    pub fn all(&self) -> &[Template] {
        &self.templates
    }

    /// Find a template by its full name, e.g. Global/macOS, or by the last part
    /// of its name, e.g. macos, when only one template has that last part.
    /// Names are matched case-insensitively.
    pub fn find(&self, query: &str) -> Result<&Template, String> {
        if let Some(t) = self
            .templates
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(query))
        {
            return Ok(t);
        }
        let matches: Vec<&Template> = self
            .templates
            .iter()
            .filter(|t| last_part(&t.name).eq_ignore_ascii_case(query))
            .collect();
        match matches.as_slice() {
            [one] => Ok(one),
            [] => Err(format!("no template named {query}, see gig list")),
            many => Err(format!(
                "{query} matches several templates, use one of: {}",
                many.iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
}

fn collect_dir(
    root: &Path,
    dir: &Path,
    found: &mut Vec<Template>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
            .path();
        let file_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if file_name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_dir(root, &path, found)?;
        } else if let Some(stem) = file_name.strip_suffix(".gitignore") {
            let parent = path
                .parent()
                .unwrap_or(root)
                .strip_prefix(root)
                .unwrap_or(Path::new(""));
            let mut parts: Vec<String> = parent
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect();
            parts.push(stem.to_string());
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            found.push(Template {
                name: parts.join("/"),
                source: Source::Dir(root.to_path_buf()),
                content,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template(name: &str, source: Source) -> Template {
        Template {
            name: name.to_string(),
            source,
            content: format!("# {name}\n"),
        }
    }

    fn catalog() -> Catalog {
        Catalog::new(vec![
            template("Python", Source::Dir(PathBuf::from("/mine"))),
            template("Python", Source::Builtin),
            template("Global/macOS", Source::Builtin),
            template("Node", Source::Builtin),
            template("community/Node", Source::Builtin),
        ])
    }

    #[test]
    fn builtin_templates_are_embedded() {
        assert!(builtin_count() > 100);
        assert!(builtin::BUILTIN.iter().any(|(name, _)| *name == "Python"));
        assert!(
            builtin::BUILTIN
                .iter()
                .any(|(name, _)| *name == "Global/macOS")
        );
    }

    #[test]
    fn earlier_source_shadows_later() {
        let catalog = catalog();
        let python = catalog.find("Python").unwrap();
        assert_eq!(python.source, Source::Dir(PathBuf::from("/mine")));
        assert_eq!(
            catalog.all().iter().filter(|t| t.name == "Python").count(),
            1
        );
    }

    #[test]
    fn find_is_case_insensitive() {
        assert_eq!(catalog().find("python").unwrap().name, "Python");
        assert_eq!(
            catalog().find("global/MACOS").unwrap().name,
            "Global/macOS"
        );
    }

    #[test]
    fn find_by_last_part() {
        assert_eq!(catalog().find("macos").unwrap().name, "Global/macOS");
    }

    #[test]
    fn exact_name_beats_last_part() {
        assert_eq!(catalog().find("node").unwrap().name, "Node");
    }

    #[test]
    fn unknown_and_ambiguous() {
        let catalog = Catalog::new(vec![
            template("a/Thing", Source::Builtin),
            template("b/Thing", Source::Builtin),
        ]);
        assert!(
            catalog
                .find("nope")
                .unwrap_err()
                .contains("no template named nope")
        );
        let err = catalog.find("thing").unwrap_err();
        assert!(err.contains("a/Thing") && err.contains("b/Thing"), "{err}");
    }
}
