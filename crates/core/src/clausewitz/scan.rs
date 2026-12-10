//! A fast, allocation-light splitter for Clausewitz text.
//!
//! The gamestate is tens of MB. Instead of tokenising all of it, we only find
//! the byte ranges of entries at one nesting level (`key = value` or
//! `key = { ... }`). Individual entries are then parsed with jomini on demand.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    /// Byte range of the key (empty for bare values in arrays).
    pub key: Range<usize>,
    /// Byte range of the value; for blocks this includes the braces.
    pub value: Range<usize>,
    pub is_block: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unbalanced braces: block opened at byte {open} is never closed")]
pub struct ScanError {
    pub open: usize,
}

#[inline]
fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0B | 0x0C)
}

#[inline]
fn is_delim(c: u8) -> bool {
    is_ws(c) || matches!(c, b'=' | b'{' | b'}' | b'<' | b'>' | b'!' | b'"')
}

#[inline]
fn skip_ws_comments(data: &[u8], mut i: usize, end: usize) -> usize {
    while i < end {
        let c = data[i];
        if is_ws(c) {
            i += 1;
        } else if c == b'#' {
            while i < end && data[i] != b'\n' {
                i += 1;
            }
        } else {
            break;
        }
    }
    i
}

/// Returns the index one past the closing quote of a string starting at `i`.
#[inline]
fn skip_string(data: &[u8], i: usize, end: usize) -> usize {
    let mut j = i + 1;
    while j < end {
        match data[j] {
            b'\\' => j += 2,
            b'"' => return j + 1,
            _ => j += 1,
        }
    }
    end
}

#[inline]
fn read_token(data: &[u8], i: usize, end: usize) -> usize {
    if data[i] == b'"' {
        return skip_string(data, i, end);
    }
    let mut j = i;
    while j < end && !is_delim(data[j]) {
        j += 1;
    }
    if j == i {
        j + 1
    } else {
        j
    }
}

/// Index of the `}` matching the `{` at `open`.
pub fn match_brace(data: &[u8], open: usize, end: usize) -> Result<usize, ScanError> {
    debug_assert_eq!(data[open], b'{');
    let mut depth = 0usize;
    let mut i = open;
    while i < end {
        match data[i] {
            b'"' => {
                i = skip_string(data, i, end);
                continue;
            }
            b'#' => {
                while i < end && data[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    Err(ScanError { open })
}

/// Splits the entries found directly inside `range`.
pub fn scan_entries(data: &[u8], range: Range<usize>) -> Result<Vec<RawEntry>, ScanError> {
    let end = range.end.min(data.len());
    let mut i = range.start;
    let mut out = Vec::new();
    loop {
        i = skip_ws_comments(data, i, end);
        if i >= end {
            break;
        }
        let c = data[i];
        if c == b'}' {
            i += 1;
            continue;
        }
        if c == b'{' {
            let close = match_brace(data, i, end)?;
            out.push(RawEntry {
                key: i..i,
                value: i..close + 1,
                is_block: true,
            });
            i = close + 1;
            continue;
        }
        let tok_start = i;
        let tok_end = read_token(data, i, end);
        let j = skip_ws_comments(data, tok_end, end);
        if j < end && matches!(data[j], b'=' | b'<' | b'>' | b'!' | b'?') {
            let mut k = j + 1;
            while k < end && matches!(data[k], b'=' | b'<' | b'>') {
                k += 1;
            }
            let v = skip_ws_comments(data, k, end);
            if v >= end {
                out.push(RawEntry {
                    key: tok_start..tok_end,
                    value: v..v,
                    is_block: false,
                });
                break;
            }
            if data[v] == b'{' {
                let close = match_brace(data, v, end)?;
                out.push(RawEntry {
                    key: tok_start..tok_end,
                    value: v..close + 1,
                    is_block: true,
                });
                i = close + 1;
            } else {
                let ve = read_token(data, v, end);
                // `color = rgb { ... }` style headered block
                let w = skip_ws_comments(data, ve, end);
                if data[v] != b'"' && w < end && data[w] == b'{' && !next_is_operator(data, ve, end)
                {
                    let close = match_brace(data, w, end)?;
                    out.push(RawEntry {
                        key: tok_start..tok_end,
                        value: v..close + 1,
                        is_block: true,
                    });
                    i = close + 1;
                } else {
                    out.push(RawEntry {
                        key: tok_start..tok_end,
                        value: v..ve,
                        is_block: false,
                    });
                    i = ve;
                }
            }
        } else {
            out.push(RawEntry {
                key: tok_start..tok_start,
                value: tok_start..tok_end,
                is_block: false,
            });
            i = tok_end;
        }
    }
    Ok(out)
}

fn next_is_operator(data: &[u8], from: usize, end: usize) -> bool {
    let w = skip_ws_comments(data, from, end);
    w < end && data[w] == b'='
}

/// Key text with surrounding quotes removed.
pub fn key_str<'a>(data: &'a [u8], e: &RawEntry) -> &'a str {
    let k = &data[e.key.clone()];
    let k = if k.len() >= 2 && k[0] == b'"' && k[k.len() - 1] == b'"' {
        &k[1..k.len() - 1]
    } else {
        k
    };
    std::str::from_utf8(k).unwrap_or("")
}

/// Scalar value text with surrounding quotes removed.
pub fn scalar_str<'a>(data: &'a [u8], e: &RawEntry) -> &'a str {
    let v = &data[e.value.clone()];
    let v = if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        &v[1..v.len() - 1]
    } else {
        v
    };
    std::str::from_utf8(v).unwrap_or("")
}

