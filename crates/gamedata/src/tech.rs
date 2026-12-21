//! Technologies from common/technology (+ tier/category definitions).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stellaris_core::clausewitz::{Block, Node};

use crate::cond::Cond;
use crate::loc::Localisation;
use crate::script::{definitions, load_dir, ScriptVars};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Tech {
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    /// physics / society / engineering
    pub area: Option<String>,
    pub tier: Option<i64>,
    pub categories: Vec<String>,
    /// Base cost from game files (number, `@var`, or a cost block's `factor`).
    pub cost: Option<f64>,
    /// How the cost is written, e.g. "@tier2cost2", or "scripted" for a block with modifiers.
    pub cost_source: Option<String>,
    pub cost_per_level: Option<f64>,
    pub prerequisites: Vec<String>,
    pub is_rare: bool,
    pub is_dangerous: bool,
    pub is_insight: bool,
    pub is_reverse_engineerable: Option<bool>,
    pub is_start_tech: bool,
    /// `levels` (−1 = unlimited repeatable).
    pub levels: Option<i64>,
    pub is_repeatable: bool,
    /// Base weight from game files (before weight modifiers).
    pub weight: Option<f64>,
    pub weight_source: Option<String>,
    pub has_weight_modifiers: bool,
    /// The tech has a `potential` block (gating conditions).
    pub has_potential: bool,
    /// The `potential` block rendered as text.
    pub potential_text: Option<String>,
    /// The `potential` block as a condition tree (checked per empire).
    pub potential: Option<Cond>,
    pub gateway: Option<String>,
    /// `icon`: another icon name, or a path under the game folder (default: the key).
    pub icon: Option<String>,
    pub feature_flags: Vec<String>,
    /// `modifier = { key = value }`: what researching the tech changes (values
    /// as written, `@vars` resolved).
    #[serde(default)]
    pub modifiers: Vec<(String, f64)>,
    /// `technology_swap` alternatives (key, display name).
    pub swaps: Vec<(String, String)>,
    /// Things this tech unlocks (kind, key, display name), from other game files.
    pub unlocks: Vec<Unlock>,
    /// Custom "unlocks" lines from prereqfor_desc (localised titles).
    pub unlock_notes: Vec<String>,
    pub source_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Unlock {
    pub kind: String,
    pub key: String,
    pub name: String,
    /// `show_tech_unlock_if`: the game only lists it for empires meeting this.
    pub show_if: Option<Cond>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct TierInfo {
    /// How many techs of the previous tier must be researched first.
    pub previously_unlocked: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TechDb {
    pub techs: BTreeMap<String, Tech>,
    pub tiers: BTreeMap<i64, TierInfo>,
    /// category key → display name
    pub categories: BTreeMap<String, String>,
}

impl TechDb {
    pub fn get(&self, key: &str) -> Option<&Tech> {
        self.techs.get(key)
    }
    pub fn len(&self) -> usize {
        self.techs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.techs.is_empty()
    }

    /// Techs that list `key` as a prerequisite.
    pub fn leads_to(&self, key: &str) -> Vec<&Tech> {
        self.techs
            .values()
            .filter(|t| t.prerequisites.iter().any(|p| p == key))
            .collect()
    }

    pub fn load(
        game: &Path,
        loc: &Localisation,
        vars: &ScriptVars,
        warnings: &mut Vec<String>,
    ) -> Self {
        let mut db = Self::load_techs(game, loc, vars, warnings);
        let mut unlocks = crate::unlocks::scan(game, loc, warnings);
        for (key, t) in db.techs.iter_mut() {
            if let Some(u) = unlocks.remove(key) {
                t.unlocks = u;
            }
        }
        db
    }

    fn load_techs(
        game: &Path,
        loc: &Localisation,
        vars: &ScriptVars,
        warnings: &mut Vec<String>,
    ) -> Self {
        let tech_dir = game.join("common").join("technology");
        let mut db = TechDb::default();

        for (_, doc) in load_dir(&tech_dir.join("tier"), warnings) {
            for f in &doc.fields {
                if let (Ok(t), Some(b)) = (f.key.parse::<i64>(), f.value.as_block()) {
                    db.tiers.insert(
                        t,
                        TierInfo {
                            previously_unlocked: b
                                .get("previously_unlocked")
                                .and_then(|n| n.as_str())
                                .and_then(|s| vars.number(s))
                                .map(|x| x as i64),
                        },
                    );
                }
            }
        }
        for (_, doc) in load_dir(&tech_dir.join("category"), warnings) {
            for (key, _) in definitions(&doc) {
                db.categories.insert(key.to_string(), loc.display(key));
            }
        }

        for (path, doc) in load_dir(&tech_dir, warnings) {
            let local = vars.with_local(&doc);
            let file = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            for (key, b) in definitions(&doc) {
                let tech = parse_tech(key, b, &local, loc, &file);
                db.techs.insert(key.to_string(), tech);
            }
        }
        db
    }
}

fn number_or_factor(node: Option<&Node>, vars: &ScriptVars) -> (Option<f64>, Option<String>, bool) {
    match node {
        None => (None, None, false),
        Some(Node::Scalar(s)) => (vars.number(&s.text), Some(s.text.clone()), false),
        Some(Node::Block(b)) => {
            let base = b
                .get("factor")
                .or_else(|| b.get("base"))
                .and_then(|n| n.as_str())
                .and_then(|s| vars.number(s));
            let has_mods =
                b.has("modifier") || b.has("inline_script") || b.has("complex_trigger_modifier");
            (
                base,
                Some(if has_mods {
                    "scripted".into()
                } else {
                    "block".into()
                }),
                has_mods,
            )
        }
    }
}

fn str_list(b: &Block, key: &str) -> Vec<String> {
    b.block(key)
        .map(|x| x.items_str().into_iter().map(String::from).collect())
        .unwrap_or_default()
}

fn parse_tech(key: &str, b: &Block, vars: &ScriptVars, loc: &Localisation, file: &str) -> Tech {
    let (cost, cost_source, _) = number_or_factor(b.get("cost"), vars);
    let (weight, weight_source, weight_scripted) = number_or_factor(b.get("weight"), vars);
    let levels = b
        .get("levels")
        .and_then(|n| n.as_str())
        .and_then(|s| vars.number(s))
        .map(|x| x as i64);
    let desc_key = format!("{key}_desc");
    let swaps = b
        .get_all("technology_swap")
        .filter_map(|n| n.as_block())
        .filter_map(|s| s.string("name"))
        .map(|n| {
            let d = loc.display(&n);
            (n, d)
        })
        .collect();
    let mut unlock_notes = Vec::new();
    if let Some(p) = b.block("prereqfor_desc") {
        for f in &p.fields {
            if let Some(x) = f.value.as_block() {
                if let Some(t) = x.str("title") {
                    if let Some(txt) = loc.text(t) {
                        if !txt.trim().is_empty() {
                            unlock_notes.push(txt.trim().to_string());
                        }
                    }
                }
            }
        }
    }
    Tech {
        key: key.to_string(),
        name: loc
            .text(key)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| key.to_string()),
        description: loc
            .text(&desc_key)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        area: b.string("area"),
        tier: b
            .get("tier")
            .and_then(|n| n.as_str())
            .and_then(|s| vars.number(s))
            .map(|x| x as i64),
        categories: str_list(b, "category"),
        cost,
        cost_source,
        cost_per_level: b
            .get("cost_per_level")
            .and_then(|n| n.as_str())
            .and_then(|s| vars.number(s)),
        prerequisites: str_list(b, "prerequisites"),
        is_rare: b.bool("is_rare").unwrap_or(false),
        is_dangerous: b.bool("is_dangerous").unwrap_or(false),
        is_insight: b.bool("is_insight").unwrap_or(false),
        is_reverse_engineerable: b.bool("is_reverse_engineerable"),
        is_start_tech: b.bool("start_tech").unwrap_or(false),
        is_repeatable: matches!(levels, Some(l) if !(0..=1).contains(&l)),
        levels,
        weight,
        weight_source,
        has_weight_modifiers: b.has("weight_modifier") || weight_scripted,
        has_potential: b.has("potential"),
        potential_text: b.block("potential").map(|p| Cond::from_block(p).render()),
        potential: b.block("potential").map(Cond::from_block),
        gateway: b.string("gateway"),
        icon: b.string("icon"),
        feature_flags: str_list(b, "feature_flags"),
        modifiers: b
            .get_all("modifier")
            .filter_map(|n| n.as_block())
            .flat_map(|m| m.fields.iter())
            .filter_map(|f| {
                f.value
                    .as_str()
                    .and_then(|s| vars.number(s))
                    .map(|v| (f.key.clone(), v))
            })
            .collect(),
        swaps,
        unlocks: Vec::new(),
        unlock_notes,
        source_file: file.to_string(),
    }
}

/// A game rule that reacts to the "dangerous" tech flag: a policy option,
/// ethic, civic, tradition or perk whose modifier names dangerous techs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DangerRule {
    /// "Policy", "Ethic", "Civic", "Tradition", "Ascension perk"
    pub kind: String,
    pub key: String,
    pub name: String,
    /// The modifier, e.g. `dangerous_tech_draw_chance_mult`.
    pub modifier: String,
    pub value: f64,
}

/// Folders searched for [`DangerRule`]s, with the kind of thing each defines.
const DANGER_DIRS: &[(&str, &str)] = &[
    ("policies", "Policy"),
    ("ethics", "Ethic"),
    ("governments/civics", "Civic"),
    ("traditions", "Tradition"),
    ("ascension_perks", "Ascension perk"),
];

/// Every policy option, ethic, civic, tradition and ascension perk whose
/// modifiers mention dangerous techs.
pub fn load_danger_rules(
    game: &Path,
    vars: &ScriptVars,
    loc: &Localisation,
    warnings: &mut Vec<String>,
) -> Vec<DangerRule> {
    fn visit(
        b: &Block,
        owner: &str,
        kind: &str,
        vars: &ScriptVars,
        loc: &Localisation,
        out: &mut Vec<DangerRule>,
    ) {
        // a policy option names itself (`option = { name = ... }`)
        let owner = b.string("name").unwrap_or_else(|| owner.to_string());
        for f in &b.fields {
            let Some(inner) = f.value.as_block() else {
                continue;
            };
            if f.key == "modifier" || f.key == "country_modifier" {
                for m in &inner.fields {
                    if !m.key.contains("dangerous_tech") {
                        continue;
                    }
                    if let Some(v) = m.value.as_str().and_then(|s| vars.number(s)) {
                        out.push(DangerRule {
                            kind: kind.to_string(),
                            key: owner.clone(),
                            name: loc.display(&owner),
                            modifier: m.key.clone(),
                            value: v,
                        });
                    }
                }
            } else if !matches!(
                f.key.as_str(),
                "potential" | "allow" | "possible" | "ai_weight" | "weight"
            ) {
                visit(inner, &owner, kind, vars, loc, out);
            }
        }
    }
    let mut out = Vec::new();
    for (dir, kind) in DANGER_DIRS {
        for (_, doc) in load_dir(&game.join("common").join(dir), warnings) {
            let vars = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                visit(b, key, kind, &vars, loc, &mut out);
            }
        }
    }
    out.dedup();
    out
}

