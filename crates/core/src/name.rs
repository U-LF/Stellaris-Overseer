//! Localisable names as stored in saves.
//!
//! Saves store names as templates, e.g.
//! `name = { key="PLANET_NAME_FORMAT" variables = { { key="PARENT" value={ key="Kiram" } }
//! { key="NUMERAL" value={ key="II" } } } }`. The gamedata crate resolves them
//! against localisation; this type only captures the structure.

use serde::{Deserialize, Serialize};

use crate::clausewitz::{Block, Node};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct NameTemplate {
    pub key: String,
    /// `literal = yes`: the key is the text itself, not a localisation key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub literal: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<(String, NameTemplate)>,
}

impl NameTemplate {
    pub fn key(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            literal: false,
            variables: Vec::new(),
        }
    }

    pub fn literal(text: impl Into<String>) -> Self {
        Self {
            key: text.into(),
            literal: true,
            variables: Vec::new(),
        }
    }

    /// Reads a name node: a block with `key`/`variables`, a leader name block
    /// with `full_names`, or a plain string.
    pub fn from_node(node: &Node) -> Option<Self> {
        match node {
            Node::Scalar(s) => Some(Self::literal(s.text.clone())),
            Node::Block(b) => Self::from_block(b),
        }
    }

    pub fn from_block(b: &Block) -> Option<Self> {
        if let Some(full) = b.block("full_names") {
            return Self::from_block(full);
        }
        let key = b.string("key")?;
        let literal = b.bool("literal").unwrap_or(false);
        let mut variables = Vec::new();
        if let Some(vars) = b.block("variables") {
            for v in vars.item_blocks() {
                if let (Some(k), Some(val)) = (v.string("key"), v.get("value")) {
                    if let Some(t) = Self::from_node(val) {
                        variables.push((k, t));
                    }
                }
            }
        }
        Some(Self {
            key,
            literal,
            variables,
        })
    }

    pub fn var(&self, name: &str) -> Option<&NameTemplate> {
        self.variables
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clausewitz::parse_value;

    #[test]
    fn reads_nested_template() {
        let n = parse_value(br#"{ key="PLANET_NAME_FORMAT" variables= { { key="PARENT" value= { key="Canopus" } } { key="NUMERAL" value= { key="I" literal=yes } } } }"#).unwrap();
        let t = NameTemplate::from_node(&n).unwrap();
        assert_eq!(t.key, "PLANET_NAME_FORMAT");
        assert_eq!(t.var("PARENT").unwrap().key, "Canopus");
        assert!(t.var("NUMERAL").unwrap().literal);
    }

    #[test]
    fn reads_leader_full_names() {
        let n = parse_value(br#"{ full_names= { key="%LEADER_2%" variables= { { key="1" value= { key="HUMAN2_CHR_Gerardo" } } { key="2" value= { key="HUMAN2_CHR_Ruiz" } } } } use_full_regnal_name=yes }"#).unwrap();
        let t = NameTemplate::from_node(&n).unwrap();
        assert_eq!(t.key, "%LEADER_2%");
        assert_eq!(t.variables.len(), 2);
    }
}
