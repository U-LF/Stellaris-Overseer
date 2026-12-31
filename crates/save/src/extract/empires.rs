//! Every empire in the galaxy, the ties that pull countries into wars, and the
//! wars being fought. Field paths are documented in docs/save-format.md
//! ("Empires and diplomacy").

use std::collections::{BTreeMap, HashMap};

use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::ids::*;
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::header::{empire_header, EmpireHeader};
use super::planets::block_of;
use super::Ctx;
use crate::gamestate::Gamestate;
use crate::model::ResourceMap;

/// Country types worth listing (`country.<id>.type`); fauna, enclaves,
/// primitives, factions and event countries are left out.
pub fn listed_type(t: &str) -> bool {
    matches!(
        t,
        "default"
            | "fallen_empire"
            | "awakened_fallen_empire"
            | "dormant_marauders"
            | "awakened_marauders"
            | "ruined_marauders"
            | "marauder_raiders"
            | "swarm"
            | "extradimensional"
            | "extradimensional_2"
            | "extradimensional_3"
            | "ai_empire"
            | "gray_goo"
            | "synth_queen"
            | "synth_queen_storm"
            | "voidworms_crisis"
            | "the_reckoning"
            | "nomad"
            | "exiled"
    )
}

#[derive(Debug, Clone, serde::Serialize, Default)]
pub struct Diplomacy {
    pub empires: Vec<EmpireRecord>,
    pub federations: Vec<FederationRecord>,
    /// Active overlord–subject agreements.
    pub subjects: Vec<SubjectRecord>,
    /// Country pairs with `relation.defensive_pact=yes` (each pair once).
    pub defensive_pacts: Vec<(CountryId, CountryId)>,
    /// Country pairs with `relation.non_aggression_pledge=yes` (each pair once).
    pub non_aggression: Vec<(CountryId, CountryId)>,
    /// `species_db` entries of every species living in a listed empire.
    pub species: BTreeMap<u64, crate::model::Species>,
    /// (guarantor, guaranteed) from `relation.guarantee=yes` on the guarantor's
    /// entry for the guaranteed country.
    pub guarantees: Vec<(CountryId, CountryId)>,
    pub wars: Vec<WarRecord>,
    /// Every country the player has a `relations_manager` entry for, with its
    /// `type` (primitives and enclaves included, unlike `empires`).
    #[serde(default)]
    pub player_relations: Vec<(CountryId, String)>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EmpireRecord {
    pub header: EmpireHeader,
    /// `country.type`
    pub country_type: String,
    /// `country.military_power`: warships only, as the game shows it. A nomad's arkships
    /// count, special ships (see `special_power`) don't.
    pub military_power: Option<f64>,
    /// Σ `fleet.military_power` of the special ships (`shipclass_military_special`: Behemoths,
    /// Colossi, Star-Eaters...), which the game leaves out of `military_power`.
    pub special_power: f64,
    /// Those ships by `ship_size` (they are in `hulls` too).
    pub special_hulls: BTreeMap<String, usize>,
    /// What a nomad's arkships add to `military_power`.
    pub arkship_power: f64,
    /// `flags.declared_crisis`: the Galactic Community declared it the Crisis.
    pub declared_crisis: bool,
    pub economy_power: Option<f64>,
    pub tech_power: Option<f64>,
    pub victory_rank: Option<i64>,
    pub empire_size: Option<f64>,
    pub num_pops: Option<f64>,
    pub naval_used: Option<f64>,
    /// Σ `fleet.military_power` of station fleets (starbases, platforms), without arkships.
    pub station_power: f64,
    /// Warship fleets (`ship_class` military or military_special).
    pub warfleets: usize,
    /// Warships by `ship_size` (the ship's own growth stage for bio-ships).
    pub hulls: BTreeMap<String, usize>,
    /// Designs of the warships in service: (design name, ship_size) → count.
    pub designs: Vec<DesignCount>,
    /// Colonies the country owns (`owned_planets`, colony ids).
    pub colonies: Vec<ColonyBrief>,
    /// `controlled_colonies` count (includes occupied colonies).
    pub controlled_colonies: usize,
    pub stockpile: Option<ResourceMap>,
    /// Σ `budget.current_month.balance`
    pub net: ResourceMap,
    pub budget_found: bool,
    pub federation: Option<u64>,
    pub associated_federation: Option<u64>,
    pub overlord: Option<CountryId>,
    pub subjects: Vec<CountryId>,
    /// Σ `colony.species_information.<species>.num_pops` over its colonies,
    /// largest first.
    pub species_pops: Vec<(u64, f64)>,
    /// `modules.standard_diplomacy_module.secret_fealty`: the empire this
    /// subject has secretly pledged to switch to.
    pub secret_fealty: Option<CountryId>,
    /// The player's relation entry for this country (None for the player).
    pub player_view: Option<RelationFacts>,
    /// This country's relation entry for the player.
    pub their_view: Option<RelationFacts>,
    /// `intel_manager.intel` entry of the player for this country.
    pub intel: Option<i64>,
    /// Its researched techs (with levels), traditions and ascension perks, for
    /// working out its own modifiers (not written out).
    #[serde(skip)]
    pub research: Vec<crate::model::ResearchedTech>,
    /// What its mining and its research stations earned this month
    /// (`budget.current_month.income.orbital_mining_deposits` and `orbital_research_deposits`),
    /// for working out what its stations add to a deposit (not written out).
    #[serde(skip)]
    pub station_income: [ResourceMap; 2],
    /// A nomad: the empires its waylines are joined with by a pact
    /// (`waystation_networks_manager.connected_countries`; not written out).
    #[serde(skip)]
    pub wayline_partners: Vec<u64>,
    #[serde(skip)]
    pub traditions: crate::model::Traditions,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DesignCount {
    pub name: Option<NameTemplate>,
    pub size: String,
    pub count: usize,
    /// Component template keys fitted on this growth stage: every
    /// `section.component.template` (repeats kept) then each `required_component`.
    pub components: Vec<String>,
    /// The actual designs under this name and hull, for pricing the ships (not
    /// written out): designs that share a name can carry different parts.
    #[serde(skip)]
    pub builds: Vec<DesignBuild>,
}

/// Ships of one design at one growth stage: how many, the section templates
/// (`section.template`) and the parts (as in [`DesignCount::components`]).
#[derive(Debug, Clone, Default)]
pub struct DesignBuild {
    pub count: usize,
    pub sections: Vec<String>,
    pub components: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ColonyBrief {
    pub planet: Option<PlanetId>,
    pub name: Option<NameTemplate>,
    pub class: Option<String>,
    pub size: Option<i64>,
    pub pops: Option<f64>,
}

/// One side's `relations_manager.relation` entry (owner → country).
#[derive(Debug, Clone, serde::Serialize, Default)]
pub struct RelationFacts {
    pub contact: bool,
    pub communications: bool,
    pub is_rival: bool,
    pub borders: bool,
    pub closed_borders: bool,
    pub defensive_pact: bool,
    pub non_aggression_pledge: bool,
    pub commercial_pact: bool,
    pub research_agreement: bool,
    pub migration_access: bool,
    pub embassy: bool,
    pub alliance: bool,
    /// `guarantee=yes`: the owner guarantees this country's independence.
    pub guarantee: bool,
    /// `truce` → `truce.<id>.start_date`
    pub truce_start: Option<String>,
    pub truce_type: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FederationRecord {
    pub id: u64,
    pub name: Option<NameTemplate>,
    pub leader: Option<CountryId>,
    pub members: Vec<CountryId>,
    pub associates: Vec<CountryId>,
    /// `federation_progression.perks[].type`
    #[serde(default)]
    pub perks: Vec<String>,
    /// `federation_progression.laws`: the law chosen in each category.
    #[serde(default)]
    pub laws: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SubjectRecord {
    pub overlord: CountryId,
    pub subject: CountryId,
    /// `term_data.agreement_preset`
    pub preset: Option<String>,
    /// `discrete_terms` joins_overlord_wars: none / defensive / offensive / all.
    pub joins_overlord_wars: Option<String>,
    /// `discrete_terms` joins_subject_wars: none / defensive / offensive / all.
    pub joins_subject_wars: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct WarRecord {
    pub id: u64,
    pub name: Option<NameTemplate>,
    pub start_date: Option<String>,
    pub attackers: Vec<WarParty>,
    pub defenders: Vec<WarParty>,
    pub attacker_goal: Option<String>,
    pub defender_goal: Option<String>,
    pub attacker_exhaustion: Option<f64>,
    pub defender_exhaustion: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct WarParty {
    pub country: CountryId,
    pub call_type: Option<String>,
    pub caller: Option<CountryId>,
}

/// A ship design as saved: its name and what each growth stage carries.
#[derive(Default)]
pub(super) struct DesignInfo {
    pub name: Option<NameTemplate>,
    stages: Vec<DesignStage>,
}

/// One growth stage of a design (only bio-ships have more than one).
#[derive(Clone, Default)]
pub(super) struct DesignStage {
    /// `ship_size`, "unknown" when the save has none.
    pub size: String,
    /// As in [`DesignCount::components`].
    pub components: Vec<String>,
    /// `section.template`
    pub sections: Vec<String>,
}

impl DesignInfo {
    pub fn read(ctx: &Ctx, id: ShipDesignId) -> Result<Self> {
        let Some(b) = block_of(ctx.designs.get(id)?) else {
            return Ok(Self::default());
        };
        Ok(Self {
            name: b.get("name").and_then(NameTemplate::from_node),
            stages: b
                .block("growth_stages")
                .map(|g| {
                    g.item_blocks()
                        .map(|st| DesignStage {
                            size: known_size(st.string("ship_size")),
                            components: stage_components(st),
                            sections: stage_sections(st),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    /// The stage a ship has grown to, or the first when the design has no such stage.
    pub fn stage(&self, growth: usize) -> DesignStage {
        (self.stages.get(growth).or_else(|| self.stages.first()))
            .cloned()
            .unwrap_or_else(|| DesignStage {
                size: known_size(None),
                ..Default::default()
            })
    }
}

fn known_size(size: Option<String>) -> String {
    size.filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

/// A design's name, how many ships use it, the components they carry, and each
/// actual design (id, growth stage) under it.
type DesignTally = (
    Option<NameTemplate>,
    usize,
    Vec<String>,
    BTreeMap<(u64, usize), DesignBuild>,
);

fn stage_sections(st: &Block) -> Vec<String> {
    st.get_all("section")
        .filter_map(Node::as_block)
        .filter_map(|sec| sec.string("template"))
        .collect()
}

fn stage_components(st: &Block) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for sec in st.get_all("section").filter_map(Node::as_block) {
        for c in sec.get_all("component").filter_map(Node::as_block) {
            if let Some(t) = c.string("template") {
                out.push(t);
            }
        }
    }
    out.extend(
        st.get_all("required_component")
            .filter_map(Node::as_str)
            .map(str::to_string),
    );
    out
}

fn yes(b: &Block, k: &str) -> bool {
    b.bool(k).unwrap_or(false)
}

fn relation_facts(
    r: &Block,
    truces: &HashMap<u64, (Option<String>, Option<String>)>,
) -> RelationFacts {
    let truce = r.u64("truce").and_then(|t| truces.get(&t));
    RelationFacts {
        contact: yes(r, "contact"),
        communications: yes(r, "communications"),
        is_rival: yes(r, "is_rival"),
        borders: yes(r, "borders"),
        closed_borders: yes(r, "closed_borders"),
        defensive_pact: yes(r, "defensive_pact"),
        non_aggression_pledge: yes(r, "non_aggression_pledge"),
        commercial_pact: yes(r, "commercial_pact"),
        research_agreement: yes(r, "research_agreement"),
        migration_access: yes(r, "migration_access"),
        embassy: yes(r, "embassy"),
        alliance: yes(r, "alliance"),
        guarantee: yes(r, "guarantee"),
        truce_start: truce.and_then(|t| t.0.clone()),
        truce_type: truce.and_then(|t| t.1.clone()),
    }
}

fn relations(c: &Block) -> Vec<Block> {
    c.block("relations_manager")
        .map(|rm| {
            rm.get_all("relation")
                .filter_map(Node::as_block)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn country_ids(b: Option<&Block>) -> Vec<CountryId> {
    b.map(|b| b.items_u64().into_iter().map(CountryId).collect())
        .unwrap_or_default()
}

fn opt_id(c: &Block, k: &str) -> Option<u64> {
    c.u64(k).filter(|v| *v != NONE_ID)
}

/// Reads every listed empire, federations, subject terms, pacts and wars.
pub fn diplomacy(gs: &Gamestate, ctx: &Ctx, player: CountryId) -> Result<Diplomacy> {
    let mut out = Diplomacy::default();
    let countries = gs.database(&["country"])?;

    // truce.<id> = { start_date truce_type }
    let mut truces = HashMap::new();
    if let Ok(db) = gs.database(&["truce"]) {
        for k in db.keys() {
            if let (Ok(id), Some(t)) = (k.parse::<u64>(), block_of(db.get(k)?)) {
                truces.insert(id, (t.string("start_date"), t.string("truce_type")));
            }
        }
    }

    // the player's view of everyone, and the intel it has on them
    let player_block = block_of(countries.get(player)?);
    let mut player_rel: HashMap<u64, RelationFacts> = HashMap::new();
    let mut intel: HashMap<u64, i64> = HashMap::new();
    if let Some(p) = &player_block {
        for r in relations(p) {
            if let Some(c) = r.u64("country") {
                player_rel.insert(c, relation_facts(&r, &truces));
            }
        }
        // intel = { { <country> { intel=N stale_intel={...} } } ... }
        if let Some(im) = p.path_block(&["intel_manager", "intel"]) {
            for item in im.item_blocks() {
                let id = item.items.iter().find_map(Node::as_u64);
                let v = item.item_blocks().find_map(|b| b.i64("intel"));
                if let (Some(id), Some(v)) = (id, v) {
                    intel.insert(id, v);
                }
            }
        }
    }

    let mut design_names: HashMap<u64, DesignInfo> = HashMap::new();
    let mut pacts = std::collections::BTreeSet::new();
    let mut naps = std::collections::BTreeSet::new();
    let mut guarantees = std::collections::BTreeSet::new();

    for key in countries.keys() {
        let Ok(id) = key.parse::<u64>() else { continue };
        let Some(c) = block_of(countries.get(key)?) else {
            continue;
        };
        let rels = relations(&c);
        for r in &rels {
            if let Some(other) = r.u64("country") {
                let pair = (id.min(other), id.max(other));
                if yes(r, "defensive_pact") {
                    pacts.insert(pair);
                }
                if yes(r, "non_aggression_pledge") {
                    naps.insert(pair);
                }
                if yes(r, "guarantee") {
                    guarantees.insert((id, other));
                }
            }
        }
        let ctype = c.string("type").unwrap_or_default();
        if player_rel.contains_key(&id) {
            out.player_relations.push((CountryId(id), ctype.clone()));
        }
        if !listed_type(&ctype) && id != player.0 {
            continue;
        }
        out.empires.push(empire(
            ctx,
            CountryId(id),
            &c,
            ctype,
            &rels,
            player,
            &player_rel,
            &intel,
            &truces,
            &mut design_names,
        )?);
    }
    out.defensive_pacts = pacts
        .into_iter()
        .map(|(a, b)| (CountryId(a), CountryId(b)))
        .collect();
    out.non_aggression = naps
        .into_iter()
        .map(|(a, b)| (CountryId(a), CountryId(b)))
        .collect();
    out.guarantees = guarantees
        .into_iter()
        .map(|(a, b)| (CountryId(a), CountryId(b)))
        .collect();

    // species_db entries: founders and everyone living in a listed empire
    let mut want: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
    for e in &out.empires {
        want.extend(e.header.founder_species.map(|s| s.0));
        want.extend(e.species_pops.iter().map(|(s, _)| *s));
    }
    for sid in want {
        if let Some(b) = block_of(ctx.species.get(SpeciesRef(sid))?) {
            out.species.insert(sid, crate::extract::species_record(&b));
        }
    }

    // federation.<id> = { name members associates leader }
    if let Ok(db) = gs.database(&["federation"]) {
        for k in db.keys() {
            let (Ok(id), Some(f)) = (k.parse::<u64>(), block_of(db.get(k)?)) else {
                continue;
            };
            out.federations.push(FederationRecord {
                id,
                name: f.get("name").and_then(NameTemplate::from_node),
                leader: opt_id(&f, "leader").map(CountryId),
                members: country_ids(f.block("members")),
                associates: country_ids(f.block("associates")),
                perks: f
                    .path_block(&["federation_progression", "perks"])
                    .map(|p| p.item_blocks().filter_map(|b| b.string("type")).collect())
                    .unwrap_or_default(),
                laws: f
                    .path_block(&["federation_progression", "laws"])
                    .map(|l| {
                        l.fields
                            .iter()
                            .filter_map(|x| {
                                x.value.as_str().map(|v| v.trim_matches('"').to_string())
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
    }

    // agreements.agreements.<id> = { owner target active_status term_data }
    if let Ok(db) = gs.database(&["agreements", "agreements"]) {
        for k in db.keys() {
            let Some(a) = block_of(db.get(k)?) else {
                continue;
            };
            if a.string("active_status").as_deref() != Some("active") {
                continue;
            }
            let (Some(o), Some(t)) = (a.u64("owner"), a.u64("target")) else {
                continue;
            };
            let td = a.block("term_data");
            let term = |name: &str| -> Option<String> {
                td?.block("discrete_terms")?
                    .item_blocks()
                    .find(|b| b.string("key").as_deref() == Some(name))
                    .and_then(|b| b.string("value"))
                    .map(|v| v.trim_start_matches(&format!("{name}_")).to_string())
            };
            out.subjects.push(SubjectRecord {
                overlord: CountryId(o),
                subject: CountryId(t),
                preset: td.and_then(|t| t.string("agreement_preset")),
                joins_overlord_wars: term("joins_overlord_wars"),
                joins_subject_wars: term("joins_subject_wars"),
            });
        }
    }

    // war.<id> = { name start_date attackers defenders *_war_goal *_war_exhaustion }
    if let Ok(db) = gs.database(&["war"]) {
        for k in db.keys() {
            let (Ok(id), Some(w)) = (k.parse::<u64>(), block_of(db.get(k)?)) else {
                continue;
            };
            let parties = |side: &str| -> Vec<WarParty> {
                w.block(side)
                    .map(|b| {
                        b.item_blocks()
                            .filter_map(|p| {
                                Some(WarParty {
                                    country: CountryId(p.u64("country")?),
                                    call_type: p.string("call_type"),
                                    caller: opt_id(p, "caller").map(CountryId),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            out.wars.push(WarRecord {
                id,
                name: w.get("name").and_then(NameTemplate::from_node),
                start_date: w.string("start_date"),
                attackers: parties("attackers"),
                defenders: parties("defenders"),
                attacker_goal: w
                    .path(&["attacker_war_goal", "type"])
                    .and_then(Node::as_str)
                    .map(String::from),
                defender_goal: w
                    .path(&["defender_war_goal", "type"])
                    .and_then(Node::as_str)
                    .map(String::from),
                attacker_exhaustion: w.f64("attacker_war_exhaustion"),
                defender_exhaustion: w.f64("defender_war_exhaustion"),
            });
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn empire(
    ctx: &Ctx,
    id: CountryId,
    c: &Block,
    country_type: String,
    rels: &[Block],
    player: CountryId,
    player_rel: &HashMap<u64, RelationFacts>,
    intel: &HashMap<u64, i64>,
    truces: &HashMap<u64, (Option<String>, Option<String>)>,
    design_names: &mut HashMap<u64, DesignInfo>,
) -> Result<EmpireRecord> {
    let eco = super::economy::economy(c);
    let mut hulls: BTreeMap<String, usize> = BTreeMap::new();
    let mut designs: BTreeMap<(String, String), DesignTally> = BTreeMap::new();
    let mut station_power = 0.0;
    let (mut special_power, mut arkship_power) = (0.0, 0.0);
    let mut special_hulls: BTreeMap<String, usize> = BTreeMap::new();
    let mut warfleets = 0;
    for fid in super::fleets::owned_fleet_ids(c) {
        let Some(f) = block_of(ctx.fleets.get(fid)?) else {
            continue;
        };
        let station = f
            .path(&["properties", "station"])
            .and_then(Node::as_bool)
            .unwrap_or(false);
        let power = f.f64("military_power").unwrap_or(0.0);
        if station {
            // an arkship is a station that moves
            let moves = f
                .path(&["properties", "mobile"])
                .and_then(Node::as_bool)
                .unwrap_or(false);
            if moves {
                arkship_power += power;
            } else {
                station_power += power;
            }
            continue;
        }
        let class = f.string("ship_class").unwrap_or_default();
        if class != "shipclass_military" && class != "shipclass_military_special" {
            continue;
        }
        if class == "shipclass_military_special" {
            special_power += power;
        }
        warfleets += 1;
        for sid in f.block("ships").map(|b| b.items_u64()).unwrap_or_default() {
            let Some(s) = block_of(ctx.ships.get(ShipId(sid))?) else {
                continue;
            };
            let imp = s.block("ship_design_implementation");
            let Some(d) = imp.and_then(|i| i.u64("design")) else {
                continue;
            };
            let stage = imp.and_then(|i| i.u64("growth_stage")).unwrap_or(0) as usize;
            if let std::collections::hash_map::Entry::Vacant(slot) = design_names.entry(d) {
                slot.insert(DesignInfo::read(ctx, ShipDesignId(d))?);
            }
            let info = &design_names[&d];
            let name = &info.name;
            let DesignStage {
                size,
                components: fitted,
                sections,
            } = info.stage(stage);
            *hulls.entry(size.clone()).or_insert(0) += 1;
            if class == "shipclass_military_special" {
                *special_hulls.entry(size.clone()).or_insert(0) += 1;
            }
            let label = name.as_ref().map(|n| format!("{n:?}")).unwrap_or_default();
            let tally = designs
                .entry((label, size))
                .or_insert_with(|| (name.clone(), 0, fitted.clone(), BTreeMap::new()));
            tally.1 += 1;
            tally
                .3
                .entry((d, stage))
                .or_insert_with(|| DesignBuild {
                    sections,
                    components: fitted,
                    ..Default::default()
                })
                .count += 1;
        }
    }
    let mut designs: Vec<DesignCount> = designs
        .into_iter()
        .map(
            |((_, size), (name, count, components, builds))| DesignCount {
                name,
                size,
                count,
                components,
                builds: builds.into_values().collect(),
            },
        )
        .collect();
    designs.sort_by(|a, b| b.count.cmp(&a.count));

    let mut colonies = Vec::new();
    let mut species_pops: BTreeMap<u64, f64> = BTreeMap::new();
    for cid in c
        .block("owned_planets")
        .map(|b| b.items_u64())
        .unwrap_or_default()
    {
        let Some(col) = block_of(ctx.colonies.get(ColonyId(cid))?) else {
            continue;
        };
        if let Some(info) = col.block("species_information") {
            for f in &info.fields {
                if let (Ok(r), Some(b)) = (f.key.parse::<u64>(), f.value.as_block()) {
                    *species_pops.entry(r).or_default() += b.f64("num_pops").unwrap_or(0.0);
                }
            }
        }
        let carrier = (
            col.path(&["carrier", "type"]).and_then(Node::as_str),
            col.path(&["carrier", "reference"]).and_then(Node::as_u64),
        );
        let pid = match carrier {
            (Some("planet"), Some(r)) => Some(PlanetId(r)),
            _ => None,
        };
        // a landless empire's colony lives on a ship (an arkship), which has its
        // own name, planet_class and planet_size
        let pl = match carrier {
            (Some("planet"), Some(r)) => block_of(ctx.planets.get(PlanetId(r))?),
            (Some("ship"), Some(r)) => block_of(ctx.ships.get(ShipId(r))?),
            _ => None,
        };
        colonies.push(ColonyBrief {
            planet: pid,
            name: pl
                .as_ref()
                .and_then(|p| p.get("name").and_then(NameTemplate::from_node)),
            class: pl.as_ref().and_then(|p| p.string("planet_class")),
            size: pl.as_ref().and_then(|p| p.i64("planet_size")),
            pops: crate::extract::planets::colony_pops(ctx, &col),
        });
    }

    let their_view = rels
        .iter()
        .find(|r| r.u64("country") == Some(player.0))
        .map(|r| relation_facts(r, truces));
    let is_player = id == player;
    Ok(EmpireRecord {
        research: crate::extract::economy::research(c).researched,
        traditions: crate::extract::economy::traditions(c),
        header: empire_header(id, c),
        country_type,
        military_power: c.f64("military_power"),
        special_power,
        special_hulls,
        arkship_power,
        declared_crisis: c.block("flags").is_some_and(|f| f.has("declared_crisis")),
        economy_power: c.f64("economy_power"),
        tech_power: c.f64("tech_power"),
        victory_rank: c.i64("victory_rank"),
        empire_size: eco.empire_size,
        // before 4.6 a country has no num_pops: the sum over its colonies equals it
        num_pops: c.f64("num_pops").or_else(|| {
            if !ctx.before_4_6() || colonies.is_empty() {
                None
            } else {
                colonies.iter().map(|b| b.pops).sum()
            }
        }),
        naval_used: c.f64("used_naval_capacity"),
        station_power,
        warfleets,
        hulls,
        designs,
        colonies,
        controlled_colonies: c
            .block("controlled_colonies")
            .map(|b| b.items_u64().len())
            .unwrap_or(0),
        stockpile: eco.stockpile,
        net: eco.net,
        budget_found: eco.budget_found,
        station_income: ["orbital_mining_deposits", "orbital_research_deposits"].map(|k| {
            (eco.income_by_category.iter())
                .find(|(c, _)| c == k)
                .map(|(_, m)| m.clone())
                .unwrap_or_default()
        }),
        wayline_partners: c
            .path_block(&["waystation_networks_manager", "connected_countries"])
            .map(|b| b.items_u64())
            .unwrap_or_default(),
        federation: opt_id(c, "federation"),
        associated_federation: opt_id(c, "associated_federation"),
        overlord: opt_id(c, "overlord").map(CountryId),
        subjects: country_ids(c.block("subjects")),
        species_pops: {
            let mut v: Vec<(u64, f64)> =
                species_pops.into_iter().filter(|(_, p)| *p > 0.0).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            v
        },
        secret_fealty: c
            .path_block(&["modules", "standard_diplomacy_module"])
            .and_then(|m| opt_id(m, "secret_fealty"))
            .map(CountryId),
        player_view: if is_player {
            None
        } else {
            player_rel.get(&id.0).cloned()
        },
        their_view: if is_player { None } else { their_view },
        intel: intel.get(&id.0).copied(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::GameVersion;

    /// Country 0 has a Behemoth beside its warships, and was declared the Crisis; country 3 is
    /// a nomad with an arkship. The game's own total leaves the Behemoth out and has the arkship.
    const SAVE: &str = r#"
        colony={ } planets={ planet={ } } pop_groups={ } pop_jobs={ } districts={ } zone_slots={ }
        zones={ } buildings={ } construction={ queue_mgr={ queues={ } } item_mgr={ items={ } } }
        galactic_object={ } ships={ 1={ ship_design_implementation={ design=9 } }
            2={ ship_design_implementation={ design=8 } } 3={ } 4={ } }
        ship_design={ 9={ growth_stages={ { ship_size="cruiser" } } }
            8={ growth_stages={ { ship_size="behemoth_03" } } } }
        starbase_mgr={ starbases={ } } species_db={ } leaders={ }
        fleet={
            1={ ships={ 1 } ship_class="shipclass_military" military_power=300 }
            2={ ships={ 2 } ship_class="shipclass_military_special" military_power=16000 }
            3={ ships={ 3 } ship_class="shipclass_starbase" military_power=50 properties={ station=yes } }
            4={ ships={ 4 } ship_class="shipclass_starbase" military_power=70 properties={ station=yes mobile=yes } }
        }
        country={
            0={ type="default" military_power=300 flags={ declared_crisis=63000000 }
                fleets_manager={ owned_fleets={ { fleet=1 } { fleet=2 } { fleet=3 } } } }
            3={ type="default" is_nomadic=yes military_power=70
                fleets_manager={ owned_fleets={ { fleet=4 } } } }
        }"#;

    #[test]
    fn special_ships_and_arkships_are_told_apart() {
        let gs = Gamestate::new(SAVE.as_bytes().to_vec()).unwrap();
        let ctx = Ctx::new(&gs, GameVersion::parse("Corona Borealis v4.6.2")).unwrap();
        let d = diplomacy(&gs, &ctx, CountryId(3)).unwrap();
        let of = |id| d.empires.iter().find(|e| e.header.country.0 == id).unwrap();
        let crisis = of(0);
        assert_eq!(crisis.military_power, Some(300.0));
        assert_eq!(
            (crisis.special_power, crisis.station_power),
            (16000.0, 50.0)
        );
        assert_eq!(crisis.special_hulls.get("behemoth_03"), Some(&1));
        assert_eq!(crisis.hulls.len(), 2);
        assert!(crisis.declared_crisis);
        let nomad = of(3);
        assert_eq!((nomad.arkship_power, nomad.station_power), (70.0, 0.0));
        assert!(!nomad.declared_crisis && nomad.special_power == 0.0);
    }
}
