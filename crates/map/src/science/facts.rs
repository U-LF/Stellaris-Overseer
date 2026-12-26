//! What each find pays, in our own words. Events decide that, and the app never reads
//! them, so this is our own data: every entry was traced through the 4.6.2 game files.
//! `src` in the files names the events it was read from.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Fact {
    /// Best first.
    pub pays: Vec<Prize>,
    /// The game rolls between them, or a choice decides which one it is.
    pub one_of: bool,
    /// 4 must have, 3 great, 2 good, 1 small, 0 not worth it.
    pub w: u8,
    pub line: String,
    /// (short tag, why)
    pub warn: Option<(String, String)>,
    /// (what to choose, what it gives, take this one)
    pub pick: Vec<(String, String, bool)>,
    /// The dig this one opens when it is done.
    pub next: Option<String>,
    /// A project that needs a science ship on the spot.
    pub ship: bool,
    /// Relics: what owning it does, what using it does, its price, and the years between.
    pub passive: Vec<String>,
    #[serde(rename = "use")]
    pub using: String,
    pub cost: BTreeMap<String, f64>,
    pub years: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Prize {
    /// lump, amount, month, relic, tech, buff, other
    pub t: String,
    pub r: String,
    pub k: String,
    pub s: String,
    pub n: Option<[f64; 2]>,
    pub months: Option<[f64; 2]>,
    pub min: Option<f64>,
    pub station: bool,
    pub years: Option<Years>,
    pub p: Option<f64>,
    pub or: bool,
    pub c: Option<f64>,
    #[serde(rename = "where")]
    pub place: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
pub enum Years {
    One(f64),
    Range([f64; 2]),
}

#[derive(Debug, Default)]
pub struct Facts {
    pub digs: BTreeMap<String, Fact>,
    pub anomalies: BTreeMap<String, Fact>,
    pub rifts: BTreeMap<String, Fact>,
    pub projects: BTreeMap<String, Fact>,
    pub actions: BTreeMap<String, Fact>,
    pub relics: BTreeMap<String, Fact>,
}

/// The built-in data, read once.
pub fn facts() -> &'static Facts {
    static F: OnceLock<Facts> = OnceLock::new();
    F.get_or_init(|| {
        let read = |s: &str| serde_json::from_str(s).expect("built-in science data");
        Facts {
            digs: read(include_str!("../../data/science/digs.json")),
            anomalies: read(include_str!("../../data/science/anomalies.json")),
            rifts: read(include_str!("../../data/science/rifts.json")),
            projects: read(include_str!("../../data/science/projects.json")),
            actions: read(include_str!("../../data/science/actions.json")),
            relics: read(include_str!("../../data/science/relics.json")),
        }
    })
}

/// "2,700", "25,000": two figures are as exact as a sum months away can be.
pub fn about(v: f64) -> String {
    if v.abs() < 1.0 {
        return "0".into();
    }
    let p = 10f64.powf(v.abs().log10().floor() - 1.0).max(1.0);
    commas((v / p).round() * p)
}

pub fn commas(v: f64) -> String {
    let n = v.round().abs() as i64;
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            o.push(',');
        }
        o.push(c);
    }
    if v.round() < 0.0 {
        o.insert(0, '-');
    }
    o
}

/// "250 to 1,250", or one number when both are the same.
pub fn between(a: f64, b: f64, f: impl Fn(f64) -> String) -> String {
    let (x, y) = (f(a), f(b));
    if x == y {
        x
    } else {
        format!("{x} to {y}")
    }
}

/// A chance in words.
pub fn chance(c: f64) -> String {
    for (v, w) in [
        (0.1, "one time in ten"),
        (0.125, "one time in eight"),
        (0.17, "one time in six"),
        (0.2, "one time in five"),
        (0.25, "one time in four"),
        (0.3, "three times in ten"),
        (0.33, "one time in three"),
        (0.4, "two times in five"),
        (0.5, "half the time"),
        (0.6, "three times in five"),
        (0.67, "two times in three"),
        (0.7, "seven times in ten"),
        (0.75, "three times in four"),
        (0.8, "four times in five"),
        (0.9, "nine times in ten"),
    ] {
        if (c - v).abs() < 0.0101 {
            return w.into();
        }
    }
    format!("{}% of the time", (c * 100.0).round().max(1.0))
}

/// A length of time: months, then years and months, the same everywhere.
pub fn per(months: f64) -> String {
    let n = months.round() as i64;
    if n < 1 {
        "under a month".into()
    } else if n < 24 {
        format!("{n} {}", if n == 1 { "month" } else { "months" })
    } else if n % 12 == 0 {
        format!("{} yr", n / 12)
    } else {
        format!("{} yr {} mo", n / 12, n % 12)
    }
}

pub fn first_up(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// "the Debris Belt" → "the Debris Belt", "The Library" → "the Library", "Frozen Complex"
/// stays: names start sentences with "The" but sit inside them with "the".
pub fn inside(n: &str) -> String {
    match n.strip_prefix("The ") {
        Some(r) => format!("the {r}"),
        None => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_like_the_rest_of_the_app() {
        assert_eq!(about(2688.0), "2,700");
        assert_eq!(about(8.0), "8");
        assert_eq!(about(144.0), "140");
        assert_eq!(commas(1234567.0), "1,234,567");
        assert_eq!(between(8.0, 8.0, about), "8");
        assert_eq!(between(250.0, 1250.0, commas), "250 to 1,250");
        assert_eq!(chance(0.33), "one time in three");
        assert_eq!(chance(0.45), "45% of the time");
        assert_eq!(per(0.4), "under a month");
        assert_eq!(per(1.2), "1 month");
        assert_eq!(per(24.0), "2 yr");
        assert_eq!(per(29.6), "2 yr 6 mo");
        assert_eq!(inside("The Library"), "the Library");
    }
}
