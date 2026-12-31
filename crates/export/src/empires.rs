//! The Empires section: every empire grouped by kind, with fleets, designs,
//! planets and resources, and who would fight on each side if the player
//! declared war on one of them.
//!
//! War rules (Stellaris 4.6.2), checked against the game files and saves:
//! - who is called in, and the words the game uses for it, are the
//!   `CALLED_BY_*` keys of `localisation/english/main_1_l_english.yml`:
//!   fellow federation members, defensive pact partners, guarantors, an
//!   overlord (when the agreement's `joins_subject_wars` is defensive or all)
//!   and subjects (when `joins_overlord_wars` is defensive or all), see
//!   `common/agreement_term_values/00_agreement_term_values.txt`;
//! - calls chain: whoever joins brings in their own partners (saves record
//!   it as `war.<id>.defenders.caller` pointing at a non-primary party);
//! - federation association "will act as a non-aggression pact between them
//!   and all members of the Federation" (ACTION_OFFER_FEDERATION_ASSOCIATION_DESC):
//!   associates neither defend the federation nor get defended by it. A save
//!   where the player fought an associate holds truces with it and its
//!   subjects only, none with the federation members;
//! - a subject that pledged Secret Fealty to the attacker fights for the
//!   attacker (MESSAGE_SECRET_FEALTY_DECLARED_WAR_DESC);
//! - war can't be declared on a defensive pact partner, a guaranteed empire,
//!   your federation associates, your own or a fellow federation member's
//!   subjects, or while any member of their federation has a truce with you
//!   (ACTION_DECLARE_WAR_* keys, `action_declare_war` in
//!   `common/diplomatic_actions/00_actions.txt`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use stellaris_core::ids::CountryId;
use stellaris_gamedata::GameData;
use stellaris_save::extract::empires::{Diplomacy, EmpireRecord, RelationFacts};
use stellaris_save::model::Snapshot;

use crate::report::{Named, Names};