/// Renders a script block compactly: `is_gestalt = no, NOT { has_origin = x }`.
pub fn render_block(b: &Block) -> String {
    let mut parts: Vec<String> = Vec::new();
    for f in &b.fields {
        match &f.value {
            Node::Scalar(s) => parts.push(format!("{} {} {}", f.key, f.op, s.text)),
            Node::Block(inner) => parts.push(format!("{} {{ {} }}", f.key, render_block(inner))),
        }
    }
    for it in &b.items {
        match it {
            Node::Scalar(s) => parts.push(s.text.clone()),
            Node::Block(inner) => parts.push(format!("{{ {} }}", render_block(inner))),
        }
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellaris_core::clausewitz::parse_document;

    #[test]
    fn parses_a_tech() {
        let doc = parse_document(
            br#"@c = 2500
            tech_x = {
                area = physics cost = @c tier = 2 category = { particles }
                prerequisites = { "tech_a" "tech_b" }
                weight = 75 is_rare = yes
                weight_modifier = { factor = 2 }
                potential = { is_gestalt = no NOT = { has_origin = origin_x } }
                technology_swap = { name = tech_bio_x }
            }
            tech_rep = { area = society cost = { factor = 100 modifier = { factor = 2 always = yes } } tier = 5 levels = -1 category = { biology } weight = 1 }"#,
        )
        .unwrap();
        let loc = Localisation::from_text("l_english:\n tech_x:0 \"X Tech\"\n tech_x_desc:0 \"Does §Ythings§!\"\n tech_bio_x:0 \"Bio X\"\n");
        let vars = ScriptVars::default().with_local(&doc);
        let defs: Vec<_> = definitions(&doc).collect();
        let t = parse_tech(defs[0].0, defs[0].1, &vars, &loc, "f.txt");
        assert_eq!(t.name, "X Tech");
        assert_eq!(t.description.as_deref(), Some("Does things"));
        assert_eq!(t.cost, Some(2500.0));
        assert_eq!(t.cost_source.as_deref(), Some("@c"));
        assert_eq!(t.prerequisites, vec!["tech_a", "tech_b"]);
        assert!(t.is_rare && t.has_potential && t.has_weight_modifiers);
        assert_eq!(
            t.potential_text.as_deref(),
            Some("is_gestalt = no, NOT { has_origin = origin_x }")
        );
        assert_eq!(
            t.swaps,
            vec![("tech_bio_x".to_string(), "Bio X".to_string())]
        );
        let r = parse_tech(defs[1].0, defs[1].1, &vars, &loc, "f.txt");
        assert!(r.is_repeatable);
        assert_eq!(r.cost, Some(100.0));
        assert_eq!(r.cost_source.as_deref(), Some("scripted"));
    }
}
