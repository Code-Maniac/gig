use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const TEMPLATE_DIR: &str = "templates/github";

fn main() {
    println!("cargo:rerun-if-changed={TEMPLATE_DIR}");

    let root = Path::new(TEMPLATE_DIR);
    let mut templates = Vec::new();
    collect(root, root, &mut templates);
    if templates.is_empty() {
        panic!(
            "no templates found in {TEMPLATE_DIR}, check out the submodule with: \
             git submodule update --init"
        );
    }
    templates.sort();

    let mut out = String::from("pub static BUILTIN: &[(&str, &str)] = &[\n");
    for (name, path) in &templates {
        out.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            path.display().to_string()
        ));
    }
    out.push_str("];\n");

    let dest = PathBuf::from(env::var("OUT_DIR").unwrap()).join("builtin.rs");
    fs::write(dest, out).unwrap();
}

fn collect(root: &Path, dir: &Path, templates: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file_name = path.file_name().unwrap().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, templates);
        } else if let Some(stem) = file_name.strip_suffix(".gitignore") {
            let parent = path.parent().unwrap().strip_prefix(root).unwrap();
            let name = parent
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .chain(std::iter::once(stem.to_string()))
                .collect::<Vec<_>>()
                .join("/");
            templates.push((name, fs::canonicalize(&path).unwrap()));
        }
    }
}