#[derive(Debug, Clone, Serialize)]
pub struct EmpiresSection {
    pub you: EmpireCard,
    pub groups: Vec<EmpireGroup>,
    pub wars: Vec<WarCard>,
    pub federations: Vec<FederationCard>,
    /// How many listed countries the player has met.
    pub met: usize,
    pub listed: usize,
    /// Set when a brief keeps to your intel or leaves other empires out.
    #[serde(skip)]
    pub limited: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmpireGroup {
    pub key: String,
    pub name: String,
    pub total_power: f64,
    pub empires: Vec<EmpireCard>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ref {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Amount {
    pub key: String,
    pub name: String,
    pub amount: f64,
}

/// Whose fleet power holds more than its warships, for a note under the totals.
pub fn power_notes(e: &EmpiresSection) -> Vec<String> {
    let all = std::iter::once(&e.you).chain(e.groups.iter().flat_map(|g| g.empires.iter()));
    let mut out = Vec::new();
    for c in all {
        if c.special_power > 0.0 {
            let ships: Vec<String> = (c.special_ships.iter())
                .map(|h| format!("{} {}", h.count, h.name))
                .collect();
            out.push(format!(
                "{} includes {} of special ships ({}), which the game leaves out of an empire's fleet power.",
                if c.you { "Your fleet power" } else { c.name.as_str() },
                c.special_power.round(),
                ships.join(", ")
            ));
        }
        if c.you && c.arkship_power > 0.0 {
            out.push(format!(
                "Your arkships are {} of your fleet power, as the game counts them.",
                c.arkship_power.round()
            ));
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct HullCount {
    pub key: String,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DesignRow {
    pub name: String,
    pub hull: String,
    pub hull_key: String,
    pub count: usize,
    /// What's fitted, by part of the ship: weapons, strike craft, defence,
    /// auxiliary, core (reactor, drive, thrusters, sensors, computer).
    pub fit: Vec<FitGroup>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeciesCard {
    pub id: u64,
    pub name: String,
    pub plural: Option<String>,
    pub founder: bool,
    pub pops: f64,
    /// Share of the empire's pops.
    pub share: f64,
    /// The climate preference trait, if any.
    pub preference: Option<Named>,
    /// Every other trait.
    pub traits: Vec<Named>,
    /// Habitability on each settleable planet class: traits, class and the
    /// empire's own bonuses (techs, traditions...), before a planet's own modifiers.
    pub hab: Vec<HabCell>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HabCell {
    pub class: Named,
    pub climate: Option<String>,
    pub value: f64,
}

/// The nine climate classes, then Gaia: the worlds habitability decides.
const HAB_CLASSES: [&str; 10] = [
    "pc_continental",
    "pc_ocean",
    "pc_tropical",
    "pc_arid",
    "pc_desert",
    "pc_savannah",
    "pc_alpine",
    "pc_arctic",
    "pc_tundra",
    "pc_gaia",
];

fn species_cards(snap: &Snapshot, game: &GameData, e: &EmpireRecord) -> Vec<SpeciesCard> {
    let n = Names { game };
    let w = &game.world;
    // habitability with the empire's own bonuses (its techs, traditions, ...)
    let em = if e.header.country == snap.empire.country {
        crate::mods::empire_modifiers(snap, game)
    } else {
        crate::mods::country_modifiers(game, &e.header, &e.research, &e.traditions)
    };
    let ehab = stellaris_gamedata::world::EmpireHab {
        tolerance: em.get("pop_environment_tolerance"),
        floor: em.get("habitability_floor_add"),
        ceil: em.get("habitability_ceil_add"),
    };
    let founder = e.header.founder_species.map(|s| s.0);
    let total: f64 = e.species_pops.iter().map(|(_, p)| p).sum();
    let mut list: Vec<(u64, f64)> = e.species_pops.clone();
    if let Some(f) = founder {
        if !list.iter().any(|(s, _)| *s == f) {
            list.push((f, 0.0));
        }
    }
    // founder first, then by pops
    list.sort_by(|a, b| {
        (Some(b.0) == founder)
            .cmp(&(Some(a.0) == founder))
            .then(b.1.total_cmp(&a.1))
    });
    list.into_iter()
        .filter_map(|(sid, pops)| {
            let sp = snap.diplomacy.species.get(&sid)?;
            // the climate preference trait (`trait_pc_*_preference`); otherwise a
            // trait that sets one class high (machine and robot climate traits)
            let pref = sp
                .traits
                .iter()
                .find(|t| t.ends_with("_preference") && w.hab_traits.contains_key(*t))
                .or_else(|| {
                    sp.traits.iter().find(|t| {
                        w.hab_traits
                            .get(*t)
                            .is_some_and(|h| h.classes.values().any(|v| *v >= 0.75))
                    })
                });
            Some(SpeciesCard {
                id: sid,
                name: sp
                    .name
                    .as_ref()
                    .map(|t| game.loc.name(t))
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Unnamed species".into()),
                plural: sp
                    .plural
                    .as_ref()
                    .map(|t| game.loc.name(t))
                    .filter(|s| !s.trim().is_empty()),
                founder: Some(sid) == founder,
                pops,
                share: if total > 0.0 { pops / total } else { 0.0 },
                preference: pref.map(|t| n.key(t)),
                traits: sp
                    .traits
                    .iter()
                    .filter(|t| Some(*t) != pref)
                    .map(|t| n.key(t))
                    .collect(),
                hab: HAB_CLASSES
                    .iter()
                    .copied()
                    // a preference outside the nine climates (volcanic, habitat, hive...) is shown too
                    .chain(
                        pref.and_then(|t| w.hab_traits.get(t))
                            .and_then(|h| h.classes.iter().max_by(|a, b| a.1.total_cmp(b.1)))
                            .map(|(c, _)| c.as_str())
                            .filter(|c| !HAB_CLASSES.contains(c)),
                    )
                    .filter(|c| w.planet_classes.contains_key(*c))
                    .map(|c| HabCell {
                        class: n.key(c),
                        climate: w.planet_classes.get(c).and_then(|d| d.climate.clone()),
                        value: w.habitability(&sp.traits, c, &[], &[], ehab),
                    })
                    .collect(),
            })
        })
        .take(8)
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct FitGroup {
    pub key: String,
    pub name: String,
    pub items: Vec<FitItem>,
}

impl FitGroup {
    /// "Weapons: 3× Small Disruptor, 1× Small Flak".
    pub(crate) fn line(&self) -> String {
        let items: Vec<String> = (self.items.iter())
            .map(|i| format!("{}× {}", i.count, i.name))
            .collect();
        format!("{}: {}", self.name, items.join(", "))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FitItem {
    pub key: String,
    pub name: String,
    /// shield, armor, weapon, reactor... (see `ComponentDef::role`)
    pub role: String,
    pub count: usize,
    pub size: Option<String>,
    /// Energy, Kinetic, Explosive...: from the weapon's `weapon_type_` tag.
    pub damage: Option<String>,
}

/// Groups a design's fitted component keys by the part of the ship they fill.
pub(crate) fn fit_groups(game: &GameData, keys: &[String]) -> Vec<FitGroup> {
    const GROUPS: [(&str, &str, &[&str]); 5] = [
        (
            "weapons",
            "Weapons",
            &["weapon", "missile", "point_defence"],
        ),
        ("craft", "Strike craft", &["strike_craft"]),
        ("defence", "Defence", &["shield", "armor", "hull"]),
        ("aux", "Auxiliary", &["utility", "aura"]),
        (
            "core",
            "Core",
            &["reactor", "ftl", "thruster", "sensor", "computer"],
        ),
    ];
    let mut counted: Vec<(String, usize)> = Vec::new();
    for k in keys {
        match counted.iter_mut().find(|(x, _)| x == k) {
            Some(e) => e.1 += 1,
            None => counted.push((k.clone(), 1)),
        }
    }
    let mut out: Vec<FitGroup> = Vec::new();
    for (gk, gname, roles) in GROUPS {
        let mut items: Vec<FitItem> = counted
            .iter()
            .filter_map(|(k, c)| {
                let def = game.world.components.get(k);
                let role = def.map(|d| d.role.as_str()).unwrap_or("utility");
                roles.contains(&role).then(|| FitItem {
                    key: k.clone(),
                    name: game.loc.display(k),
                    role: role.to_string(),
                    count: *c,
                    size: def.and_then(|d| d.size.clone()),
                    damage: def
                        .and_then(|d| {
                            d.damage
                                .iter()
                                .find(|t| *t != "weapon_type_strike_craft")
                                .cloned()
                        })
                        .map(|t| {
                            let w = t.trim_start_matches("weapon_type_").replace('_', " ");
                            let mut c = w.chars();
                            c.next()
                                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                                .unwrap_or_default()
                        }),
                })
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        let rank = |r: &str| roles.iter().position(|x| *x == r).unwrap_or(9);
        items.sort_by(|a, b| {
            rank(&a.role)
                .cmp(&rank(&b.role))
                .then(b.count.cmp(&a.count))
                .then(a.name.cmp(&b.name))
        });
        out.push(FitGroup {
            key: gk.into(),
            name: gname.into(),
            items,
        });
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct ClassCount {
    pub key: String,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ColonyRow {
    pub name: String,
    pub class: Option<Named>,
    pub size: Option<i64>,
    pub pops: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FedRef {
    pub id: u64,
    pub name: String,
    /// President, Member or Associate.
    pub role: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmpireCard {
    pub id: u64,
    pub name: String,
    pub adjective: Option<String>,
    /// Empire, Fallen Empire, Awakened Empire, Marauders, Crisis...
    pub kind: String,
    pub type_key: String,
    pub you: bool,
    pub met: bool,
    pub communications: bool,
    pub intel: Option<i64>,
    pub flag: bool,
    /// Fleet power: the game's own figure and `special_power`.
    pub power: Option<f64>,
    /// The part of `power` in special ships (Behemoths, Colossi...), which the game leaves out
    /// of an empire's fleet power, and which ships those are.
    pub special_power: f64,
    pub special_ships: Vec<HullCount>,
    /// The part of `power` in a nomad's arkships.
    pub arkship_power: f64,
    /// Its energy and minerals are in its Operational Reserves, so `stock` has neither.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nomadic: bool,
    /// The Galactic Community declared it the Crisis.
    pub declared_crisis: bool,
    /// Rank by fleet power among all listed countries (1 = strongest).
    pub power_rank: Option<usize>,
    pub station_power: f64,
    pub economy_power: Option<f64>,
    pub tech_power: Option<f64>,
    pub victory_rank: Option<i64>,
    pub empire_size: Option<f64>,
    pub pops: Option<f64>,
    pub naval_used: Option<f64>,
    pub ethics: Vec<Named>,
    pub government: Option<Named>,
    pub authority: Option<Named>,
    pub civics: Vec<Named>,
    pub origin: Option<Named>,
    pub warships: usize,
    pub warfleets: usize,
    pub hulls: Vec<HullCount>,
    pub designs: Vec<DesignRow>,
    /// Founder species first, then by pops.
    pub species: Vec<SpeciesCard>,
    pub colonies: usize,
    pub controlled: usize,
    pub classes: Vec<ClassCount>,
    pub top_colonies: Vec<ColonyRow>,
    pub stock: Vec<Amount>,
    pub net: Vec<Amount>,
    pub federation: Option<FedRef>,
    pub overlord: Option<Ref>,
    pub subjects: Vec<Ref>,
    /// Short facts about this country and you ("Rivals you", "Truce until 2313.01.24").
    pub ties: Vec<String>,
    pub at_war_with_you: bool,
    /// Who fights if you declare war on them (only for countries war can be declared on).
    pub war: Option<WarPreview>,
    /// The game's word for its fleet against yours ("Superior"; "Unknown" when even that is
    /// beyond your intel): set, with `power` empty, when a brief keeps to your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_word: Option<String>,
    /// What your intel on it doesn't reach (government, colonies, pops, ...), when a brief
    /// keeps to your intel; those fields are left empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub locked: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Joiner {
    pub id: u64,
    pub name: String,
    pub power: f64,
    /// Why they join, in plain words.
    pub reason: String,
    /// The game's word for its fleet when a brief keeps to your intel and the exact figure
    /// is beyond it (`power` is then 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WarPreview {
    /// Reasons you can't declare war on them right now.
    pub blocked: Vec<String>,
    /// The target first, then everyone bound to defend it.
    pub enemies: Vec<Joiner>,
    pub enemy_power: f64,
    /// Linked to the defenders but staying out, with why (federation association
    /// is only a non-aggression pact).
    pub stays_out: Vec<Joiner>,
    /// Things the game asks of you before the war starts.
    pub notes: Vec<String>,
    /// You, then your subjects that join your offensive wars, then any of the
    /// defenders' subjects that pledged Secret Fealty to you.
    pub allies: Vec<Joiner>,
    pub ally_power: f64,
    /// The sides' fleets in the game's words, when a brief keeps to your intel and a
    /// figure on that side is beyond it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enemy_word: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ally_word: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WarSide {
    pub id: u64,
    pub name: String,
    /// How they came in (primary, defensive pact, subject...).
    pub call: String,
    pub power: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WarCard {
    pub id: u64,
    pub name: String,
    pub start_date: Option<String>,
    pub attackers: Vec<WarSide>,
    pub defenders: Vec<WarSide>,
    pub attacker_power: f64,
    pub defender_power: f64,
    pub goal: Option<String>,
    pub attacker_exhaustion: Option<f64>,
    pub defender_exhaustion: Option<f64>,
    pub involves_you: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attacker_word: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defender_word: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FederationCard {
    pub id: u64,
    pub name: String,
    pub president: Option<Ref>,
    pub members: Vec<Ref>,
    pub associates: Vec<Ref>,
    pub total_power: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_word: Option<String>,
}

/// Group key and display kind of a country type.
fn group_of(t: &str) -> (&'static str, &'static str) {
    match t {
        "default" => ("regular", "Empire"),
        "fallen_empire" => ("fallen", "Fallen Empire"),
        "awakened_fallen_empire" => ("fallen", "Awakened Empire"),
        "dormant_marauders" => ("marauders", "Marauders"),
        "awakened_marauders" => ("marauders", "Great Khan"),
        "ruined_marauders" => ("marauders", "Ruined Marauders"),
        "marauder_raiders" => ("marauders", "Raiders"),
        "nomad" => ("other", "Nomads"),
        "exiled" => ("other", "Exiles"),
        _ => ("crisis", "Crisis"),
    }
}

/// War can be declared on these (`diplomatic_wars = yes` in common/country_types).
fn declarable(t: &str) -> bool {
    matches!(
        t,
        "default"
            | "fallen_empire"
            | "awakened_fallen_empire"
            | "exiled"
            | "synth_queen"
            | "synth_queen_storm"
    )
}

/// Hull sort order: smallest to largest, then special hulls.
fn hull_rank(k: &str) -> (u32, String) {
    const ORDER: &[&str] = &[
        "corvette",
        "frigate",
        "destroyer",
        "cruiser",
        "battleship",
        "titan",
        "juggernaut",
        "colossus",
        "star_eater",
        "small_ship_fallen_empire",
        "large_ship_fallen_empire",
        "massive_ship_fallen_empire",
        "marauder_corvette",
        "marauder_destroyer",
        "marauder_cruiser",
        "marauder_galleon",
    ];
    let r = ORDER
        .iter()
        .position(|o| *o == k)
        .map(|p| p as u32)
        .unwrap_or_else(|| {
            // bio-ships: stage 1..3 sorts by stage
            if let Some(n) = k
                .rsplit("_stage_")
                .next()
                .and_then(|d| d.parse::<u32>().ok())
            {
                100 + n
            } else {
                200
            }
        });
    (r, k.to_string())
}

/// Display order; the first eight always show, others when the save records them.
const STOCK: &[&str] = &[
    "energy",
    "minerals",
    "food",
    "alloys",
    "consumer_goods",
    "influence",
    "unity",
    "trade",
    "volatile_motes",
    "exotic_gases",
    "rare_crystals",
    "sr_dark_matter",
    "sr_living_metal",
    "sr_zro",
];
const RESEARCH: [&str; 3] = [
    "physics_research",
    "society_research",
    "engineering_research",
];

/// Every resource the save records for the empire, in the game's usual order; research
/// summed into one line when asked.
fn amounts(n: &Names, map: &BTreeMap<String, f64>, research: bool) -> Vec<Amount> {
    let pos = |k: &str| STOCK.iter().position(|s| *s == k).unwrap_or(STOCK.len());
    let mut keys: Vec<&String> = map
        .keys()
        .filter(|k| !RESEARCH.contains(&k.as_str()))
        .collect();
    keys.sort_by(|a, b| pos(a).cmp(&pos(b)).then(a.cmp(b)));
    let mut out: Vec<Amount> = keys
        .into_iter()
        .filter_map(|k| {
            let v = map[k];
            (pos(k) < 8 || v.abs() >= 0.5).then(|| Amount {
                key: k.clone(),
                name: n.key(k).name,
                amount: v,
            })
        })
        .collect();
    if research {
        let r: f64 = RESEARCH.iter().filter_map(|k| map.get(*k)).sum();
        if r != 0.0 {
            out.push(Amount {
                key: "research".into(),
                name: "Research".into(),
                amount: r,
            });
        }
    }
    out
}

fn tie_tags(
    you: Option<&RelationFacts>,
    them: Option<&RelationFacts>,
    truce_years: f64,
) -> Vec<String> {
    let mut t = Vec::new();
    let (y, m) = (
        you.cloned().unwrap_or_default(),
        them.cloned().unwrap_or_default(),
    );
    if m.is_rival {
        t.push("Rivals you".into());
    }
    if y.is_rival {
        t.push("Your rival".into());
    }
    if let Some(start) = y.truce_start.as_ref().or(m.truce_start.as_ref()) {
        t.push(match add_years(start, truce_years) {
            Some(end) => format!("Truce until {end}"),
            None => format!("Truce since {start}"),
        });
    }
    if y.defensive_pact || m.defensive_pact {
        t.push("Defensive pact with you".into());
    }
    if y.non_aggression_pledge || m.non_aggression_pledge {
        t.push("Non-aggression pledge".into());
    }
    if y.commercial_pact || m.commercial_pact {
        t.push("Commercial pact".into());
    }
    if y.research_agreement || m.research_agreement {
        t.push("Research agreement".into());
    }
    if y.migration_access || m.migration_access {
        t.push("Migration treaty".into());
    }
    if y.borders || m.borders {
        t.push("Shares a border".into());
    }
    if y.embassy || m.embassy {
        t.push("Embassy".into());
    }
    t
}

/// "2303.01.24" + 10 years.
fn add_years(date: &str, years: f64) -> Option<String> {
    let mut it = date.splitn(2, '.');
    let y: i64 = it.next()?.parse().ok()?;
    let rest = it.next()?;
    Some(format!("{}.{rest}", y + years.round() as i64))
}

struct Links<'a> {
    d: &'a Diplomacy,
    fed_of: HashMap<u64, u64>,
    assoc_of: HashMap<u64, u64>,
    pacts: HashMap<u64, Vec<u64>>,
    /// subject → (overlord, joins_subject_wars)
    overlord: HashMap<u64, (u64, String)>,
    /// overlord → [(subject, joins_overlord_wars)]
    subjects: HashMap<u64, Vec<(u64, String)>>,
    /// subject → agreement preset (vassal, tributary...)
    preset: HashMap<u64, String>,
    /// guaranteed → its guarantors
    guarantors: HashMap<u64, Vec<u64>>,
    /// subject → the empire it secretly pledged to
    fealty: HashMap<u64, u64>,
}

/// Empires on one side of a war, each with why they are there.
type Side = Vec<(u64, String)>;

impl<'a> Links<'a> {
    fn new(d: &'a Diplomacy) -> Self {
        let mut l = Links {
            d,
            fed_of: HashMap::new(),
            assoc_of: HashMap::new(),
            pacts: HashMap::new(),
            overlord: HashMap::new(),
            subjects: HashMap::new(),
            preset: HashMap::new(),
            guarantors: HashMap::new(),
            fealty: HashMap::new(),
        };
        for f in &d.federations {
            for m in &f.members {
                l.fed_of.insert(m.0, f.id);
            }
            for a in &f.associates {
                l.assoc_of.insert(a.0, f.id);
            }
        }
        for (a, b) in &d.defensive_pacts {
            l.pacts.entry(a.0).or_default().push(b.0);
            l.pacts.entry(b.0).or_default().push(a.0);
        }
        for s in &d.subjects {
            let jsw = s.joins_subject_wars.clone().unwrap_or_default();
            let jow = s.joins_overlord_wars.clone().unwrap_or_default();
            l.overlord.insert(s.subject.0, (s.overlord.0, jsw));
            l.subjects
                .entry(s.overlord.0)
                .or_default()
                .push((s.subject.0, jow));
            if let Some(p) = &s.preset {
                l.preset.insert(s.subject.0, p.clone());
            }
        }
        for (g, c) in &d.guarantees {
            l.guarantors.entry(c.0).or_default().push(g.0);
        }
        for e in &d.empires {
            if let Some(f) = e.secret_fealty {
                l.fealty.insert(e.header.country.0, f.0);
            }
        }
        l
    }

    fn fed(&self, id: u64) -> Option<&stellaris_save::extract::empires::FederationRecord> {
        self.d.federations.iter().find(|f| f.id == id)
    }

    /// Everyone pulled into defending `target` against `attacker`, with the
    /// game's own words for why, and the defenders' subjects that switch to
    /// the attacker through Secret Fealty.
    fn defenders(
        &self,
        target: u64,
        attacker: u64,
        say: &dyn Fn(&str, u64, Option<u64>) -> String,
    ) -> (Side, Side) {
        let mut side: Vec<(u64, String)> = vec![(target, "Target".into())];
        let mut turned: Vec<(u64, String)> = Vec::new();
        let mut seen: BTreeSet<u64> = BTreeSet::from([target, attacker]);
        let mut i = 0;
        while i < side.len() {
            let d = side[i].0;
            let mut calls: Vec<(u64, String)> = Vec::new();
            if let Some(f) = self.fed_of.get(&d).and_then(|f| self.fed(*f)) {
                for m in &f.members {
                    calls.push((m.0, say("CALLED_BY_FEDERATION", d, None)));
                }
            }
            for p in self.pacts.get(&d).into_iter().flatten() {
                calls.push((*p, say("CALLED_BY_DEFENSIVE_PACT", d, None)));
            }
            for g in self.guarantors.get(&d).into_iter().flatten() {
                calls.push((*g, say("CALLED_BY_GUARANTEED", d, None)));
            }
            if let Some((o, jsw)) = self.overlord.get(&d) {
                if jsw == "defensive" || jsw == "all" {
                    calls.push((*o, say("CALLED_BY_SUBJECT", d, None)));
                }
            }
            for (s, jow) in self.subjects.get(&d).into_iter().flatten() {
                if self.fealty.get(s) == Some(&attacker) {
                    if seen.insert(*s) {
                        turned.push((*s, say("CALLED_BY_SECRET_FEALTY", attacker, None)));
                    }
                } else if jow == "defensive" || jow == "all" {
                    calls.push((*s, say("CALLED_BY_OVERLORD", d, Some(*s))));
                }
            }
            for (c, why) in calls {
                if seen.insert(c) {
                    side.push((c, why));
                }
            }
            i += 1;
        }
        (side, turned)
    }

    /// Empires tied to the defenders only by federation association, which the
    /// game treats as a non-aggression pact: they stay out.
    fn stays_out(
        &self,
        side: &[(u64, String)],
        attacker: u64,
        name: &dyn Fn(u64) -> String,
    ) -> Vec<(u64, String)> {
        let inside: BTreeSet<u64> = side.iter().map(|s| s.0).collect();
        let mut out: Vec<(u64, String)> = Vec::new();
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        for (d, _) in side {
            if let Some(f) = self.assoc_of.get(d).and_then(|f| self.fed(*f)) {
                for m in &f.members {
                    if !inside.contains(&m.0) && m.0 != attacker && seen.insert(m.0) {
                        out.push((
                            m.0,
                            format!(
                                "{} is only their associate: non-aggression, not defence",
                                name(*d)
                            ),
                        ));
                    }
                }
            }
            if let Some(f) = self.fed_of.get(d).and_then(|f| self.fed(*f)) {
                for a in &f.associates {
                    if !inside.contains(&a.0) && a.0 != attacker && seen.insert(a.0) {
                        out.push((
                            a.0,
                            format!(
                                "Only an associate of {}'s federation: non-aggression, not defence",
                                name(*d)
                            ),
                        ));
                    }
                }
            }
        }
        out
    }
}

/// The game's own words for why someone joins a war: `key` is the game's `CALLED_BY_…`
/// text, `caller` who called them in, `who` the subject when its agreement type matters.
fn call_words(
    game: &GameData,
    links: &Links,
    name: &dyn Fn(u64) -> String,
    key: &str,
    caller: u64,
    who: Option<u64>,
) -> String {
    let ty = who
        .and_then(|w| links.preset.get(&w))
        .map(|p| game.loc.display_any(&[&format!("preset_{p}"), p]))
        .unwrap_or_else(|| "Subject".into());
    let c = name(caller);
    game.loc
        .text_with(key, &[("CALLER", &c), ("TYPE", &ty)])
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| {
            format!(
                "{} {c}",
                key.trim_start_matches("CALLED_BY_")
                    .replace('_', " ")
                    .to_lowercase()
            )
        })
}

/// Who would defend one empire if it were attacked: it first, then everyone bound to
/// join, each with why; and who is linked to them but stays out.
#[derive(Debug, Clone)]
pub struct DefendingSide {
    pub target: u64,
    pub side: Vec<(u64, String)>,
    pub stays_out: Vec<(u64, String)>,
}

/// Who would defend each of `targets` if `attacker` declared war on it, by the same rules
/// as the war check: federations, defence pacts, guarantees, and overlords and subjects
/// that defend each other. `attacker` is never on a defending side; pass an id no empire
/// has to ask who would defend an empire against anyone. `d` may be diplomacy cut down to
/// what an empire's intel knows, as the galaxy map does.
pub fn defending_sides(
    d: &Diplomacy,
    game: &GameData,
    attacker: u64,
    targets: &[u64],
) -> Vec<DefendingSide> {
    let n = Names { game };
    let by_id: HashMap<u64, &EmpireRecord> =
        d.empires.iter().map(|e| (e.header.country.0, e)).collect();
    let name = |id: u64| -> String {
        by_id
            .get(&id)
            .map(|e| n.template(&e.header.name))
            .unwrap_or_else(|| format!("Country {id}"))
    };
    let links = Links::new(d);
    let say = |key: &str, caller: u64, who: Option<u64>| {
        call_words(game, &links, &name, key, caller, who)
    };
    targets
        .iter()
        .map(|&t| {
            let (side, _turned) = links.defenders(t, attacker, &say);
            let stays_out = links.stays_out(&side, attacker, &name);
            DefendingSide {
                target: t,
                side,
                stays_out,
            }
        })
        .collect()
}

pub fn empires(snap: &Snapshot, game: &GameData) -> Option<EmpiresSection> {
    let d = &snap.diplomacy;
    if d.empires.is_empty() {
        return None;
    }
    let n = Names { game };
    let player = snap.player.country.0;
    let truce_years = game
        .world
        .defines
        .get("TRUCE_YEARS")
        .copied()
        .unwrap_or(10.0);
    let by_id: HashMap<u64, &EmpireRecord> =
        d.empires.iter().map(|e| (e.header.country.0, e)).collect();
    let name = |id: u64| -> String {
        by_id
            .get(&id)
            .map(|e| n.template(&e.header.name))
            .unwrap_or_else(|| format!("Country {id}"))
    };
    let strength = |e: &EmpireRecord| e.military_power.map(|p| p + e.special_power);
    let power = |id: u64| by_id.get(&id).and_then(|e| strength(e)).unwrap_or(0.0);
    let links = Links::new(d);
    let say = |key: &str, caller: u64, who: Option<u64>| {
        call_words(game, &links, &name, key, caller, who)
    };
    let truce_of = |id: u64| -> Option<String> {
        by_id
            .get(&id)
            .and_then(|e| e.player_view.as_ref())
            .and_then(|r| r.truce_start.clone())
    };

    let mut ranked: Vec<(u64, f64)> = d
        .empires
        .iter()
        .map(|e| (e.header.country.0, strength(e).unwrap_or(0.0)))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let rank_of: HashMap<u64, usize> = ranked
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i + 1))
        .collect();

    let at_war: BTreeSet<u64> = d
        .wars
        .iter()
        .flat_map(|w| {
            let a: Vec<u64> = w.attackers.iter().map(|p| p.country.0).collect();
            let df: Vec<u64> = w.defenders.iter().map(|p| p.country.0).collect();
            if a.contains(&player) {
                df
            } else if df.contains(&player) {
                a
            } else {
                Vec::new()
            }
        })
        .collect();

    let nap: BTreeSet<(u64, u64)> = d.non_aggression.iter().map(|(a, b)| (a.0, b.0)).collect();

    let card = |e: &EmpireRecord| -> EmpireCard {
        let id = e.header.country.0;
        let you = id == player;
        let (gk, kind) = group_of(&e.country_type);
        let _ = gk;
        let mut hulls: Vec<HullCount> = e
            .hulls
            .iter()
            .map(|(k, c)| HullCount {
                key: k.clone(),
                name: n.key(k).name,
                count: *c,
            })
            .collect();
        hulls.sort_by_key(|h| hull_rank(&h.key));
        let special: Vec<HullCount> = (hulls.iter())
            .filter_map(|h| {
                let count = *e.special_hulls.get(&h.key)?;
                (e.special_power > 0.0).then(|| HullCount { count, ..h.clone() })
            })
            .collect();
        let designs = e
            .designs
            .iter()
            .take(12)
            .map(|x| DesignRow {
                name: x
                    .name
                    .as_ref()
                    .map(|t| game.loc.name(t))
                    .unwrap_or_else(|| "Unnamed design".into()),
                hull: n.key(&x.size).name,
                hull_key: x.size.clone(),
                count: x.count,
                fit: fit_groups(game, &x.components),
            })
            .collect();
        let mut classes: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for c in &e.colonies {
            if let Some(k) = &c.class {
                let nm = n.key(k).name;
                classes.entry(nm.clone()).or_insert((k.clone(), 0)).1 += 1;
            }
        }
        let mut classes: Vec<ClassCount> = classes
            .into_iter()
            .map(|(name, (key, count))| ClassCount { key, name, count })
            .collect();
        classes.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
        let mut cols: Vec<&stellaris_save::extract::empires::ColonyBrief> =
            e.colonies.iter().collect();
        cols.sort_by(|a, b| b.pops.unwrap_or(0.0).total_cmp(&a.pops.unwrap_or(0.0)));
        let top_colonies = cols
            .iter()
            .take(8)
            .map(|c| ColonyRow {
                name: n.template(&c.name),
                class: c.class.as_deref().map(|k| n.key(k)),
                size: c.size,
                pops: c.pops,
            })
            .collect();
        let federation = e
            .federation
            .map(|f| (f, false))
            .or(e.associated_federation.map(|f| (f, true)))
            .and_then(|(f, assoc)| {
                let fr = links.fed(f)?;
                Some(FedRef {
                    id: f,
                    name: n.template(&fr.name),
                    role: if assoc {
                        "Associate".into()
                    } else if fr.leader.map(|l| l.0) == Some(id) {
                        "President".into()
                    } else {
                        "Member".into()
                    },
                })
            });
        let met = you || e.player_view.as_ref().map(|r| r.contact).unwrap_or(false);
        let communications = you
            || e.player_view
                .as_ref()
                .map(|r| r.communications)
                .unwrap_or(false);
        let ties = if you {
            Vec::new()
        } else {
            tie_tags(e.player_view.as_ref(), e.their_view.as_ref(), truce_years)
        };

        let war = (!you && declarable(&e.country_type)).then(|| {
            let mut blocked = Vec::new();
            if at_war.contains(&id) {
                blocked.push("You are already at war with them".into());
            }
            if let Some(t) = ties.iter().find(|t| t.starts_with("Truce")) {
                blocked.push(t.clone());
            }
            if nap.contains(&(id.min(player), id.max(player))) {
                blocked.push("Non-aggression pledge with you".into());
            }
            let pf = links.fed_of.get(&player).copied();
            let pa = links.assoc_of.get(&player).copied();
            if let Some(f) = links.assoc_of.get(&id) {
                if pf == Some(*f) {
                    blocked.push("They are an associate of your federation".into());
                }
            }
            if let (Some(f), Some(tf)) = (pa, links.fed_of.get(&id)) {
                if f == *tf {
                    blocked.push("You are an associate of their federation".into());
                }
            }
            if pf.is_some() && pf == links.fed_of.get(&id).copied() {
                blocked.push("They are in your federation".into());
            }
            if links.overlord.get(&id).map(|o| o.0) == Some(player) {
                blocked.push("They are your subject".into());
            }
            let my_overlord = links.overlord.get(&player).map(|o| o.0);
            if let Some(o) = my_overlord {
                if o != id {
                    blocked.push(format!(
                        "As a subject you can only declare war on your overlord, {}",
                        name(o)
                    ));
                }
                if links.overlord.get(&id).map(|x| x.0) == Some(o) {
                    blocked.push("They are a fellow subject of your overlord".into());
                }
            }
            if links.pacts.get(&player).is_some_and(|p| p.contains(&id)) {
                blocked.push("You have a defensive pact with them".into());
            }
            if links
                .guarantors
                .get(&id)
                .is_some_and(|g| g.contains(&player))
            {
                blocked.push("You guarantee their independence".into());
            }
            if let (Some(pf), Some((o, _))) = (pf, links.overlord.get(&id)) {
                if links.fed_of.get(o) == Some(&pf) {
                    blocked.push(format!(
                        "They are a subject of {}, a member of your federation",
                        name(*o)
                    ));
                }
            }
            if let Some(f) = links.fed_of.get(&id).and_then(|f| links.fed(*f)) {
                for m in &f.members {
                    if m.0 != id {
                        if let Some(t) = truce_of(m.0) {
                            blocked.push(format!(
                                "Their federation partner {} has a truce with you (since {t})",
                                name(m.0)
                            ));
                        }
                    }
                }
            }
            let (sure, turned) = links.defenders(id, player, &say);
            let sure_ids: BTreeSet<u64> = sure.iter().map(|s| s.0).collect();
            let joiner = |(c, why): &(u64, String)| Joiner {
                id: *c,
                name: name(*c),
                power: power(*c),
                reason: why.clone(),
                word: None,
            };
            let enemies: Vec<Joiner> = sure.iter().map(joiner).collect();
            let stays_out: Vec<Joiner> = links
                .stays_out(&sure, player, &name)
                .iter()
                .map(joiner)
                .collect();
            let mut notes = Vec::new();
            if pf.is_some() {
                notes.push("You are in a federation: declaring war needs its vote".into());
            }
            let mut allies = vec![Joiner {
                id: player,
                name: name(player),
                power: power(player),
                reason: "You".into(),
                word: None,
            }];
            for (s, jow) in links.subjects.get(&player).into_iter().flatten() {
                if (jow == "offensive" || jow == "all") && !sure_ids.contains(s) {
                    allies.push(Joiner {
                        id: *s,
                        name: name(*s),
                        power: power(*s),
                        reason: say("CALLED_BY_OVERLORD", player, Some(*s)),
                        word: None,
                    });
                }
            }
            allies.extend(turned.iter().map(joiner));
            WarPreview {
                blocked,
                enemy_power: enemies.iter().map(|j| j.power).sum(),
                ally_power: allies.iter().map(|j| j.power).sum(),
                enemies,
                stays_out,
                notes,
                allies,
                enemy_word: None,
                ally_word: None,
            }
        });

        EmpireCard {
            id,
            name: n.template(&e.header.name),
            adjective: e.header.adjective.as_ref().map(|a| game.loc.name(a)),
            kind: kind.into(),
            type_key: e.country_type.clone(),
            you,
            met,
            communications,
            intel: e.intel,
            flag: e.header.flag.is_some(),
            power: strength(e),
            special_power: e.special_power,
            special_ships: special,
            arkship_power: e.arkship_power,
            declared_crisis: e.declared_crisis,
            power_rank: rank_of.get(&id).copied(),
            station_power: e.station_power,
            economy_power: e.economy_power,
            tech_power: e.tech_power,
            victory_rank: e.victory_rank,
            empire_size: e.empire_size,
            pops: e.num_pops,
            naval_used: e.naval_used,
            ethics: e.header.ethics.iter().map(|k| n.key(k)).collect(),
            government: e.header.government.as_deref().map(|k| n.key(k)),
            authority: e.header.authority.as_deref().map(|k| n.key(k)),
            civics: e.header.civics.iter().map(|k| n.key(k)).collect(),
            origin: e.header.origin.as_deref().map(|k| n.key(k)),
            warships: e.hulls.values().sum(),
            warfleets: e.warfleets,
            hulls,
            designs,
            species: species_cards(snap, game, e),
            colonies: e.colonies.len(),
            controlled: e.controlled_colonies,
            classes,
            top_colonies,
            stock: e
                .stockpile
                .as_ref()
                .map(|s| amounts(&n, s, false))
                .unwrap_or_default()
                .into_iter()
                // those of a nomad are one store that isn't in these figures
                .filter(|a| !e.header.nomadic || !["energy", "minerals"].contains(&a.key.as_str()))
                .collect(),
            nomadic: e.header.nomadic,
            net: if e.header.country.0 == snap.player.country.0 && e.budget_found {
                // with the monthly trades, as on every other page
                amounts(&n, &snap.economy.net, true)
            } else if e.budget_found {
                amounts(&n, &e.net, true)
            } else {
                Vec::new()
            },
            federation,
            overlord: e.overlord.map(|o| Ref {
                id: o.0,
                name: name(o.0),
            }),
            subjects: e
                .subjects
                .iter()
                .map(|s| Ref {
                    id: s.0,
                    name: name(s.0),
                })
                .collect(),
            ties,
            at_war_with_you: at_war.contains(&id),
            war,
            power_word: None,
            locked: Vec::new(),
        }
    };

    let you = card(by_id.get(&player)?);
    let mut groups: Vec<EmpireGroup> = [
        ("regular", "Empires"),
        ("fallen", "Fallen Empires"),
        ("marauders", "Marauders"),
        ("crisis", "Crisis"),
        ("other", "Others"),
    ]
    .iter()
    .map(|(k, nm)| EmpireGroup {
        key: k.to_string(),
        name: nm.to_string(),
        total_power: 0.0,
        empires: Vec::new(),
    })
    .collect();
    let mut met = 0;
    let mut listed = 0;
    for e in &d.empires {
        if e.header.country.0 == player {
            continue;
        }
        let (gk, _) = group_of(&e.country_type);
        let c = card(e);
        listed += 1;
        if c.met {
            met += 1;
        }
        if let Some(g) = groups.iter_mut().find(|g| g.key == gk) {
            g.total_power += c.power.unwrap_or(0.0);
            g.empires.push(c);
        }
    }
    for g in &mut groups {
        g.empires
            .sort_by(|a, b| b.power.unwrap_or(0.0).total_cmp(&a.power.unwrap_or(0.0)));
    }
    groups.retain(|g| !g.empires.is_empty());

    // existing wars: the save's call_type, in the game's words (CALLED_BY_<TYPE>,
    // with `defensive` = CALLED_BY_DEFENSIVE_PACT and `offensive` = CALLED_BY_OFFENSIVE_PACT)
    let call = |c: &Option<String>, caller: Option<u64>, who: u64| -> String {
        match c.as_deref() {
            Some("primary") => "Main party".into(),
            Some(t) => {
                let key = match t {
                    "defensive" => "CALLED_BY_DEFENSIVE_PACT".to_string(),
                    "offensive" => "CALLED_BY_OFFENSIVE_PACT".to_string(),
                    other => format!("CALLED_BY_{}", other.to_uppercase()),
                };
                match caller {
                    Some(cl) if game.loc.contains(&key) => say(&key, cl, Some(who)),
                    _ => t.replace('_', " "),
                }
            }
            None => String::new(),
        }
    };
    let wars = d
        .wars
        .iter()
        .map(|w| {
            let side = |ps: &[stellaris_save::extract::empires::WarParty]| -> Vec<WarSide> {
                ps.iter()
                    .map(|p| WarSide {
                        id: p.country.0,
                        name: name(p.country.0),
                        call: call(
                            &p.call_type,
                            p.caller.map(|c| c.0).filter(|c| *c != u64::from(u32::MAX)),
                            p.country.0,
                        ),
                        power: power(p.country.0),
                        word: None,
                    })
                    .collect()
            };
            let attackers = side(&w.attackers);
            let defenders = side(&w.defenders);
            WarCard {
                id: w.id,
                name: w
                    .name
                    .as_ref()
                    .map(|t| game.loc.name(t))
                    .unwrap_or_else(|| "War".into()),
                start_date: w.start_date.clone(),
                attacker_power: attackers.iter().map(|s| s.power).sum(),
                defender_power: defenders.iter().map(|s| s.power).sum(),
                involves_you: attackers
                    .iter()
                    .chain(defenders.iter())
                    .any(|s| s.id == player),
                attackers,
                defenders,
                goal: w
                    .attacker_goal
                    .as_deref()
                    .map(|g| game.loc.display_any(&[&format!("war_goal_{g}"), g])),
                attacker_exhaustion: w.attacker_exhaustion,
                defender_exhaustion: w.defender_exhaustion,
                attacker_word: None,
                defender_word: None,
            }
        })
        .collect();

    let federations = d
        .federations
        .iter()
        .map(|f| {
            let r = |c: &CountryId| Ref {
                id: c.0,
                name: name(c.0),
            };
            FederationCard {
                id: f.id,
                name: n.template(&f.name),
                president: f.leader.as_ref().map(r),
                members: f.members.iter().map(r).collect(),
                associates: f.associates.iter().map(r).collect(),
                total_power: f.members.iter().map(|m| power(m.0)).sum(),
                power_word: None,
            }
        })
        .collect();

    Some(EmpiresSection {
        you,
        groups,
        wars,
        federations,
        met,
        listed,
        limited: false,
    })
}
