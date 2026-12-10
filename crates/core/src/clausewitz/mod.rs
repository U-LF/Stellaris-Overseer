//! Clausewitz text helpers: a fast entry splitter and an owned tree built
//! from jomini's token tape.

pub mod node;
pub mod scan;

pub use node::{parse_document, parse_value, Block, Field, Node, ParseError, Scalar};
pub use scan::{block_body, key_str, match_brace, scalar_str, scan_entries, RawEntry, ScanError};
