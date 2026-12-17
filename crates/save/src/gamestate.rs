//! Indexed access to the gamestate text without parsing all of it.

use std::collections::HashMap;
use std::ops::Range;

use stellaris_core::clausewitz::{
    block_body, key_str, parse_value, scalar_str, scan_entries, Node, RawEntry,
};
use stellaris_core::{OverseerError, Result};

pub struct Gamestate {
    data: Vec<u8>,
    top: Vec<RawEntry>,
    top_index: HashMap<String, Vec<usize>>,
}

impl std::fmt::Debug for Gamestate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gamestate")
            .field("bytes", &self.data.len())
            .field("top_level_keys", &self.top.len())
            .finish()
    }
}

/// A database-style block (`id = { ... }` entries) indexed by key.
pub struct Database<'a> {
    pub path: String,
    data: &'a [u8],
    entries: HashMap<&'a str, Range<usize>>,
    order: Vec<&'a str>,
}

impl Gamestate {
    pub fn new(data: Vec<u8>) -> Result<Self> {
        let top = scan_entries(&data, 0..data.len())
            .map_err(|e| OverseerError::format("gamestate", e.to_string()))?;
        let mut top_index: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, e) in top.iter().enumerate() {
            top_index
                .entry(key_str(&data, e).to_string())
                .or_default()
                .push(i);
        }
        Ok(Self {
            data,
            top,
            top_index,
        })
    }

    pub fn len_bytes(&self) -> usize {
        self.data.len()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    pub fn top_keys(&self) -> impl Iterator<Item = (&str, usize)> {
        self.top
            .iter()
            .map(|e| (key_str(&self.data, e), e.value.len()))
    }

    fn top_entry(&self, key: &str) -> Option<&RawEntry> {
        self.top_index
            .get(key)
            .and_then(|v| v.first())
            .map(|&i| &self.top[i])
    }

    /// Scalar value of a top-level key, e.g. `date`.
    pub fn top_scalar(&self, key: &str) -> Option<&str> {
        let e = self.top_entry(key)?;
        (!e.is_block).then(|| scalar_str(&self.data, e))
    }

    /// Parses a whole top-level value (use only for small blocks).
    pub fn parse_top(&self, key: &str) -> Result<Option<Node>> {
        match self.top_entry(key) {
            None => Ok(None),
            Some(e) => parse_value(&self.data[e.value.clone()])
                .map(Some)
                .map_err(|err| OverseerError::format(key, err.to_string())),
        }
    }

    /// Parses every top-level value written under `key` (keys like `nebula`
    /// repeat once per entry).
    pub fn parse_top_all(&self, key: &str) -> Result<Vec<Node>> {
        let Some(ix) = self.top_index.get(key) else {
            return Ok(Vec::new());
        };
        ix.iter()
            .map(|&i| {
                parse_value(&self.data[self.top[i].value.clone()])
                    .map_err(|err| OverseerError::format(key, err.to_string()))
            })
            .collect()
    }

    /// Finds the entry at `path` (each element a key inside the previous block).
    fn find(&self, path: &[&str]) -> Result<Option<RawEntry>> {
        let Some((first, rest)) = path.split_first() else {
            return Ok(None);
        };
        let Some(mut cur) = self.top_entry(first).cloned() else {
            return Ok(None);
        };
        for (depth, key) in rest.iter().enumerate() {
            if !cur.is_block {
                return Ok(None);
            }
            let body = block_body(&cur, &self.data);
            let entries = scan_entries(&self.data, body)
                .map_err(|e| OverseerError::format(path[..=depth].join("."), e.to_string()))?;
            match entries.into_iter().find(|e| key_str(&self.data, e) == *key) {
                Some(e) => cur = e,
                None => return Ok(None),
            }
        }
        Ok(Some(cur))
    }

    /// Parses the value at `path`. Returns `Ok(None)` if absent.
    pub fn parse_path(&self, path: &[&str]) -> Result<Option<Node>> {
        match self.find(path)? {
            None => Ok(None),
            Some(e) => parse_value(&self.data[e.value.clone()])
                .map(Some)
                .map_err(|err| OverseerError::format(path.join("."), err.to_string())),
        }
    }

    /// [`Gamestate::database`] for a block that older saves don't have: `None`
    /// when it's missing, an error only when it's there but can't be read.
    pub fn optional_database(&self, path: &[&str]) -> Result<Option<Database<'_>>> {
        match self.find(path)? {
            None => Ok(None),
            Some(_) => self.database(path).map(Some),
        }
    }

    /// Indexes the block at `path` as a database (`key = value` entries).
    pub fn database(&self, path: &[&str]) -> Result<Database<'_>> {
        let joined = path.join(".");
        let e = self
            .find(path)?
            .ok_or_else(|| OverseerError::missing(&joined))?;
        if !e.is_block {
            return Err(OverseerError::format(&joined, "expected a block"));
        }
        let body = block_body(&e, &self.data);
        let entries = scan_entries(&self.data, body)
            .map_err(|err| OverseerError::format(&joined, err.to_string()))?;
        let mut map = HashMap::with_capacity(entries.len());
        let mut order = Vec::with_capacity(entries.len());
        for en in &entries {
            let k = key_str(&self.data, en);
            if k.is_empty() {
                continue;
            }
            order.push(k);
            map.entry(k).or_insert(en.value.clone());
        }
        Ok(Database {
            path: joined,
            data: &self.data,
            entries: map,
            order,
        })
    }
}

