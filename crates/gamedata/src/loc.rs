//! English localisation (`localisation/english/**/*.yml`).
//!
//! The files look like YAML but are line based: ` key:0 "Text with $REF$"`.
//! Text is resolved by substituting `$key$` references and template
//! variables, and by stripping colour codes (`§Y...§!`), icons (`£x£`) and
//! scripted expressions (`[Root.GetName]`).

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stellaris_core::name::NameTemplate;
use stellaris_core::{OverseerError, Result};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Localisation {
    entries: HashMap<String, String>,
}

const MAX_DEPTH: usize = 8;

impl Localisation {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Loads every .yml under `<game>/localisation/english`, then
    /// `localisation/english/replace` (which overrides).
    pub fn load_english(game: &Path) -> Result<Self> {
        let root = game.join("localisation").join("english");
        if !root.is_dir() {
            return Err(OverseerError::GameData(format!(
                "localisation folder not found: {}",
                root.display()
            )));
        }
        let mut files = Vec::new();
        collect_yml(&root, &mut files);
        Self::load_files(files)
    }

    /// The English text of a mod: every `*_l_english.yml` under its `localisation`
    /// folder (mods don't all keep them in `english`). Files that can't be read are skipped.
    pub fn load_mod_english(folder: &Path) -> Self {
        let mut files = Vec::new();
        collect_yml(&folder.join("localisation"), &mut files);
        files.retain(|p| {
            p.file_name().is_some_and(|n| {
                n.to_string_lossy()
                    .to_lowercase()
                    .ends_with("l_english.yml")
            })
        });
        files.retain(|p| std::fs::File::open(p).is_ok());
        Self::load_files(files).unwrap_or_default()
    }

    /// Takes the entries of `other` whose keys aren't here yet; returns how many.
    pub fn add_missing(&mut self, other: Localisation) -> usize {
        let before = self.entries.len();
        for (k, v) in other.entries {
            self.entries.entry(k).or_insert(v);
        }
        self.entries.len() - before
    }

    /// Fills in the names that depend on the ideology the empire adopted (Willpower DLC), as
    /// `GetEthicNoun` and `GetCulturalEnvoyName` do in common/scripted_loc: "Citadel of
    /// [owner.ideology.GetEthicNoun]" is a Citadel of Materialism, and a materialist empire's
    /// cultural envoys are Academy Ships. `kind` is the ideology's type, such as `materialist`
    /// or `xenophobe_militarist`.
    pub fn name_ideology(&mut self, kind: Option<&str>) {
        const NOUNS: [(&str, &str); 8] = [
            ("spiritualist", "spiritualism_cap"),
            ("materialist", "materialism_cap"),
            ("militarist", "militarism_cap"),
            ("pacifist", "pacifism_cap"),
            ("authoritarian", "authoritarianism_cap"),
            ("egalitarian", "egalitarianism_cap"),
            ("xenophobe", "xenophobia_cap"),
            ("xenophile", "xenophilia_cap"),
        ];
        // a xenophobe ideology's type says its second ethic too
        let ethic = kind.and_then(|k| k.split('_').next()).unwrap_or("");
        let noun = (NOUNS.iter())
            .find(|(e, _)| *e == ethic)
            .and_then(|(_, key)| self.text(key))
            .or_else(|| self.text("concept_ideology"))
            .unwrap_or_else(|| "Ideology".to_string());
        let envoy = |plural: &str| {
            let own = format!("cultural_envoy_{ethic}{plural}");
            let key = if self.contains(&own) {
                own
            } else {
                format!("cultural_envoy_default{plural}")
            };
            format!("${key}$")
        };
        let words = [
            ("[owner.ideology.GetEthicNoun]", noun),
            ("[GetCulturalEnvoyName]", envoy("")),
            ("[GetCulturalEnvoyNamePlural]", envoy("_plural")),
        ];
        for v in self.entries.values_mut() {
            for (token, word) in &words {
                if v.contains(token) {
                    *v = v.replace(token, word);
                }
            }
        }
    }

    fn load_files(mut files: Vec<std::path::PathBuf>) -> Result<Self> {
        // Files in a `replace` folder win over normal ones.
        files.sort_by_key(|p| {
            (
                p.components()
                    .any(|c| c.as_os_str().eq_ignore_ascii_case("replace")),
                p.clone(),
            )
        });
        let mut loc = Localisation::default();
        for f in files {
            let bytes = std::fs::read(&f).map_err(|e| OverseerError::io(&f, e))?;
            let text = String::from_utf8_lossy(&bytes);
            loc.parse_into(&text);
        }
        Ok(loc)
    }

