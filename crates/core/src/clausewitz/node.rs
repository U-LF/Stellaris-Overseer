//! A small owned tree for Clausewitz text, built from jomini's token tape.
//!
//! Blocks can hold `key = value` fields and bare items at the same time
//! (e.g. `{ 1 2 3 }`, `{ { a=1 } { a=2 } }` or mixed containers), so a
//! [`Block`] keeps both, each in source order.

use jomini::{TextTape, TextToken};

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Scalar(Scalar),
    Block(Block),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scalar {
    pub text: String,
    pub quoted: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    /// `rgb` in `color = rgb { 1 2 3 }`.
    pub header: Option<String>,
    pub fields: Vec<Field>,
    pub items: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub key: String,
    /// "=" for normal assignments, or "<", ">=", "!=", "?=" ...
    pub op: &'static str,
    pub value: Node,
}

#[derive(Debug, thiserror::Error)]
#[error("clausewitz parse error: {0}")]
pub struct ParseError(pub String);

/// Parses a whole document (a sequence of fields).
pub fn parse_document(data: &[u8]) -> Result<Block, ParseError> {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let tape = TextTape::from_slice(data).map_err(|e| ParseError(e.to_string()))?;
    let tokens = tape.tokens();
    Ok(convert_body(tokens, 0, tokens.len(), false))
}

/// Parses a single value such as `{ ... }` or `"text"` by wrapping it as
/// `v = <value>`.
pub fn parse_value(value: &[u8]) -> Result<Node, ParseError> {
    let mut buf = Vec::with_capacity(value.len() + 2);
    buf.extend_from_slice(b"v=");
    buf.extend_from_slice(value);
    let doc = parse_document(&buf)?;
    doc.fields
        .into_iter()
        .next()
        .map(|f| f.value)
        .ok_or_else(|| ParseError("empty value".into()))
}

fn scalar_of(tok: &TextToken) -> Option<Scalar> {
    match tok {
        TextToken::Unquoted(s) | TextToken::Parameter(s) | TextToken::UndefinedParameter(s) => {
            Some(Scalar {
                text: decode(s.as_bytes()),
                quoted: false,
            })
        }
        TextToken::Quoted(s) => Some(Scalar {
            text: unescape(&decode(s.as_bytes())),
            quoted: true,
        }),
        TextToken::Operator(op) => Some(Scalar {
            text: op.symbol().to_string(),
            quoted: false,
        }),
        _ => None,
    }
}

