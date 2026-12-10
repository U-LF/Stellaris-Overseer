//! Loading game script files (`common/**.txt`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use stellaris_core::clausewitz::{parse_document, Block, Node};

/// `@name = value` definitions from common/scripted_variables plus a file's
/// own top-level `@vars`.
#[derive(Debug, Clone, Default)]
pub struct ScriptVars {
    vars: HashMap<String, String>,
}

impl ScriptVars {
    pub fn load_global(game: &Path, warnings: &mut Vec<String>) -> Self {
        let mut v = ScriptVars::default();
        for (path, doc) in load_dir(&game.join("common").join("scripted_variables"), warnings) {
            let _ = path;
            v.absorb(&doc);
        }
        v
    }

    pub fn absorb(&mut self, doc: &Block) {
        for f in &doc.fields {
            if f.key.starts_with('@') {
                if let Some(s) = f.value.as_str() {
                    self.vars.insert(f.key.clone(), s.to_string());
                }
            }
        }
    }

    pub fn with_local(&self, doc: &Block) -> ScriptVars {
        let mut v = self.clone();
        v.absorb(doc);
        v
    }

    /// Resolves `@var` (recursively) and plain numbers.
    pub fn number(&self, raw: &str) -> Option<f64> {
        let mut cur = raw.trim().to_string();
        for _ in 0..8 {
            if let Ok(n) = cur.parse::<f64>() {
                return Some(n);
            }
            if cur.starts_with('@') && !cur.starts_with("@[") {
                cur = self.vars.get(&cur)?.clone();
            } else {
                return None;
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.vars.len()
    }
    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }
}

/// Parses every .txt in `dir` (sorted by file name). Files that fail to
/// parse are reported in `warnings` and skipped.
pub fn load_dir(dir: &Path, warnings: &mut Vec<String>) -> Vec<(PathBuf, Block)> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt")))
            .collect(),
        Err(_) => {
            warnings.push(format!("folder not found: {}", dir.display()));
            return Vec::new();
        }
    };
    files.sort();
    // README files in common/ are documentation, not script.
    files.retain(|p| {
        !p.file_name()
            .is_some_and(|n| n.to_string_lossy().to_ascii_uppercase().contains("README"))
    });
    let mut out = Vec::new();
    for f in files {
        match std::fs::read(&f) {
            Ok(bytes) => match parse_document(&bytes) {
                Ok(doc) => out.push((f, doc)),
                Err(e) => {
                    // Parse entry by entry so one unsupported construct only
                    // costs that entry, not the whole file.
                    let (doc, skipped) = parse_entries(&bytes);
                    if doc.fields.is_empty() && doc.items.is_empty() {
                        warnings.push(format!("could not parse {}: {e}", f.display()));
                    } else {
                        if !skipped.is_empty() {
                            warnings.push(format!(
                                "{}: skipped unparsable entries: {}",
                                f.display(),
                                skipped.join(", ")
                            ));
                        }
                        out.push((f, doc));
                    }
                }
            },
            Err(e) => warnings.push(format!("could not read {}: {e}", f.display())),
        }
    }
    out
}

/// Parses each top-level entry on its own; returns the merged document and
/// the keys of entries that failed.
fn parse_entries(bytes: &[u8]) -> (Block, Vec<String>) {
    let mut doc = Block::default();
    let mut skipped = Vec::new();
    let data = bytes
        .strip_prefix(&[0xEFu8, 0xBB, 0xBF][..])
        .unwrap_or(bytes);
    let Ok(entries) = stellaris_core::clausewitz::scan_entries(data, 0..data.len()) else {
        return (doc, skipped);
    };
    for e in entries {
        let slice = &data[e.key.start.min(e.value.start)..e.value.end];
        match parse_document(slice) {
            Ok(part) => {
                doc.fields.extend(part.fields);
                doc.items.extend(part.items);
            }
            Err(_) => skipped.push(String::from_utf8_lossy(&data[e.key.clone()]).to_string()),
        }
    }
    (doc, skipped)
}

/// Top-level `key = { ... }` definitions of a document (skipping `@vars`).
pub fn definitions(doc: &Block) -> impl Iterator<Item = (&str, &Block)> {
    doc.fields
        .iter()
        .filter(|f| !f.key.starts_with('@'))
        .filter_map(|f| match &f.value {
            Node::Block(b) => Some((f.key.as_str(), b)),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_vars() {
        let doc = parse_document(b"@a = 100\n@b = @a\nx = { cost = @b }").unwrap();
        let v = ScriptVars::default().with_local(&doc);
        assert_eq!(v.number("@b"), Some(100.0));
        assert_eq!(v.number("25"), Some(25.0));
        assert_eq!(v.number("@missing"), None);
        assert_eq!(definitions(&doc).count(), 1);
    }
}