    pub fn from_text(text: &str) -> Self {
        let mut l = Localisation::default();
        l.parse_into(text);
        l
    }

    fn parse_into(&mut self, text: &str) {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for line in text.lines() {
            if let Some((k, v)) = parse_line(line) {
                self.entries.insert(k.to_string(), v);
            }
        }
    }

    /// Raw entry without any resolution.
    pub fn raw(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Resolved display text for a key, if the key exists.
    pub fn text(&self, key: &str) -> Option<String> {
        let raw = self.entries.get(key)?;
        Some(self.render(raw, &[], 0))
    }

    /// Resolved text with `$NAME$` variables filled in, also inside any
    /// key it refers to (`CALLED_BY_TRADE_DEAL` → `$CALLED_BY_ALLY$` → "Ally of $CALLER$").
    pub fn text_with(&self, key: &str, vars: &[(&str, &str)]) -> Option<String> {
        let raw = self.entries.get(key)?;
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Some(self.render(raw, &vars, 0))
    }

    /// Resolved text, or the key made readable when localisation has no entry
    /// (a mod's civic, say): `civic_machine_replication` → "Machine Replication".
    /// Anything that isn't a script key, such as a player's own empire name, stays as it is.
    pub fn display(&self, key: &str) -> String {
        self.text(key).unwrap_or_else(|| readable_key(key))
    }

    /// First candidate key that exists, else the last fallback (the raw key).
    pub fn display_any(&self, candidates: &[&str]) -> String {
        for c in candidates {
            if let Some(t) = self.text(c) {
                if !t.trim().is_empty() {
                    return t;
                }
            }
        }
        candidates
            .last()
            .map(|s| readable_key(s))
            .unwrap_or_default()
    }

    /// Resolves a save name template.
    pub fn name(&self, t: &NameTemplate) -> String {
        clean_spaces(&self.resolve_name(t, 0))
    }

    fn resolve_name(&self, t: &NameTemplate, depth: usize) -> String {
        if depth > MAX_DEPTH {
            return t.key.clone();
        }
        if t.literal {
            return t.key.clone();
        }
        let var_text = |name: &str| t.var(name).map(|v| self.resolve_name(v, depth + 1));
        let key = t.key.as_str();

        // Engine-side formats (not in localisation files).
        if let Some(n) = key
            .strip_prefix("%LEADER_")
            .and_then(|r| r.strip_suffix('%'))
        {
            let count: usize = n.parse().unwrap_or(t.variables.len());
            let parts: Vec<String> = (1..=count)
                .filter_map(|i| var_text(&i.to_string()))
                .filter(|s| !s.is_empty())
                .collect();
            return parts.join(" ");
        }
        match key {
            // "<adjective> <1>": adjective = Tortoka, 1 = Foundation -> "Tortoka Foundation".
            "%ADJECTIVE%" => {
                let parts: Vec<String> = [var_text("adjective"), var_text("1")]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                return parts.join(" ");
            }
            // 1 = { key = <prefix word> variables = { 1 = <rest> } }:
            // Great + "Uva-Xavani Coalition" -> "Great Uva-Xavani Coalition".
            "%ADJ%" => {
                let Some(v1) = t.var("1") else {
                    return String::new();
                };
                if v1.literal {
                    return v1.key.clone();
                }
                // Another engine format instead of a word, after an adjective of its own:
                // Covenant + %ADJ%(Crusade ...) -> "Covenant Crusade against Lugbash".
                if v1.key.starts_with('%') {
                    return [var_text("adjective"), var_text("1")]
                        .into_iter()
                        .flatten()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                }
                // A localised word that places the rest itself ($1$) renders as usual.
                if self
                    .entries
                    .get(&v1.key)
                    .is_some_and(|raw| raw.contains('$'))
                {
                    return self.resolve_name(v1, depth + 1);
                }
                let word = match self.entries.get(&v1.key) {
                    Some(raw) => self.render(raw, &[], depth + 1),
                    None => v1.key.clone(),
                };
                // The rest places the word itself when it has an empty $1$ slot:
                // Council + "$1$ of Technocratic Reform" -> "Council of Technocratic Reform".
                if let Some(r) = v1.var("1").filter(|r| !r.literal && r.var("1").is_none()) {
                    if let Some(raw) = self.entries.get(&r.key).filter(|raw| raw.contains("$1$")) {
                        return self.render(raw, &[("1".to_string(), word)], depth + 2);
                    }
                }
                let rest = v1
                    .var("1")
                    .map(|r| self.resolve_name(r, depth + 2))
                    .unwrap_or_default();
                return [word, rest]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            "%ACRONYM%" => {
                let base = var_text("base").unwrap_or_default();
                return base
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .flat_map(char::to_uppercase)
                    .collect();
            }
            // Ship names, should the game files not say how the parts go together:
            // PREFIX = ISS, NAME = Nomad -> "ISS Nomad"; NAME = Nomad, SUFFIX = 2 -> "Nomad 2".
            "PREFIX_NAME_FORMAT" | "SUFFIX_NAME_FORMAT" if !self.entries.contains_key(key) => {
                let parts: Vec<String> = ["PREFIX", "NAME", "SUFFIX"]
                    .into_iter()
                    .filter_map(var_text)
                    .filter(|s| !s.is_empty())
                    .collect();
                return parts.join(" ");
            }
            "%SEQ%" => {
                let num: i64 = t
                    .var("num")
                    .map(|v| self.resolve_name(v, depth + 1))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);
                let fmt = t
                    .var("fmt")
                    .map(|f| {
                        self.entries
                            .get(&f.key)
                            .cloned()
                            .unwrap_or_else(|| f.key.clone())
                    })
                    .unwrap_or_default();
                let filled = fmt
                    .replace("$ORD$", &ordinal(num))
                    .replace("$C$", &num.to_string())
                    .replace("$R$", &roman(num))
                    .replace("%O%", &ordinal(num))
                    .replace("%C%", &num.to_string())
                    .replace("%R%", &roman(num));
                return self.render(&filled, &[], depth + 1);
            }
            _ => {}
        }

        let vars: Vec<(String, String)> = t
            .variables
            .iter()
            .map(|(k, v)| (k.clone(), self.resolve_name(v, depth + 1)))
            .collect();
        match self.entries.get(key) {
            Some(raw) => self.render(raw, &vars, depth + 1),
            // Names typed by the player or generated (e.g. "Unity I") have no entry.
            None => {
                if vars.is_empty() {
                    key.to_string()
                } else {
                    let mut s = key.to_string();
                    for (k, v) in &vars {
                        s = s.replace(&format!("${k}$"), v);
                    }
                    s
                }
            }
        }
    }

    /// Substitutes `$VAR$` (variables first, then other localisation keys)
    /// and strips formatting.
    fn render(&self, raw: &str, vars: &[(String, String)], depth: usize) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(start) = rest.find('$') {
            out.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            match after.find('$') {
                Some(end) => {
                    let token = &after[..end];
                    let name = token.split('|').next().unwrap_or(token);
                    if let Some((_, v)) = vars.iter().find(|(k, _)| k == name) {
                        out.push_str(v);
                    } else if depth < MAX_DEPTH && !name.is_empty() {
                        match self.entries.get(name) {
                            Some(r) => out.push_str(&self.render(r, vars, depth + 1)),
                            None => out.push_str(name),
                        }
                    }
                    rest = &after[end + 1..];
                }
                None => {
                    out.push('$');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        strip_formatting(&out)
    }
}

fn collect_yml(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_yml(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("yml")) {
            out.push(p);
        }
    }
}

/// ` key:0 "value" # comment` → ("key", "value")
fn parse_line(line: &str) -> Option<(&str, String)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with('#') {
        return None;
    }
    let colon = t.find(':')?;
    let key = &t[..colon];
    if key.is_empty() || key.contains(char::is_whitespace) || key.contains('"') {
        return None;
    }
    let rest = &t[colon + 1..];
    let q1 = rest.find('"')?;
    // Only a version number (or nothing) may sit between ':' and the quote.
    if !rest[..q1].trim().chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let body = &rest[q1 + 1..];
    let q2 = body.rfind('"')?;
    let value = &body[..q2];
    Some((key, value.replace("\\n", "\n").replace("\\\"", "\"")))
}

/// Removes `§X` colour codes, `£icon£` tokens and `[scripted]` expressions.
pub fn strip_formatting(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '§' => {
                chars.next();
            }
            '£' => {
                for n in chars.by_ref() {
                    if n == '£' || n.is_whitespace() {
                        if n.is_whitespace() {
                            out.push(n);
                        }
                        break;
                    }
                }
            }
            '[' => {
                let mut depth = 1;
                for n in chars.by_ref() {
                    match n {
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

fn clean_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn ordinal(n: i64) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

pub fn roman(mut n: i64) -> String {
    if n <= 0 {
        return n.to_string();
    }
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut s = String::new();
    for (v, r) in table {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_ideology() {
        let src = concat!(
            " building_ideological_citadel: \"Citadel of [owner.ideology.GetEthicNoun]\"\n",
            " cultural_envoy_ship: \"$cultural_envoy$\"\n",
            " cultural_envoy: \"[GetCulturalEnvoyName]\"\n",
            " cultural_envoy_default: \"Cultural Envoy\"\n",
            " cultural_envoy_materialist: \"Academy Ship\"\n",
            " materialism_cap: \"Materialism\"\n",
            " xenophobia_cap: \"Xenophobia\"\n",
        );
        let named = |kind: Option<&str>| {
            let mut l = Localisation::from_text(src);
            l.name_ideology(kind);
            (
                l.display("building_ideological_citadel"),
                l.display("cultural_envoy_ship"),
            )
        };
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            named(Some("materialist")),
            is("Citadel of Materialism", "Academy Ship")
        );
        assert_eq!(
            named(Some("xenophobe_militarist")),
            is("Citadel of Xenophobia", "Cultural Envoy")
        );
        assert_eq!(named(None), is("Citadel of Ideology", "Cultural Envoy"));
    }

    #[test]
    fn ship_names_have_their_prefix_first() {
        let doc = stellaris_core::clausewitz::parse_document(
            br#"name={ key="PREFIX_NAME_FORMAT" variables={
                { key="NAME" value={ key="SUFFIX_NAME_FORMAT" variables={
                    { key="NAME" value={ key="Nomad" literal=yes } }
                    { key="SUFFIX" value={ key="II" literal=yes } } } } }
                { key="PREFIX" value={ key="ISS" literal=yes } } } }"#,
        )
        .unwrap();
        let ship = NameTemplate::from_node(doc.get("name").unwrap()).unwrap();
        assert_eq!(Localisation::from_text("").name(&ship), "ISS Nomad II");
        // the game's own wording wins
        let l = Localisation::from_text(" PREFIX_NAME_FORMAT: \"$NAME$ of $PREFIX$\"\n");
        assert_eq!(l.name(&ship), "Nomad II of ISS");
    }

    fn loc() -> Localisation {
        Localisation::from_text(
            "\u{feff}l_english:\n # comment\n PLANET_NAME_FORMAT:0 \"$PARENT$ $NUMERAL$\"\n NAME_Unity:0 \"Unity\" #moon\n energy: \"$concept_energy$\"\n concept_energy: \"Energy Credits\"\n col_capital:0 \"§YEmpire§! Capital £energy£\"\n HUM1_ARMADA:0 \"$ORD$ Armada\"\n HUMAN2_CHR_Gerardo:0 \"Gerardo\"\n HUMAN2_CHR_Ruiz:0 \"Ruiz\"\n desc:0 \"Has [Root.GetName] \\\"quotes\\\"\"\n",
        )
    }

    #[test]
    fn parses_and_resolves_refs() {
        let l = loc();
        assert_eq!(l.text("NAME_Unity").unwrap(), "Unity");
        assert_eq!(l.text("energy").unwrap(), "Energy Credits");
        assert_eq!(l.text("col_capital").unwrap().trim(), "Empire Capital");
        assert_eq!(l.text("desc").unwrap(), "Has  \"quotes\"");
        assert_eq!(l.display("missing_key"), "Missing Key");
        assert_eq!(l.display_any(&["nope", "NAME_Unity"]), "Unity");
    }

    #[test]
    fn resolves_templates() {
        let l = loc();
        let t = NameTemplate {
            key: "PLANET_NAME_FORMAT".into(),
            literal: false,
            variables: vec![
                ("PARENT".into(), NameTemplate::key("NAME_Unity")),
                ("NUMERAL".into(), NameTemplate::literal("II")),
            ],
        };
        assert_eq!(l.name(&t), "Unity II");
        let leader = NameTemplate {
            key: "%LEADER_2%".into(),
            literal: false,
            variables: vec![
                ("1".into(), NameTemplate::key("HUMAN2_CHR_Gerardo")),
                ("2".into(), NameTemplate::key("HUMAN2_CHR_Ruiz")),
            ],
        };
        assert_eq!(l.name(&leader), "Gerardo Ruiz");
        let seq = NameTemplate {
            key: "%SEQ%".into(),
            literal: false,
            variables: vec![
                ("fmt".into(), NameTemplate::key("HUM1_ARMADA")),
                ("num".into(), NameTemplate::key("2")),
            ],
        };
        assert_eq!(l.name(&seq), "2nd Armada");
        assert_eq!(l.name(&NameTemplate::key("Unity I")), "Unity I");

        // Empire names as recorded in the 2268 autosave (countries 16777218, 16777235).
        let adjective = |adj: &str, noun: &str| NameTemplate {
            key: "%ADJECTIVE%".into(),
            literal: false,
            variables: vec![
                ("adjective".into(), NameTemplate::key(adj)),
                ("1".into(), NameTemplate::key(noun)),
            ],
        };
        assert_eq!(
            l.name(&adjective("Tortoka", "Foundation")),
            "Tortoka Foundation"
        );
        let adj = NameTemplate {
            key: "%ADJ%".into(),
            literal: false,
            variables: vec![(
                "1".into(),
                NameTemplate {
                    key: "Great".into(),
                    literal: false,
                    variables: vec![("1".into(), adjective("Uva-Xavani", "Coalition"))],
                },
            )],
        };
        assert_eq!(l.name(&adj), "Great Uva-Xavani Coalition");
    }

    #[test]
    fn adj_word_fills_the_rest() {
        // A faction name as recorded in the 2303 save (pop_factions.74): the rest
        // has an empty $1$ slot, which the word fills, as in the game.
        let l = Localisation::from_text(
            "l_english:\n of_Technocratic_Reform:1 \"$1$ of Technocratic Reform\"\n Group:0 \"Group\"\n",
        );
        let name = |word: &str, rest: &str| NameTemplate {
            key: "%ADJ%".into(),
            literal: false,
            variables: vec![(
                "1".into(),
                NameTemplate {
                    key: word.into(),
                    literal: false,
                    variables: vec![("1".into(), NameTemplate::key(rest))],
                },
            )],
        };
        assert_eq!(
            l.name(&name("Council", "of_Technocratic_Reform")),
            "Council of Technocratic Reform"
        );
        // a rest without the slot still follows the word
        assert_eq!(
            l.name(&name("Loyal_Citizenry", "Group")),
            "Loyal_Citizenry Group"
        );
    }

    #[test]
    fn adj_inside_adj() {
        // A war name as recorded in a 4.6.2 save played with a war name mod.
        let l = Localisation::from_text(
            "l_english:\n Crusade:0 \"Crusade\"\n againstwnv:0 \"against\"\n",
        );
        let word = |key: &str, rest: NameTemplate| NameTemplate {
            key: "%ADJ%".into(),
            literal: false,
            variables: vec![(
                "1".into(),
                NameTemplate {
                    key: key.into(),
                    literal: false,
                    variables: vec![("1".into(), rest)],
                },
            )],
        };
        let war = NameTemplate {
            key: "%ADJ%".into(),
            literal: false,
            variables: vec![
                ("adjective".into(), NameTemplate::key("Covenant")),
                (
                    "1".into(),
                    word("Crusade", word("againstwnv", NameTemplate::key("Lugbash"))),
                ),
            ],
        };
        assert_eq!(l.name(&war), "Covenant Crusade against Lugbash");
    }

    #[test]
    fn numbers() {
        assert_eq!(ordinal(1), "1st");
        assert_eq!(ordinal(12), "12th");
        assert_eq!(ordinal(23), "23rd");
        assert_eq!(roman(14), "XIV");
    }
}

/// A script key turned into words for display when the game has no text for it.
/// Only lowercase keys with underscores are changed; the type prefix is dropped.
pub fn readable_key(key: &str) -> String {
    let is_key = key.contains('_')
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !is_key {
        return key.to_string();
    }
    const PREFIXES: &[&str] = &[
        "civic_",
        "ethic_",
        "auth_",
        "origin_",
        "gov_",
        "trait_",
        "tech_",
        "building_",
        "job_",
        "district_",
        "pc_",
        "ap_",
        "tr_",
        "policy_",
        "edict_",
        "megastructure_",
        "ship_size_",
    ];
    let rest = PREFIXES
        .iter()
        .find_map(|p| key.strip_prefix(p).filter(|r| !r.is_empty()))
        .unwrap_or(key);
    rest.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod readable_tests {
    use super::readable_key;

    #[test]
    fn script_keys_become_words_and_names_stay() {
        assert_eq!(
            readable_key("civic_machine_replication"),
            "Machine Replication"
        );
        assert_eq!(readable_key("pc_gaia"), "Gaia");
        assert_eq!(readable_key("Most Serene Hegemony"), "Most Serene Hegemony");
        assert_eq!(
            readable_key("EMPIRE_DESIGN_humans2"),
            "EMPIRE_DESIGN_humans2"
        );
        assert_eq!(readable_key("Объединённое"), "Объединённое");
        assert_eq!(readable_key("energy"), "energy");
    }
}