fn decode(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        // Older files can be Windows-1252; fall back byte-wise.
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn next_index(tokens: &[TextToken], i: usize) -> usize {
    match tokens[i] {
        TextToken::Object { end, .. } | TextToken::Array { end, .. } => end + 1,
        TextToken::Header(_) | TextToken::QuotedHeader(_) => next_index(tokens, i + 1),
        _ => i + 1,
    }
}

fn convert_value(tokens: &[TextToken], i: usize) -> (Node, usize) {
    match &tokens[i] {
        TextToken::Object { end, .. } => (
            Node::Block(convert_body(tokens, i + 1, *end, false)),
            end + 1,
        ),
        TextToken::Array { end, .. } => (
            Node::Block(convert_body(tokens, i + 1, *end, true)),
            end + 1,
        ),
        TextToken::Header(s) | TextToken::QuotedHeader(s) => {
            let header = decode(s.as_bytes());
            if i + 1 < tokens.len() {
                let (inner, next) = convert_value(tokens, i + 1);
                let mut block = match inner {
                    Node::Block(b) => b,
                    scalar @ Node::Scalar(_) => Block {
                        items: vec![scalar],
                        ..Default::default()
                    },
                };
                block.header = Some(header);
                (Node::Block(block), next)
            } else {
                (
                    Node::Scalar(Scalar {
                        text: header,
                        quoted: false,
                    }),
                    i + 1,
                )
            }
        }
        tok => match scalar_of(tok) {
            Some(s) => (Node::Scalar(s), i + 1),
            None => (
                Node::Scalar(Scalar {
                    text: String::new(),
                    quoted: false,
                }),
                i + 1,
            ),
        },
    }
}

/// Converts tokens in `[start, end)`. `as_array` means values come first.
fn convert_body(tokens: &[TextToken], start: usize, end: usize, as_array: bool) -> Block {
    let mut block = Block::default();
    let mut i = start;
    let mut values_mode = as_array;
    while i < end {
        if matches!(tokens[i], TextToken::MixedContainer) {
            values_mode = true;
            i += 1;
            continue;
        }
        if matches!(tokens[i], TextToken::End(_)) {
            i += 1;
            continue;
        }
        if values_mode {
            // Mixed containers encode `k = v` as scalar, Operator, value.
            if i + 2 <= end {
                if let (Some(key), Some(TextToken::Operator(op))) =
                    (scalar_of(&tokens[i]), tokens.get(i + 1))
                {
                    if !matches!(tokens[i], TextToken::Operator(_)) && i + 2 < end {
                        let (value, next) = convert_value(tokens, i + 2);
                        block.fields.push(Field {
                            key: key.text,
                            op: op.symbol(),
                            value,
                        });
                        i = next;
                        continue;
                    }
                }
            }
            let (v, next) = convert_value(tokens, i);
            block.items.push(v);
            i = next;
            continue;
        }
        let key = match scalar_of(&tokens[i]) {
            Some(k) => k.text,
            None => {
                // A block where a key was expected: keep it as an item.
                let (v, next) = convert_value(tokens, i);
                block.items.push(v);
                i = next;
                continue;
            }
        };
        let mut j = i + 1;
        let mut op = "=";
        if let Some(TextToken::Operator(o)) = tokens.get(j) {
            op = o.symbol();
            j += 1;
        }
        if j >= end {
            block.items.push(Node::Scalar(Scalar {
                text: key,
                quoted: false,
            }));
            break;
        }
        let (value, next) = convert_value(tokens, j);
        block.fields.push(Field { key, op, value });
        i = next.max(next_index(tokens, j));
    }
    block
}

impl Node {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Node::Scalar(s) => Some(&s.text),
            _ => None,
        }
    }
    pub fn as_block(&self) -> Option<&Block> {
        match self {
            Node::Block(b) => Some(b),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        self.as_str().and_then(|s| s.parse().ok())
    }
    pub fn as_i64(&self) -> Option<i64> {
        self.as_str().and_then(|s| {
            s.parse::<i64>()
                .ok()
                .or_else(|| s.parse::<f64>().ok().map(|f| f as i64))
        })
    }
    pub fn as_u64(&self) -> Option<u64> {
        self.as_str().and_then(|s| s.parse().ok())
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self.as_str()? {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        }
    }
    /// `none` is how saves mark a deleted database entry.
    pub fn is_none_marker(&self) -> bool {
        self.as_str() == Some("none")
    }
}

