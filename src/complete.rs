use crate::config::Config;
use crate::gitignore;
use crate::templates::{Catalog, Source};
use clap_complete::engine::CompletionCandidate;
use std::ffi::OsStr;

fn matches(name: &str, current: &str) -> bool {
    let name = name.to_lowercase();
    let current = current.to_lowercase();
    name.starts_with(&current)
        || name
            .rsplit('/')
            .next()
            .is_some_and(|last| last.starts_with(&current))
}

pub fn template_names(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };
    let Ok(catalog) = Config::load().and_then(|c| Catalog::load(&c)) else {
        return Vec::new();
    };
    catalog
        .all()
        .iter()
        .filter(|t| matches(&t.name, current))
        .map(|t| {
            let candidate = CompletionCandidate::new(&t.name);
            match &t.source {
                Source::Builtin => candidate,
                source => candidate.help(Some(source.describe().into())),
            }
        })
        .collect()
}

pub fn block_names(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };
    let Ok(text) = crate::read(&crate::target_file(None)) else {
        return Vec::new();
    };
    gitignore::blocks(&text)
        .into_iter()
        .filter(|name| matches(name, current))
        .map(CompletionCandidate::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_prefix_of_name_or_last_part() {
        assert!(matches("Python", "py"));
        assert!(matches("Global/macOS", "glob"));
        assert!(matches("Global/macOS", "MAC"));
        assert!(!matches("Global/macOS", "os"));
        assert!(matches("Python", ""));
    }
}
