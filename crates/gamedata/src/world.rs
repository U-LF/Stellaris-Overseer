//! Planet, species-habitability, deposit, terraforming and megastructure
//! definitions from common/, used to show which planets the player can settle
//! or terraform and what megastructures cost and give. Everything here is a
//! base value from the files, before the empire's own modifiers.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stellaris_core::clausewitz::{Block, Node};

use crate::cond::Cond;
use crate::script::{definitions, load_dir, ScriptVars};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorldDefs {
    pub planet_classes: BTreeMap<String, PlanetClassDef>,
    /// Species traits that change habitability.
    pub hab_traits: BTreeMap<String, HabTrait>,
    /// `common/static_modifiers`: numeric fields of each modifier.
    pub static_modifiers: BTreeMap<String, Vec<(String, f64)>>,
    pub deposits: BTreeMap<String, DepositDef>,
    pub terraform: Vec<TerraformLink>,
    /// Defines used for estimates (`NGameplay`, `NEconomy`, ...): name → value.
    pub defines: BTreeMap<String, f64>,
    /// Galactic market base price of one unit, in energy
    /// (`common/strategic_resources`: market_price / market_amount; energy = 1).
    #[serde(default)]
    pub market_value: BTreeMap<String, f64>,
    /// Every resource in `common/strategic_resources` order (the save's market
    /// arrays follow it).
    #[serde(default)]
    pub resource_order: Vec<String>,
    /// `common/megastructure_overclock_types`: numeric `megastructure_modifier`
    /// fields of each mode (Arc Furnace smelting processes change energy upkeep).
    #[serde(default)]
    pub overclocks: BTreeMap<String, Vec<(String, f64)>>,
    /// `*_limit_add` modifiers of civics and origins (megastructure caps).
    #[serde(default)]
    pub civic_limits: BTreeMap<String, Vec<(String, f64)>>,
    /// `common/federation_laws`: the share of naval capacity a federation's
    /// members give up under each Fleet Contribution law
    /// (`federation_fleet_contribution_factor`).
    #[serde(default)]
    pub federation_fleet_contribution: BTreeMap<String, f64>,
    /// `country_claim_influence_cost_mult` of each ethic, civic or origin, ascension perk
    /// and policy option that has one (claims are discounted by their sum).
    #[serde(default)]
    pub claim_mult: BTreeMap<String, f64>,
    /// tech → the ascension perks whose `on_enabled` adds it as a research option
    /// (`add_research_option`), for techs the normal draw never offers
    /// (`weight_modifier = { factor = 0 }`): they come only from the perk.
    #[serde(default)]
    pub perk_techs: BTreeMap<String, Vec<String>>,
    /// `common/component_templates`: ship components by `key`.
    #[serde(default)]
    pub components: BTreeMap<String, ComponentDef>,
    /// `common/country_types`: whether each type's fleets attack on sight and move on their own.
    #[serde(default)]
    pub country_types: BTreeMap<String, CountryTypeDef>,
    /// `common/ship_sizes`: (`ship_evasion_add`, `ship_evasion_mult`) of each hull.
    #[serde(default)]
    pub ship_size_evasion: BTreeMap<String, (f64, f64)>,
    /// `common/ship_sizes`: each hull's `resources.logistics.trade`, the trade a
    /// month one ship of it costs in neutral space (none docked, half in your own
    /// space, double in enemy space: the `LOGISTIC_FLEET_UPKEEP_*_MULT` defines).
    #[serde(default)]
    pub ship_size_logistics: BTreeMap<String, f64>,
    /// `common/ship_sizes`: each hull's `size_multiplier`, the naval capacity one
    /// ship of it takes.
    #[serde(default)]
    pub ship_size_naval: BTreeMap<String, f64>,
    /// `common/section_templates`: what each ship section costs to build
    /// (`resources.cost`), by section `key`, for an empire without bio ships.
    #[serde(default)]
    pub section_cost: BTreeMap<String, BTreeMap<String, f64>>,
    /// The same for an empire that flies bio ships, where it differs.
    #[serde(default)]
    pub section_cost_bio: BTreeMap<String, BTreeMap<String, f64>>,
    /// `common/ship_sizes` with `ship_category = bio_ship`: the hulls of an
    /// empire that uses bio ships (`country_uses_bio_ships`).
    #[serde(default)]
    pub ship_size_bio: std::collections::BTreeSet<String>,
}