impl Block {
    pub fn get(&self, key: &str) -> Option<&Node> {
        self.fields.iter().find(|f| f.key == key).map(|f| &f.value)
    }
    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.fields
            .iter()
            .filter(move |f| f.key == key)
            .map(|f| &f.value)
    }
    pub fn has(&self, key: &str) -> bool {
        self.fields.iter().any(|f| f.key == key)
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Node::as_str)
    }
    pub fn string(&self, key: &str) -> Option<String> {
        self.str(key).map(str::to_string)
    }
    pub fn f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(Node::as_f64)
    }
    pub fn i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Node::as_i64)
    }
    pub fn u64(&self, key: &str) -> Option<u64> {
        self.get(key).and_then(Node::as_u64)
    }
    pub fn bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Node::as_bool)
    }
    pub fn block(&self, key: &str) -> Option<&Block> {
        self.get(key).and_then(Node::as_block)
    }
    /// Follows a path of keys through nested blocks.
    pub fn path(&self, keys: &[&str]) -> Option<&Node> {
        let (last, init) = keys.split_last()?;
        let mut b = self;
        for k in init {
            b = b.block(k)?;
        }
        b.get(last)
    }
    pub fn path_block(&self, keys: &[&str]) -> Option<&Block> {
        self.path(keys).and_then(Node::as_block)
    }
    pub fn items_str(&self) -> Vec<&str> {
        self.items.iter().filter_map(Node::as_str).collect()
    }
    pub fn items_u64(&self) -> Vec<u64> {
        self.items.iter().filter_map(Node::as_u64).collect()
    }
    pub fn items_f64(&self) -> Vec<f64> {
        self.items.iter().filter_map(Node::as_f64).collect()
    }
    pub fn item_blocks(&self) -> impl Iterator<Item = &Block> {
        self.items.iter().filter_map(Node::as_block)
    }
    /// All `key = number` fields (e.g. a resource table).
    pub fn number_fields(&self) -> Vec<(String, f64)> {
        self.fields
            .iter()
            .filter_map(|f| f.value.as_f64().map(|v| (f.key.clone(), v)))
            .collect()
    }
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_fields_and_items() {
        let b =
            parse_document(br#"a=1 b={ 1 2 3 } c={ x="y z" n=2.5 } d={ { k=1 } { k=2 } } e=none"#)
                .unwrap();
        assert_eq!(b.i64("a"), Some(1));
        assert_eq!(b.block("b").unwrap().items_u64(), vec![1, 2, 3]);
        assert_eq!(b.path(&["c", "x"]).unwrap().as_str(), Some("y z"));
        assert_eq!(b.path(&["c", "n"]).unwrap().as_f64(), Some(2.5));
        let ks: Vec<i64> = b
            .block("d")
            .unwrap()
            .item_blocks()
            .map(|x| x.i64("k").unwrap())
            .collect();
        assert_eq!(ks, vec![1, 2]);
        assert!(b.get("e").unwrap().is_none_marker());
    }

    #[test]
    fn repeated_keys_keep_order() {
        let b = parse_document(b"technology=\"a\" level=1 technology=\"b\" level=3").unwrap();
        let t: Vec<&str> = b.get_all("technology").filter_map(Node::as_str).collect();
        let l: Vec<i64> = b.get_all("level").filter_map(Node::as_i64).collect();
        assert_eq!(t, vec!["a", "b"]);
        assert_eq!(l, vec![1, 3]);
    }

    #[test]
    fn empty_blocks_and_dates_with_space() {
        let b = parse_document(b"x={ } kill_pop=\t\t\"0.01.01\"").unwrap();
        assert!(b.block("x").unwrap().is_empty());
        assert_eq!(b.str("kill_pop"), Some("0.01.01"));
    }

    #[test]
    fn mixed_container() {
        let b = parse_document(b"levels={ 10 0=1 1=2 }").unwrap();
        let l = b.block("levels").unwrap();
        assert_eq!(l.items_u64(), vec![10]);
        assert_eq!(l.i64("0"), Some(1));
        assert_eq!(l.i64("1"), Some(2));
    }

    #[test]
    fn operators_and_headers() {
        let b = parse_document(b"a >= 3 color = rgb { 1 2 3 }").unwrap();
        assert_eq!(b.fields[0].op, ">=");
        let c = b.block("color").unwrap();
        assert_eq!(c.header.as_deref(), Some("rgb"));
        assert_eq!(c.items_u64(), vec![1, 2, 3]);
    }

    #[test]
    fn parse_value_wraps() {
        let v = parse_value(b"{ type=\"x\" level=8 }").unwrap();
        assert_eq!(v.as_block().unwrap().i64("level"), Some(8));
        let s = parse_value(b"\"quoted \\\"name\\\"\"").unwrap();
        assert_eq!(s.as_str(), Some("quoted \"name\""));
    }
}
