//! The parts of `docs/` that a text scan can keep honest (v2.1 plan F12).
//!
//! The documents are read by people and agents deciding what to do next, and
//! they rot quietly: a moved file leaves a dead link, a new decision record
//! never reaches the index. Neither shows up in a build, so they are checked
//! here instead of by whoever happens to notice.
//!
//! * every relative link in the repository's own Markdown points at a file
//!   that exists (the `#anchor` is not checked: GitHub's slug rules for
//!   Japanese headings are not worth reimplementing). Links into `src/` and
//!   `examples/` are left alone: the documents of past versions are records
//!   and are not rewritten when code moves;
//! * every ADR (Architecture Decision Record) is in `docs/decisions-index.md`
//!   exactly once, and the index names no ADR that is not there.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

const INDEX: &str = "docs/decisions-index.md";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn relative(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn files_under(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_under(&path, extension));
        } else if path.extension().is_some_and(|ext| ext == extension) {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", relative(path)))
}

/// The documents at the root of the repository, and everything in `docs/`.
/// Named rather than listed from disk: a stray note in a working copy is not
/// the repository's.
fn documents() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = ["AGENTS.md", "CHANGELOG.md", "README.md", "README.ja.md"]
        .iter()
        .map(|name| root().join(name))
        .collect();
    files.extend(files_under(&root().join("docs"), "md"));
    files
}

/// The targets of the inline links on one line, with code spans removed
/// first — `` `[a](b)` `` is an example of a link, not one.
fn link_targets(line: &str) -> Vec<String> {
    let prose: String = line.split('`').step_by(2).collect::<Vec<_>>().join(" ");
    prose
        .match_indices("](")
        .filter_map(|(at, open)| {
            let rest = &prose[at + open.len()..];
            rest.find(')').map(|end| rest[..end].to_owned())
        })
        .collect()
}

/// Resolves `..` by name alone, so a path that leaves the repository can be
/// told apart without asking the disk.
fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// The file a link points at, or `None` when it is not one this checks:
/// another site, another repository, or source code.
fn linked_file(from: &Path, target: &str) -> Option<PathBuf> {
    let target = target.split('#').next().unwrap_or_default();
    if target.is_empty() || target.contains("://") || target.starts_with("mailto:") {
        return None;
    }
    let file = normalized(&from.parent()?.join(target.replace("%20", " ")));
    let inside = file.strip_prefix(root()).ok()?;
    let is_code = inside.starts_with("src") || inside.starts_with("examples");
    (!is_code).then_some(file)
}

#[test]
fn relative_links_point_at_files() {
    let mut problems = Vec::new();
    for document in documents() {
        let mut fenced = false;
        for (index, line) in read(&document).lines().enumerate() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            for target in link_targets(line) {
                if linked_file(&document, &target).is_some_and(|file| !file.exists()) {
                    problems.push(format!(
                        "{}:{}: `{target}` does not exist",
                        relative(&document),
                        index + 1
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

/// ADR number → repository-relative path, for every record on disk.
fn records() -> BTreeMap<String, String> {
    files_under(&root().join("docs"), "md")
        .into_iter()
        .filter(|path| path.parent().is_some_and(|dir| dir.ends_with("decisions")))
        .map(|path| {
            let name = relative(&path);
            let number = name.rsplit('/').next().unwrap_or_default()[..4].to_owned();
            (number, name)
        })
        .collect()
}

#[test]
fn the_index_lists_every_decision_record_once() {
    let index = root().join(INDEX);
    let mut listed: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in read(&index).lines() {
        // `| [0001](v0.1/decisions/0001-….md) | …`
        let Some(rest) = line.strip_prefix("| [") else {
            continue;
        };
        let number = rest.split(']').next().unwrap_or_default().to_owned();
        let target = link_targets(line).into_iter().next().unwrap_or_default();
        listed
            .entry(number)
            .or_default()
            .push(format!("docs/{target}"));
    }

    let records = records();
    let mut problems = Vec::new();
    for (number, path) in &records {
        match listed.get(number).map(Vec::as_slice) {
            None => problems.push(format!("{path} is not in {INDEX}")),
            Some([one]) if one == path => {}
            Some(rows) => problems.push(format!("{INDEX} lists {number} as {rows:?}, not {path}")),
        }
    }
    for number in listed
        .keys()
        .filter(|number| !records.contains_key(*number))
    {
        problems.push(format!("{INDEX} lists {number}, which does not exist"));
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

/// The scans above pass on an empty list just as happily as on a clean one.
#[test]
fn the_scans_see_what_they_look_for() {
    assert!(records().len() > 90);
    assert_eq!(
        link_targets("see [a](x/y.md#z), `[b](no.md)` and [c](https://example.com)"),
        ["x/y.md#z", "https://example.com"]
    );
    let from = root().join("docs/README.md");
    assert!(linked_file(&from, "https://example.com").is_none());
    assert!(linked_file(&from, "#anchor").is_none());
    assert!(linked_file(&from, "../src/moved.rs").is_none());
    assert!(linked_file(&from, "../../another-repository/x.md").is_none());
    assert!(linked_file(&from, "no-such-file.md").is_some_and(|file| !file.exists()));
}
