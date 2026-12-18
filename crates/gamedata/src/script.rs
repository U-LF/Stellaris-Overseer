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

/// `b` with every `inline_script` replaced by the script's own entries, as the
/// game does when it loads a file: `inline_script = "jobs/x"` or
/// `inline_script = { script = jobs/x NAME = value }`, read from
/// `common/inline_scripts/<script>.txt` with `$NAME$` (or `$NAME|default$`)
/// filled in and `[[NAME] ... ]` kept only when NAME is given (`[[!NAME] ... ]`
/// only when it is not). A script that can't be read is left out.
pub fn expand_inline(b: &Block, common: &Path) -> Block {
    expand_depth(b, common, 0)
}

fn expand_depth(b: &Block, common: &Path, depth: u8) -> Block {
    let mut out = Block {
        header: b.header.clone(),
        fields: Vec::with_capacity(b.fields.len()),
        items: b.items.clone(),
    };
    for f in &b.fields {
        if f.key == "inline_script" {
            if depth < 8 {
                if let Some(doc) = inline_doc(&f.value, common) {
                    let e = expand_depth(&doc, common, depth + 1);
                    out.fields.extend(e.fields);
                    out.items.extend(e.items);
                }
            }
            continue;
        }
        let value = match &f.value {
            Node::Block(inner) => Node::Block(expand_depth(inner, common, depth)),
            v => v.clone(),
        };
        out.fields.push(stellaris_core::clausewitz::Field {
            key: f.key.clone(),
            op: f.op,
            value,
        });
    }
    out
}

fn inline_doc(v: &Node, common: &Path) -> Option<Block> {
    let (script, params): (String, Vec<(String, String)>) = match v {
        Node::Scalar(s) => (s.text.clone(), Vec::new()),
        Node::Block(b) => (
            b.string("script")?,
            b.fields
                .iter()
                .filter(|f| f.key != "script")
                .filter_map(|f| f.value.as_str().map(|x| (f.key.clone(), x.to_string())))
                .collect(),
        ),
    };
    let path = common
        .join("inline_scripts")
        .join(format!("{}.txt", script.trim_matches('"')));
    let raw = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(raw.strip_prefix(&[0xEFu8, 0xBB, 0xBF][..]).unwrap_or(&raw));
    let text = fill_params(&optional_sections(&text, &params), &params);
    parse_document(text.as_bytes()).ok()
}

/// `$NAME$` → the value given for NAME; `$NAME|default$` → the value, or the default.
fn fill_params(text: &str, params: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('$') {
            Some(j)
                if after[..j].chars().all(|c| {
                    c.is_ascii_alphanumeric()
                        || c == '_'
                        || c == '|'
                        || c == '.'
                        || c == '@'
                        || c == '-'
                }) && j > 0 =>
            {
                let inner = &after[..j];
                let (name, default) = match inner.split_once('|') {
                    Some((n, d)) => (n, Some(d)),
                    None => (inner, None),
                };
                match params.iter().find(|(k, _)| k == name) {
                    Some((_, v)) => out.push_str(v),
                    None => out.push_str(default.unwrap_or("")),
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('$');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `[[NAME] ... ]` kept when NAME is given, `[[!NAME] ... ]` when it is not
/// (nested brackets inside a section are matched).
fn optional_sections(text: &str, params: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("[[") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(close) = after.find(']') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let cond = &after[..close];
        let (neg, name) = match cond.strip_prefix('!') {
            Some(n) => (true, n),
            None => (false, cond),
        };
        let body_start = &after[close + 1..];
        // the section ends at the `]` that balances the opening `[[`
        let mut depth = 1i32;
        let mut end = None;
        for (k, ch) in body_start.char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            out.push_str(&rest[i..]);
            return out;
        };
        let given = params.iter().any(|(k, _)| k == name);
        if given != neg {
            out.push_str(&optional_sections(&body_start[..end], params));
        }
        rest = &body_start[end + 1..];
    }
    out.push_str(rest);
    out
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
    fn fills_inline_script_parameters() {
        let p = vec![("ETHIC".to_string(), "militarist".to_string())];
        assert_eq!(
            fill_params("a = $ETHIC$ b = $MISSING|7$ c = $X$", &p),
            "a = militarist b = 7 c = "
        );
        assert_eq!(fill_params("cost = 5$", &p), "cost = 5$");
        assert_eq!(
            optional_sections(
                "x = 1 [[ETHIC] y = 2 ] [[!ETHIC] z = 3 ] [[OTHER] w = { v = 4 } ]",
                &p
            ),
            "x = 1  y = 2   "
        );
    }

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
