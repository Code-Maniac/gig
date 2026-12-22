//! Editing .gitignore text. Each template lives in a block between marker
//! lines, so it can be found again to update or remove:
//!
//! ### gig: Python ###
//! ...template...
//! ### end gig: Python ###

pub fn start_marker(name: &str) -> String {
    format!("### gig: {name} ###")
}

pub fn end_marker(name: &str) -> String {
    format!("### end gig: {name} ###")
}

fn block_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix("### gig: ")?.strip_suffix(" ###")
}

fn is_end(line: &str, name: &str) -> bool {
    line.trim()
        .strip_prefix("### end gig: ")
        .and_then(|rest| rest.strip_suffix(" ###"))
        .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

/// The names of the template blocks in the text, in order.
pub fn blocks(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(block_name)
        .map(str::to_string)
        .collect()
}

pub fn has_block(text: &str, name: &str) -> bool {
    blocks(text).iter().any(|b| b.eq_ignore_ascii_case(name))
}

/// Line range of a block, from its start marker to its end marker inclusive.
fn block_range(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let start = lines.iter().position(|l| {
        block_name(l).is_some_and(|n| n.eq_ignore_ascii_case(name))
    })?;
    let end = lines[start..].iter().position(|l| is_end(l, name))? + start;
    Some((start, end))
}

fn block(name: &str, content: &str) -> Vec<String> {
    let mut lines = vec![start_marker(name)];
    lines.extend(content.trim_end_matches('\n').lines().map(str::to_string));
    lines.push(end_marker(name));
    lines
}

fn join(lines: Vec<String>) -> String {
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

pub fn add_block(text: &str, name: &str, content: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines.extend(block(name, content));
    join(lines)
}

/// Remove a block and the blank line before it. None if there is no such block.
pub fn remove_block(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (mut start, end) = block_range(&lines, name)?;
    if start > 0 && lines[start - 1].trim().is_empty() {
        start -= 1;
    }
    let mut kept: Vec<String> =
        lines[..start].iter().map(|l| l.to_string()).collect();
    kept.extend(lines[end + 1..].iter().map(|l| l.to_string()));
    if start == 0 {
        while kept.first().is_some_and(|l| l.trim().is_empty()) {
            kept.remove(0);
        }
    }
    Some(join(kept))
}

/// Replace the contents of a block. None if there is no such block.
pub fn replace_block(text: &str, name: &str, content: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (start, end) = block_range(&lines, name)?;
    let existing = block_name(lines[start]).unwrap_or(name).to_string();
    let mut out: Vec<String> =
        lines[..start].iter().map(|l| l.to_string()).collect();
    out.extend(block(&existing, content));
    out.extend(lines[end + 1..].iter().map(|l| l.to_string()));
    Some(join(out))
}

/// Append patterns not already in the text, under a comment.
pub fn add_lines(
    text: &str,
    comment: &str,
    patterns: &[String],
) -> (String, Vec<String>) {
    let existing: Vec<&str> = text.lines().map(str::trim).collect();
    let mut added: Vec<String> = Vec::new();
    for pattern in patterns {
        if !existing.contains(&pattern.as_str()) && !added.contains(pattern) {
            added.push(pattern.clone());
        }
    }
    if added.is_empty() {
        return (text.to_string(), added);
    }
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines.push(comment.to_string());
    lines.extend(added.iter().cloned());
    (join(lines), added)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYTHON: &str = "__pycache__/\n*.pyc\n";
    const NODE: &str = "node_modules/\n";

    #[test]
    fn add_to_empty() {
        assert_eq!(
            add_block("", "Python", PYTHON),
            "### gig: Python ###\n__pycache__/\n*.pyc\n### end gig: Python ###\n"
        );
    }

    #[test]
    fn add_keeps_existing_lines_and_separates_with_one_blank_line() {
        let text = add_block("secret.txt\n\n\n", "Node", NODE);
        assert_eq!(
            text,
            "secret.txt\n\n### gig: Node ###\nnode_modules/\n### end gig: Node ###\n"
        );
    }

    #[test]
    fn blocks_are_listed_in_order() {
        let text = add_block(
            &add_block("", "Python", PYTHON),
            "Global/macOS",
            ".DS_Store\n",
        );
        assert_eq!(blocks(&text), vec!["Python", "Global/macOS"]);
        assert!(has_block(&text, "global/macos"));
        assert!(!has_block(&text, "Node"));
    }

    #[test]
    fn remove_middle_block() {
        let text = add_block(
            &add_block(&add_block("mine\n", "A", "a\n"), "B", "b\n"),
            "C",
            "c\n",
        );
        let removed = remove_block(&text, "b").unwrap();
        assert_eq!(
            removed,
            add_block(&add_block("mine\n", "A", "a\n"), "C", "c\n")
        );
    }

    #[test]
    fn remove_first_block_leaves_no_leading_blank_line() {
        let text = add_block(&add_block("", "A", "a\n"), "B", "b\n");
        assert_eq!(
            remove_block(&text, "A").unwrap(),
            add_block("", "B", "b\n")
        );
    }

    #[test]
    fn remove_only_block_leaves_empty_file() {
        assert_eq!(remove_block(&add_block("", "A", "a\n"), "A").unwrap(), "");
    }

    #[test]
    fn remove_missing_block() {
        assert!(remove_block("a\n", "A").is_none());
        assert!(remove_block("### gig: A ###\nno end marker\n", "A").is_none());
    }

    #[test]
    fn replace_block_keeps_surroundings() {
        let text = add_block(&add_block("mine\n", "A", "old\n"), "B", "b\n");
        let replaced = replace_block(&text, "a", "new\nnewer\n").unwrap();
        assert_eq!(
            replaced,
            add_block(&add_block("mine\n", "A", "new\nnewer\n"), "B", "b\n")
        );
    }

    #[test]
    fn add_lines_skips_existing_and_duplicates() {
        let (text, added) = add_lines(
            "/build\n",
            "# untracked",
            &["/build".to_string(), "/tmp".to_string(), "/tmp".to_string()],
        );
        assert_eq!(added, vec!["/tmp"]);
        assert_eq!(text, "/build\n\n# untracked\n/tmp\n");
        let (same, none) =
            add_lines(&text, "# untracked", &["/tmp".to_string()]);
        assert!(none.is_empty());
        assert_eq!(same, text);
    }
}