impl<'a> Database<'a> {
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn keys(&self) -> &[&'a str] {
        &self.order
    }
    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }
    /// Raw bytes of an entry's value.
    pub fn raw(&self, key: &str) -> Option<&'a [u8]> {
        self.entries.get(key).map(|r| &self.data[r.clone()])
    }
    /// Parses one entry. `none` markers (deleted entities) give `Ok(None)`.
    pub fn get(&self, key: impl std::fmt::Display) -> Result<Option<Node>> {
        let key = key.to_string();
        let Some(raw) = self.raw(&key) else {
            return Ok(None);
        };
        let node = parse_value(raw)
            .map_err(|e| OverseerError::format(format!("{}.{}", self.path, key), e.to_string()))?;
        if node.is_none_marker() {
            return Ok(None);
        }
        Ok(Some(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "version=\"v1\"\ndate=\"2264.06.07\"\nplanets=\n{\n\tplanet=\n\t{\n\t\t7=\n\t\t{\n\t\t\tname={ key=\"NAME_Unity\" }\n\t\t\tplanet_size=20\n\t\t}\n\t\t8=none\n\t}\n}\n";

    #[test]
    fn database_lookup() {
        let gs = Gamestate::new(SRC.as_bytes().to_vec()).unwrap();
        assert_eq!(gs.top_scalar("date"), Some("2264.06.07"));
        let db = gs.database(&["planets", "planet"]).unwrap();
        assert_eq!(db.len(), 2);
        let p = db.get(7).unwrap().unwrap();
        assert_eq!(p.as_block().unwrap().i64("planet_size"), Some(20));
        assert!(db.get(8).unwrap().is_none(), "none marker");
        assert!(db.get(9).unwrap().is_none(), "absent");
        assert!(gs.database(&["nope"]).is_err());
        assert!(gs.optional_database(&["nope"]).unwrap().is_none());
        assert_eq!(
            gs.optional_database(&["planets", "planet"])
                .unwrap()
                .map(|d| d.len()),
            Some(2)
        );
        assert!(
            gs.optional_database(&["date"]).is_err(),
            "there, but not a block"
        );
    }

    #[test]
    fn parse_path_nested() {
        let gs = Gamestate::new(SRC.as_bytes().to_vec()).unwrap();
        let n = gs
            .parse_path(&["planets", "planet", "7", "name"])
            .unwrap()
            .unwrap();
        assert_eq!(n.as_block().unwrap().str("key"), Some("NAME_Unity"));
        assert!(gs.parse_path(&["planets", "x"]).unwrap().is_none());
    }
}