/// The byte range inside a block's braces.
pub fn block_body(e: &RawEntry, data: &[u8]) -> Range<usize> {
    let start = data[e.value.clone()]
        .iter()
        .position(|&c| c == b'{')
        .map(|p| e.value.start + p + 1);
    match start {
        Some(s) => s..e.value.end.saturating_sub(1).max(s),
        None => e.value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(src: &str) -> Vec<(String, String, bool)> {
        let d = src.as_bytes();
        scan_entries(d, 0..d.len())
            .unwrap()
            .iter()
            .map(|e| {
                (
                    key_str(d, e).to_string(),
                    String::from_utf8_lossy(&d[e.value.clone()]).to_string(),
                    e.is_block,
                )
            })
            .collect()
    }

    #[test]
    fn splits_top_level() {
        let k = keys("version=\"v4.6.1\"\nplayer=\n{\n\t{ name=\"x\" country=0 }\n}\ntick=2 date=\"2264.06.07\"");
        assert_eq!(k.len(), 4);
        assert_eq!(k[0], ("version".into(), "\"v4.6.1\"".into(), false));
        assert_eq!(k[1].0, "player");
        assert!(k[1].2);
        assert_eq!(k[2], ("tick".into(), "2".into(), false));
        assert_eq!(k[3].1, "\"2264.06.07\"");
    }

    #[test]
    fn handles_braces_in_strings_and_comments() {
        let k = keys("a={ name=\"we{ird}\" # } comment\n b=1 }\nc=none");
        assert_eq!(k.len(), 2);
        assert_eq!(k[1], ("c".into(), "none".into(), false));
    }

    #[test]
    fn escaped_quotes() {
        let k = keys(r#"a="say \"hi\" {" b=2"#);
        assert_eq!(k.len(), 2);
        assert_eq!(k[1].0, "b");
    }

    #[test]
    fn bare_items_and_blocks() {
        let k = keys("1 2 { x=1 } 3");
        assert_eq!(k.len(), 4);
        assert!(k[2].2);
        assert_eq!(k[0].0, "");
    }

    #[test]
    fn unbalanced_is_error() {
        let d = b"a={ b={ }";
        assert!(scan_entries(d, 0..d.len()).is_err());
    }

    #[test]
    fn operators() {
        let k = keys("a >= 3 b<2 c = { }");
        assert_eq!(k[0], ("a".into(), "3".into(), false));
        assert_eq!(k[1], ("b".into(), "2".into(), false));
        assert!(k[2].2);
    }
}