/// One `common/country_types` entry, as far as the map needs it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CountryTypeDef {
    /// `faction.hostile = yes`, or no `faction` block at all (the game's default is hostile).
    pub hostile: bool,
    /// `ai.enabled = yes`: its fleets move on their own.
    pub ai: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanetClassDef {
    pub colonizable: bool,
    pub climate: Option<String>,
    pub star: bool,
    /// `modifier.pop_environment_tolerance`: habitability every species gets here.
    pub tolerance: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct HabTrait {
    /// `pc_<class>_habitability` values, by planet class.
    pub classes: BTreeMap<String, f64>,
    /// `pop_environment_tolerance`.
    pub tolerance: f64,
    /// `habitability_floor_add`.
    pub floor: f64,
    /// `habitability_ceil_add`.
    #[serde(default)]
    pub ceil: f64,
    /// `triggered_planet_growth_habitability_modifier` blocks: a planet
    /// condition and the habitability fields it adds there.
    #[serde(default)]
    pub triggered: Vec<(Cond, Vec<(String, f64)>)>,
}

/// Empire-wide habitability modifiers (techs, traditions, civics...).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EmpireHab {
    /// `pop_environment_tolerance`
    pub tolerance: f64,
    /// `habitability_floor_add`
    pub floor: f64,
    /// `habitability_ceil_add`
    pub ceil: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DepositDef {
    pub category: Option<String>,
    /// `is_for_colonizable = yes`: a planet feature (or blocker) on a world you can settle.
    pub for_colonizable: bool,
    pub blocker: bool,
    /// `resources.produces` without a trigger (orbital deposits).
    pub produces: BTreeMap<String, f64>,
    /// `planet_modifier` numeric fields.
    pub planet_modifier: Vec<(String, f64)>,
    /// `produces` blocks whose trigger is one `key = yes` (Arc Furnace modes):
    /// (trigger key, amounts).
    #[serde(default)]
    pub produces_when: Vec<(String, BTreeMap<String, f64>)>,
}

/// One ship component (`*_component_template`), sorted into the part of the
/// ship it fills.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ComponentDef {
    /// weapon, point_defence, missile, strike_craft, shield, armor, hull,
    /// reactor, ftl, thruster, sensor, computer, aura or utility.
    pub role: String,
    /// `size` (small, medium, large, extra_large, titanic, point_defence...).
    pub size: Option<String>,
    /// `component_set`
    pub set: Option<String>,
    /// `tags` starting `weapon_type_` (energy, kinetic, explosive, strike_craft...).
    pub damage: Vec<String>,
    /// Weapons: damage and how it lands (from the component_templates CSV tables, or
    /// the template itself for strike craft).
    #[serde(default)]
    pub combat: Option<CombatStats>,
    /// `prerequisites`: the techs that unlock it.
    #[serde(default)]
    pub techs: Vec<String>,
    /// `modifier` / `ship_modifier`: `ship_evasion_add` and `ship_evasion_mult`.
    #[serde(default)]
    pub evasion: (f64, f64),
    /// `ship_shield_hardening_add` and `ship_armor_hardening_add`: the share of a weapon's
    /// shield or armour penetration it cancels.
    #[serde(default)]
    pub hardening: (f64, f64),
    /// `resources.cost`: what one costs to build, by resource, for an empire
    /// without bio ships.
    #[serde(default)]
    pub cost: BTreeMap<String, f64>,
    /// The same for an empire that flies bio ships, when it differs.
    #[serde(default)]
    pub cost_bio: Option<BTreeMap<String, f64>>,
}

/// A weapon's numbers: one shot's damage, its multipliers against each layer and
/// the share of it that passes shields or armour untouched.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CombatStats {
    pub min_damage: f64,
    pub max_damage: f64,
    pub hull_damage: f64,
    pub shield_damage: f64,
    pub shield_penetration: f64,
    pub armor_damage: f64,
    pub armor_penetration: f64,
    pub accuracy: f64,
    pub tracking: f64,
    pub range: f64,
    pub cooldown: f64,
    /// Strike craft launched per hangar.
    pub count: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TerraformLink {
    pub from: String,
    pub to: String,
    /// Energy cost (the non-wilderness cost of `terraform/triggered_costs`) and
    /// any other unconditional costs.
    pub cost: BTreeMap<String, f64>,
    /// `duration` in days.
    pub duration: Option<f64>,
    pub potential: Cond,
    pub condition: Cond,
}

impl WorldDefs {
    pub fn load(game: &Path, vars: &ScriptVars, warnings: &mut Vec<String>) -> Self {
        let common = game.join("common");
        let mut w = WorldDefs::default();
        for (_, doc) in load_dir(&common.join("planet_classes"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                if !key.starts_with("pc_") {
                    continue;
                }
                let tolerance = b
                    .block("modifier")
                    .and_then(|m| m.get("pop_environment_tolerance"))
                    .and_then(|n| n.as_str())
                    .and_then(|x| local.number(x))
                    .unwrap_or(0.0);
                w.planet_classes.insert(
                    key.to_string(),
                    PlanetClassDef {
                        colonizable: b.bool("colonizable").unwrap_or(false),
                        climate: b.string("climate"),
                        star: b.bool("star").unwrap_or(false),
                        tolerance,
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("country_types"), warnings) {
            for (key, b) in definitions(&doc) {
                w.country_types.insert(
                    key.to_string(),
                    CountryTypeDef {
                        hostile: b
                            .block("faction")
                            .is_none_or(|f| f.str("hostile") == Some("yes")),
                        ai: b
                            .block("ai")
                            .is_some_and(|a| a.str("enabled") == Some("yes")),
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("traits"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let mut t = HabTrait::default();
                for tb in b
                    .fields
                    .iter()
                    .filter(|f| f.key == "triggered_planet_growth_habitability_modifier")
                    .filter_map(|f| f.value.as_block())
                {
                    let fields: Vec<(String, f64)> = numbers(tb, &local)
                        .into_iter()
                        .filter(|(k, _)| {
                            k == "pop_environment_tolerance"
                                || k == "habitability_floor_add"
                                || k == "habitability_ceil_add"
                                || (k.starts_with("pc_") && k.ends_with("_habitability"))
                        })
                        .collect();
                    if !fields.is_empty() {
                        let c = tb
                            .block("potential")
                            .map(Cond::from_block)
                            .unwrap_or(Cond::All(Vec::new()));
                        t.triggered.push((c, fields));
                    }
                }
                let empty = Block::default();
                let m = b.block("modifier").unwrap_or(&empty);
                for f in &m.fields {
                    let Some(v) = f.value.as_str().and_then(|x| local.number(x)) else {
                        continue;
                    };
                    if let Some(class) = f
                        .key
                        .strip_suffix("_habitability")
                        .filter(|c| c.starts_with("pc_"))
                    {
                        t.classes.insert(class.to_string(), v);
                    } else if f.key == "pop_environment_tolerance" {
                        t.tolerance += v;
                    } else if f.key == "habitability_floor_add" {
                        t.floor += v;
                    } else if f.key == "habitability_ceil_add" {
                        t.ceil += v;
                    }
                }
                if !t.classes.is_empty()
                    || t.tolerance != 0.0
                    || t.floor != 0.0
                    || t.ceil != 0.0
                    || !t.triggered.is_empty()
                {
                    w.hab_traits.insert(key.to_string(), t);
                }
            }
        }
        for (_, doc) in load_dir(&common.join("static_modifiers"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                w.static_modifiers
                    .insert(key.to_string(), numbers(b, &local));
            }
        }
        for (_, doc) in load_dir(&common.join("deposits"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                // `resources = { category = orbital_mining_deposits ... }`
                let category = b
                    .string("category")
                    .or_else(|| b.block("resources").and_then(|r| r.string("category")));
                let mut produces = BTreeMap::new();
                let mut produces_when = Vec::new();
                if let Some(res) = b.block("resources") {
                    for p in res.get_all("produces").filter_map(|n| n.as_block()) {
                        if let Some(t) = p.block("trigger") {
                            if let [f] = t.fields.as_slice() {
                                if f.value.as_str() == Some("yes") {
                                    let amounts = numbers(p, &local).into_iter().collect();
                                    produces_when.push((f.key.clone(), amounts));
                                }
                            }
                            continue;
                        }
                        for (k, v) in numbers(p, &local) {
                            *produces.entry(k).or_insert(0.0) += v;
                        }
                    }
                }
                w.deposits.insert(
                    key.to_string(),
                    DepositDef {
                        blocker: category.as_deref().is_some_and(|c| c.contains("blocker")),
                        category,
                        for_colonizable: b.bool("is_for_colonizable").unwrap_or(false),
                        produces,
                        planet_modifier: b
                            .block("planet_modifier")
                            .map(|m| numbers(m, &local))
                            .unwrap_or_default(),
                        produces_when,
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("terraform"), warnings) {
            let local = vars.with_local(&doc);
            for f in doc.fields.iter().filter(|f| f.key == "terraform_link") {
                let Some(b) = f.value.as_block() else {
                    continue;
                };
                let (Some(from), Some(to)) = (b.string("from"), b.string("to")) else {
                    continue;
                };
                let mut cost = BTreeMap::new();
                if let Some(res) = b.block("resources") {
                    // inline_script = { script = terraform/triggered_costs ENERGY_COST = @x }
                    for s in res.get_all("inline_script").filter_map(|n| n.as_block()) {
                        if let Some(v) = s
                            .get("ENERGY_COST")
                            .and_then(|n| n.as_str())
                            .and_then(|x| local.number(x))
                        {
                            cost.insert("energy".to_string(), v);
                        }
                    }
                    for c in res.get_all("cost").filter_map(|n| n.as_block()) {
                        if c.has("trigger") {
                            continue;
                        }
                        for (k, v) in numbers(c, &local) {
                            *cost.entry(k).or_insert(0.0) += v;
                        }
                    }
                }
                w.terraform.push(TerraformLink {
                    from,
                    to,
                    cost,
                    duration: b
                        .get("duration")
                        .and_then(|n| n.as_str())
                        .and_then(|x| local.number(x)),
                    potential: b
                        .block("potential")
                        .map(Cond::from_block)
                        .unwrap_or(Cond::All(vec![])),
                    condition: b
                        .block("condition")
                        .map(Cond::from_block)
                        .unwrap_or(Cond::All(vec![])),
                });
            }
        }
        // market base prices: market_price energy buys market_amount units
        for (_, doc) in load_dir(&common.join("strategic_resources"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                if !w.resource_order.iter().any(|k| k == key) {
                    w.resource_order.push(key.to_string());
                }
                let num = |k: &str| {
                    b.get(k)
                        .and_then(|n| n.as_str())
                        .and_then(|x| local.number(x))
                };
                if let (Some(p), Some(a)) = (num("market_price"), num("market_amount")) {
                    if p > 0.0 && a > 0.0 {
                        w.market_value.insert(key.to_string(), p / a);
                    }
                }
            }
        }
        for (_, doc) in load_dir(&common.join("megastructure_overclock_types"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let m = b
                    .block("megastructure_modifier")
                    .map(|m| numbers(m, &local))
                    .unwrap_or_default();
                w.overclocks.insert(key.to_string(), m);
            }
        }
        // claim discounts: ethics, civics and origins, ascension perks, policy options
        let claim = |b: &Block, local: &ScriptVars| {
            ["modifier", "country_modifier"]
                .iter()
                .filter_map(|k| b.block(k))
                .flat_map(|m| numbers(m, local))
                .filter(|(k, _)| k == "country_claim_influence_cost_mult")
                .map(|(_, v)| v)
                .sum::<f64>()
        };
        for dir in [
            common.join("ethics"),
            common.join("governments").join("civics"),
            common.join("ascension_perks"),
        ] {
            for (_, doc) in load_dir(&dir, warnings) {
                let local = vars.with_local(&doc);
                for (key, b) in definitions(&doc) {
                    let v = claim(b, &local);
                    if v != 0.0 {
                        w.claim_mult.insert(key.to_string(), v);
                    }
                }
            }
        }
        for (_, doc) in load_dir(&common.join("policies"), warnings) {
            let local = vars.with_local(&doc);
            for (_, b) in definitions(&doc) {
                for opt in b.get_all("option").filter_map(|n| n.as_block()) {
                    let v = claim(opt, &local);
                    if let (Some(name), true) = (opt.str("name"), v != 0.0) {
                        w.claim_mult.insert(name.trim_matches('"').to_string(), v);
                    }
                }
            }
        }
        for (_, doc) in load_dir(&common.join("governments").join("civics"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let m: Vec<(String, f64)> = b
                    .block("modifier")
                    .map(|m| numbers(m, &local))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(k, _)| k.ends_with("_limit_add"))
                    .collect();
                if !m.is_empty() {
                    w.civic_limits.insert(key.to_string(), m);
                }
            }
        }
        for (_, doc) in load_dir(&common.join("ascension_perks"), warnings) {
            for (key, b) in definitions(&doc) {
                let mut techs = Vec::new();
                if let Some(on) = b.block("on_enabled") {
                    collect_research_options(on, &mut techs);
                }
                for t in techs {
                    let v = w.perk_techs.entry(t).or_default();
                    if !v.iter().any(|x| x == key) {
                        v.push(key.to_string());
                    }
                }
            }
        }
        // keep only techs the normal draw never offers (`weight_modifier = { factor = 0 }`)
        let mut never_drawn = std::collections::BTreeSet::new();
        for (_, doc) in load_dir(&common.join("technology"), warnings) {
            for (key, b) in definitions(&doc) {
                if b.block("weight_modifier")
                    .and_then(|m| m.string("factor"))
                    .is_some_and(|f| f.parse::<f64>().ok() == Some(0.0))
                {
                    never_drawn.insert(key.to_string());
                }
            }
        }
        w.perk_techs.retain(|t, _| never_drawn.contains(t));
        // weapon tables: key;cost;power;min_damage;... in component_templates/*.csv
        let csv = weapon_tables(&common.join("component_templates"));
        // ship components: weapon / strike_craft / utility component templates
        for (_, doc) in load_dir(&common.join("component_templates"), warnings) {
            let local = vars.with_local(&doc);
            for f in &doc.fields {
                let Node::Block(b) = &f.value else { continue };
                let kind = f.key.as_str();
                if !kind.ends_with("_component_template") {
                    continue;
                }
                let Some(key) = b.string("key") else { continue };
                let set = b.string("component_set");
                let damage: Vec<String> = b
                    .block("tags")
                    .map(|t: &Block| {
                        t.items_str()
                            .into_iter()
                            .filter(|x: &&str| x.starts_with("weapon_type_"))
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let modifier = b.block("modifier");
                let has = |m: &str| modifier.is_some_and(|x| x.fields.iter().any(|f| f.key == m));
                let set_s = set.as_deref().unwrap_or("");
                let role = match kind {
                    "weapon_component_template" => match b.string("type").as_deref() {
                        Some("point_defence") => "point_defence",
                        Some("missile") => "missile",
                        _ => "weapon",
                    },
                    "strike_craft_component_template" => "strike_craft",
                    _ if has("ship_shield_add") => "shield",
                    _ if has("ship_armor_add") => "armor",
                    _ if has("ship_hull_add") => "hull",
                    _ if set_s == "power_core" => "reactor",
                    _ if set_s.starts_with("ftl_components") => "ftl",
                    _ if set_s.starts_with("thruster_components") => "thruster",
                    _ if set_s.starts_with("sensor_components") => "sensor",
                    _ if set_s == "combat_computers" => "computer",
                    _ if set_s.ends_with("aura_components") => "aura",
                    _ => "utility",
                };
                let num = |k: &str| b.str(k).and_then(|x| local.number(x));
                let combat = match kind {
                    "weapon_component_template" => csv.get(&key).cloned(),
                    "strike_craft_component_template" => {
                        let dmg = b.block("damage");
                        let d = |k: &str| dmg.and_then(|x| x.str(k)).and_then(|x| local.number(x));
                        Some(CombatStats {
                            min_damage: d("min").unwrap_or(0.0),
                            max_damage: d("max").unwrap_or(0.0),
                            hull_damage: num("hull_damage").unwrap_or(1.0),
                            shield_damage: num("shield_damage").unwrap_or(1.0),
                            shield_penetration: num("shield_penetration").unwrap_or(0.0),
                            armor_damage: num("armor_damage").unwrap_or(1.0),
                            armor_penetration: num("armor_penetration").unwrap_or(0.0),
                            accuracy: num("accuracy").unwrap_or(0.9),
                            tracking: num("tracking").unwrap_or(0.9),
                            range: num("engagement_range").or(num("range")).unwrap_or(0.0),
                            cooldown: num("cooldown").unwrap_or(1.0),
                            count: num("count").unwrap_or(1.0),
                        })
                    }
                    _ => None,
                };
                let mut evasion = (0.0, 0.0);
                let mut hardening = (0.0, 0.0);
                for m in ["modifier", "ship_modifier"]
                    .iter()
                    .filter_map(|k| b.block(k))
                {
                    for (k, v) in numbers(m, &local) {
                        match k.as_str() {
                            "ship_evasion_add" => evasion.0 += v,
                            "ship_evasion_mult" => evasion.1 += v,
                            "ship_shield_hardening_add" => hardening.0 += v,
                            "ship_armor_hardening_add" => hardening.1 += v,
                            _ => {}
                        }
                    }
                }
                let cost = build_cost(b, &local, false);
                let bio = build_cost(b, &local, true);
                let cost_bio = (bio != cost).then_some(bio);
                w.components.insert(
                    key,
                    ComponentDef {
                        cost,
                        cost_bio,
                        role: role.into(),
                        size: b.string("size"),
                        set,
                        damage,
                        combat,
                        techs: b
                            .block("prerequisites")
                            .map(|p| p.items_str().into_iter().map(String::from).collect())
                            .unwrap_or_default(),
                        evasion,
                        hardening,
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("ship_sizes"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let mut ev = (0.0, 0.0);
                for m in ["modifier", "ship_modifier"]
                    .iter()
                    .filter_map(|k| b.block(k))
                {
                    for (k, v) in numbers(m, &local) {
                        match k.as_str() {
                            "ship_evasion_add" => ev.0 += v,
                            "ship_evasion_mult" => ev.1 += v,
                            _ => {}
                        }
                    }
                }
                w.ship_size_evasion.insert(key.to_string(), ev);
                if let Some(v) = b
                    .block("resources")
                    .and_then(|r| r.block("logistics"))
                    .and_then(|l| l.str("trade"))
                    .and_then(|x| local.number(x))
                {
                    w.ship_size_logistics.insert(key.to_string(), v);
                }
                if let Some(v) = b.str("size_multiplier").and_then(|x| local.number(x)) {
                    w.ship_size_naval.insert(key.to_string(), v);
                }
                if b.str("ship_category") == Some("bio_ship") {
                    w.ship_size_bio.insert(key.to_string());
                }
            }
        }
        for (_, doc) in load_dir(&common.join("section_templates"), warnings) {
            let local = vars.with_local(&doc);
            for f in &doc.fields {
                let Node::Block(b) = &f.value else { continue };
                if f.key != "ship_section_template" {
                    continue;
                }
                let Some(key) = b.string("key") else { continue };
                let (cost, bio) = (build_cost(b, &local, false), build_cost(b, &local, true));
                if bio != cost {
                    w.section_cost_bio.insert(key.clone(), bio);
                }
                w.section_cost.insert(key, cost);
            }
        }
        for (_, doc) in load_dir(&common.join("federation_laws"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                if let Some(v) = b
                    .block("modifier")
                    .and_then(|m| m.str("federation_fleet_contribution_factor"))
                    .and_then(|x| local.number(x))
                {
                    w.federation_fleet_contribution.insert(key.to_string(), v);
                }
            }
        }
        // defines: NAME = number, inside NGameplay = { ... } and friends
        for (_, doc) in load_dir(&common.join("defines"), warnings) {
            for (_, b) in definitions(&doc) {
                for f in &b.fields {
                    if let Some(v) = f.value.as_str().and_then(|x| x.parse::<f64>().ok()) {
                        w.defines.insert(f.key.clone(), v);
                    }
                }
            }
        }
        w
    }

    /// Base habitability of a species (its traits) on a planet of `class`
    /// with these planet modifiers and deposits, from the files only:
    /// trait `pc_<class>_habitability` + class tolerance + trait, modifier
    /// and deposit `pop_environment_tolerance`, kept between the floor and 100%.
    /// Techs, traditions, civics and buildings are not included.
    pub fn base_habitability(
        &self,
        traits: &[String],
        class: &str,
        modifiers: &[String],
        deposits: &[String],
    ) -> f64 {
        self.habitability(traits, class, modifiers, deposits, EmpireHab::default())
    }

    /// A species' habitability on a planet, as the game works it out: the
    /// planet class's tolerance, the species traits (including their
    /// planet-dependent blocks), the planet's modifiers and deposits and the
    /// empire's own modifiers, held between the floor and the ceiling.
    pub fn habitability(
        &self,
        traits: &[String],
        class: &str,
        modifiers: &[String],
        deposits: &[String],
        empire: EmpireHab,
    ) -> f64 {
        let pc = self.planet_classes.get(class);
        let climate = pc.and_then(|c| c.climate.clone());
        let mut v = pc.map_or(0.0, |c| c.tolerance) + empire.tolerance;
        let mut floor = self
            .defines
            .get("HABITABILITY_FLOOR")
            .copied()
            .unwrap_or(0.0)
            + empire.floor;
        let mut ceil = self
            .defines
            .get("HABITABILITY_CEIL")
            .copied()
            .unwrap_or(1.0)
            + empire.ceil;
        let here = |key: &str, value: &str| -> Option<bool> {
            match key {
                "is_planet_class" => Some(value == class),
                "has_climate" => climate.as_deref().map(|c| c == value),
                "has_modifier" => Some(modifiers.iter().any(|m| m == value)),
                "exists" if value == "planet" => Some(true),
                _ => None,
            }
        };
        for t in traits.iter().filter_map(|t| self.hab_traits.get(t)) {
            v += t.classes.get(class).copied().unwrap_or(0.0) + t.tolerance;
            floor += t.floor;
            ceil += t.ceil;
            for (c, fields) in &t.triggered {
                if eval3(c, &here) != Some(true) {
                    continue;
                }
                for (k, x) in fields {
                    match k.as_str() {
                        "pop_environment_tolerance" => v += x,
                        "habitability_floor_add" => floor += x,
                        "habitability_ceil_add" => ceil += x,
                        _ if k.strip_suffix("_habitability") == Some(class) => v += x,
                        _ => {}
                    }
                }
            }
        }
        v += self.tolerance_from(modifiers, deposits);
        v.min(ceil).max(floor)
    }

    /// Σ `pop_environment_tolerance` of planet modifiers and deposits.
    pub fn tolerance_from(&self, modifiers: &[String], deposits: &[String]) -> f64 {
        let m: f64 = modifiers
            .iter()
            .filter_map(|k| self.static_modifiers.get(k))
            .flatten()
            .filter(|(k, _)| k == "pop_environment_tolerance")
            .map(|(_, v)| v)
            .sum();
        let d: f64 = deposits
            .iter()
            .filter_map(|k| self.deposits.get(k))
            .flat_map(|d| &d.planet_modifier)
            .filter(|(k, _)| k == "pop_environment_tolerance")
            .map(|(_, v)| v)
            .sum();
        m + d
    }

    /// District slots: size + Σ `planet_max_districts_add` of blockers and planet
    /// modifiers, times (1 + Σ `planet_max_districts_mult`), rounded down.
    pub fn district_slots(&self, size: i64, modifiers: &[String], deposits: &[String]) -> i64 {
        let fields = modifiers
            .iter()
            .filter_map(|k| self.static_modifiers.get(k))
            .flatten()
            .chain(
                deposits
                    .iter()
                    .filter_map(|k| self.deposits.get(k))
                    .flat_map(|d| &d.planet_modifier),
            );
        let (mut add, mut mult) = (0.0, 0.0);
        for (k, v) in fields {
            match k.as_str() {
                "planet_max_districts_add" => add += v,
                "planet_max_districts_mult" => mult += v,
                _ => {}
            }
        }
        (((size as f64 + add) * (1.0 + mult)).floor() as i64).max(0)
    }
}

/// Weapon rows from the `component_templates/*.csv` tables (`key;cost;power;min_damage;...`):
/// the header line names the columns, `#` lines are comments.
fn weapon_tables(dir: &Path) -> BTreeMap<String, CombatStats> {
    let mut out = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut files: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")))
        .collect();
    files.sort();
    for f in files {
        let Ok(bytes) = std::fs::read(&f) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut header: Vec<String> = Vec::new();
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}');
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let cells: Vec<&str> = line.split(';').map(str::trim).collect();
            if cells.first() == Some(&"key") {
                header = cells.iter().map(|c| c.to_string()).collect();
                continue;
            }
            if header.is_empty() || cells.first().is_none_or(|c| c.is_empty()) {
                continue;
            }
            let get = |name: &str| -> Option<f64> {
                let i = header.iter().position(|h| h == name)?;
                cells.get(i)?.parse::<f64>().ok()
            };
            out.insert(
                cells[0].to_string(),
                CombatStats {
                    min_damage: get("min_damage").unwrap_or(0.0),
                    max_damage: get("max_damage").unwrap_or(0.0),
                    hull_damage: get("hull_damage").unwrap_or(1.0),
                    shield_damage: get("shield_damage").unwrap_or(1.0),
                    shield_penetration: get("shield_penetration").unwrap_or(0.0),
                    armor_damage: get("armor_damage").unwrap_or(1.0),
                    armor_penetration: get("armor_penetration").unwrap_or(0.0),
                    accuracy: get("accuracy").unwrap_or(0.0),
                    tracking: get("tracking").unwrap_or(0.0),
                    range: get("range").unwrap_or(0.0),
                    cooldown: get("cooldown").unwrap_or(1.0),
                    count: 1.0,
                },
            );
        }
    }
    out
}

/// What one ship part costs to build: its `resources.cost` blocks added up,
/// each scaled by its own `mult` (bio parts are priced in food with
/// `mult = @alloy_to_food_cost_ratio`). A block with a `trigger` counts when it
/// holds for an empire's own design: never space fauna, and bio ships or not as
/// `bio` says. Triggers on anything else are counted.
fn build_cost(b: &Block, local: &ScriptVars, bio: bool) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for r in b.get_all("resources").filter_map(Node::as_block) {
        for c in r.get_all("cost").filter_map(Node::as_block) {
            if let Some(t) = c.block("trigger") {
                let holds = eval3(&Cond::from_block(t), &|k, v| match k {
                    "is_design_space_fauna" => Some(v == "no"),
                    "country_uses_bio_ships" => Some((v == "yes") == bio),
                    _ => None,
                });
                if holds == Some(false) {
                    continue;
                }
            }
            let mult = c.str("mult").and_then(|x| local.number(x)).unwrap_or(1.0);
            for (k, v) in numbers(c, local) {
                if k != "mult" {
                    *out.entry(k).or_insert(0.0) += v * mult;
                }
            }
        }
    }
    out
}

fn numbers(b: &Block, local: &ScriptVars) -> Vec<(String, f64)> {
    b.fields
        .iter()
        .filter_map(|f| {
            f.value
                .as_str()
                .and_then(|x| local.number(x))
                .map(|v| (f.key.clone(), v))
        })
        .collect()
}

/// Three-valued check of a game condition: Some(true/false) when every
/// relevant leaf is known, None when it depends on something we cannot see.
pub fn eval3(c: &Cond, leaf: &dyn Fn(&str, &str) -> Option<bool>) -> Option<bool> {
    let all = |v: &[Cond]| {
        let mut unknown = false;
        for c in v {
            match eval3(c, leaf) {
                Some(false) => return Some(false),
                None => unknown = true,
                _ => {}
            }
        }
        if unknown {
            None
        } else {
            Some(true)
        }
    };
    let any = |v: &[Cond]| {
        let mut unknown = false;
        for c in v {
            match eval3(c, leaf) {
                Some(true) => return Some(true),
                None => unknown = true,
                _ => {}
            }
        }
        if unknown {
            None
        } else {
            Some(false)
        }
    };
    match c {
        Cond::All(v) => all(v),
        Cond::Any(v) => any(v),
        Cond::NoneOf(v) => any(v).map(|b| !b),
        Cond::NotAll(v) => all(v).map(|b| !b),
        Cond::Scope { inner, .. } => eval3(inner, leaf),
        Cond::Leaf { key, value, .. } => leaf(key, value.trim_matches('"')),
        Cond::Bare(_) => None,
    }
}

/// Every `key = value` leaf of a condition (for listing requirements).
pub fn leaves(c: &Cond, out: &mut Vec<(String, String)>) {
    match c {
        Cond::All(v) | Cond::Any(v) | Cond::NoneOf(v) | Cond::NotAll(v) => {
            v.iter().for_each(|c| leaves(c, out))
        }
        Cond::Scope { inner, .. } => leaves(inner, out),
        Cond::Leaf { key, value, .. } => {
            out.push((key.clone(), value.trim_matches('"').to_string()))
        }
        Cond::Bare(_) => {}
    }
}

/// The game's name for a modifier: `mod_<key>` or `MOD_<KEY>` in localisation.
/// Names built from empire-specific text the files cannot fill in (`$x$` with
/// no entry, `[Scripted]`) fall back to the job's name for job output and
/// upkeep (`planet_artisans_produces_mult` → "Artisan Jobs output"), else to
/// the key made readable.
pub fn modifier_name(loc: &crate::loc::Localisation, key: &str) -> String {
    let upper = key.to_ascii_uppercase();
    // country modifiers are localised with a COUNTRY_ prefix (`envoys_add` → MOD_COUNTRY_ENVOYS_ADD)
    for k in [
        format!("mod_{key}"),
        format!("MOD_{upper}"),
        format!("mod_country_{key}"),
        format!("MOD_COUNTRY_{upper}"),
    ] {
        if let Some(raw) = loc.raw(&k) {
            if complete_text(loc, raw, 0) {
                if let Some(t) = loc
                    .text(&k)
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                {
                    return t;
                }
            }
        }
    }
    for (suffix, what) in [("_produces_mult", "output"), ("_upkeep_mult", "upkeep")] {
        if let Some(job) = key.strip_suffix(suffix) {
            if let Some(t) = loc
                .text(job)
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
            {
                return format!("{t} {what}");
            }
        }
    }
    let bare = key
        .strip_suffix("_mult")
        .or_else(|| key.strip_suffix("_add"))
        .unwrap_or(key);
    let s = bare.replace('_', " ");
    match s.get(..1) {
        Some(c) => c.to_uppercase() + &s[1..],
        None => s,
    }
}

/// True when localised text can be filled in from the files alone: every
/// `$key$` it uses exists and is complete itself, and nothing is scripted
/// (`[GetFactorySwapPluralWithIcon]` depends on the empire).
fn complete_text(loc: &crate::loc::Localisation, raw: &str, depth: usize) -> bool {
    if depth > 4 || raw.contains('[') {
        return false;
    }
    raw.split('$').skip(1).step_by(2).all(|v| {
        let k = v.split('|').next().unwrap_or(v);
        loc.raw(k).is_some_and(|r| complete_text(loc, r, depth + 1))
    })
}

/// Every `add_research_option = <tech>` inside a block, at any depth.
fn collect_research_options(b: &stellaris_core::clausewitz::Block, out: &mut Vec<String>) {
    for f in &b.fields {
        if f.key == "add_research_option" {
            if let Some(t) = f.value.as_str() {
                out.push(t.to_string());
            }
        } else if let Some(inner) = f.value.as_block() {
            collect_research_options(inner, out);
        }
    }
}
