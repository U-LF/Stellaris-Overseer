//! Typed extractors. Every field read here is documented in docs/save-format.md.

pub mod economy;
pub mod fleets;
pub mod header;
pub mod megastructures;
pub mod planets;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use stellaris_core::clausewitz::Node;
use stellaris_core::ids::{LeaderId, SpeciesRef};
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

pub use header::{country_block, detect_player, empire_header, EmpireHeader, PlayerInfo};

use crate::gamestate::{Database, Gamestate};
use crate::loader::LoadedSave;
use crate::model::{Leader, SaveSummary, Snapshot, Species};
use planets::block_of;

/// Indexed database blocks shared by the extractors.
pub struct Ctx<'a> {
    pub colonies: Database<'a>,
    pub planets: Database<'a>,
    pub pop_groups: Database<'a>,
    pub pop_jobs: Database<'a>,
    pub districts: Database<'a>,
    pub zone_slots: Database<'a>,
    pub zones: Database<'a>,
    pub buildings: Database<'a>,
    pub queues: Database<'a>,
    pub items: Database<'a>,
    pub systems: Database<'a>,
    pub fleets: Database<'a>,
    pub ships: Database<'a>,
    pub designs: Database<'a>,
    pub starbases: Database<'a>,
    pub species: Database<'a>,
    pub leaders: Database<'a>,
    notes: RefCell<Vec<String>>,
}

impl<'a> Ctx<'a> {
    pub fn new(gs: &'a Gamestate) -> Result<Self> {
        Ok(Self {
            colonies: gs.database(&["colony"])?,
            planets: gs.database(&["planets", "planet"])?,
            pop_groups: gs.database(&["pop_groups"])?,
            pop_jobs: gs.database(&["pop_jobs"])?,
            districts: gs.database(&["districts"])?,
            zone_slots: gs.database(&["zone_slots"])?,
            zones: gs.database(&["zones"])?,
            buildings: gs.database(&["buildings"])?,
            queues: gs.database(&["construction", "queue_mgr", "queues"])?,
            items: gs.database(&["construction", "item_mgr", "items"])?,
            systems: gs.database(&["galactic_object"])?,
            fleets: gs.database(&["fleet"])?,
            ships: gs.database(&["ships"])?,
            designs: gs.database(&["ship_design"])?,
            starbases: gs.database(&["starbase_mgr", "starbases"])?,
            species: gs.database(&["species_db"])?,
            leaders: gs.database(&["leaders"])?,
            notes: RefCell::new(Vec::new()),
        })
    }

    pub fn note(&self, msg: impl Into<String>) {
        self.notes.borrow_mut().push(msg.into());
    }
}

/// Extracts everything the export needs for the player's country.
pub fn snapshot(save: &LoadedSave, player_override: Option<u64>) -> Result<Snapshot> {
    let gs = &save.gamestate;
    let player = detect_player(gs, player_override)?;
    let country = country_block(gs, player.country)?;
    let empire = empire_header(player.country, &country);
    let ctx = Ctx::new(gs)?;

    let economy = economy::economy(&country);
    let research = economy::research(&country);
    let traditions = economy::traditions(&country);
    let planets = planets::planets(&ctx, &country)?;
    let fr = fleets::fleets_and_starbases(&ctx, &country)?;
    let megastructures = megastructures::owned(gs, &ctx, player.country.0)?;
    let megastructures_building = megastructures::being_built(&ctx, &country)?;
    let policies = economy::policies(&country);
    let edicts = economy::edicts(&country);
    let keys_of = |b: Option<&stellaris_core::clausewitz::Block>| -> Vec<String> {
        b.map(|b| b.fields.iter().map(|f| f.key.clone()).collect())
            .unwrap_or_default()
    };
    let global_flags = match gs.parse_top("flags")? {
        Some(Node::Block(b)) => keys_of(Some(&b)),
        _ => Vec::new(),
    };
    let gating = crate::model::GatingFacts {
        country_flags: keys_of(country.block("flags")),
        global_flags,
        policy_flags: country
            .block("policy_flags")
            .map(|b| b.items_str().into_iter().map(String::from).collect())
            .unwrap_or_default(),
        country_type: country.string("type"),
        required_dlcs: save.meta.required_dlcs.clone(),
    };

    if !economy.budget_found {
        ctx.note("budget.current_month not found in save: income/expenses unavailable");
    }
    if economy.stockpile.is_none() {
        ctx.note(
            "modules.standard_economy_module.resources not found in save: stockpiles unavailable",
        );
    }
    if !research.tech_status_found {
        ctx.note("tech_status not found in save: research unavailable");
    }

    // Species and leaders referenced anywhere in the snapshot.
    let mut species_ids: BTreeSet<SpeciesRef> = BTreeSet::new();
    if let Some(s) = empire.founder_species {
        species_ids.insert(s);
    }
    for p in &planets {
        species_ids.extend(p.species.iter().map(|s| s.species));
        species_ids.extend(p.pop_groups.iter().filter_map(|g| g.species));
    }
    let mut leader_ids: BTreeSet<LeaderId> = BTreeSet::new();
    leader_ids.extend(planets.iter().filter_map(|p| p.governor));
    leader_ids.extend(fr.fleets.iter().filter_map(|f| f.admiral));

    let mut species = BTreeMap::new();
    for id in species_ids {
        if let Some(b) = block_of(ctx.species.get(id)?) {
            species.insert(
                id,
                Species {
                    name: b.get("name").and_then(NameTemplate::from_node),
                    plural: b.get("plural").and_then(NameTemplate::from_node),
                    class: b.string("class"),
                    traits: b
                        .block("traits")
                        .map(|t| {
                            t.get_all("trait")
                                .filter_map(|n| n.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                },
            );
        } else {
            ctx.note(format!("species {id} not found in species_db"));
        }
    }
    let mut leaders = BTreeMap::new();
    for id in leader_ids {
        if let Some(b) = block_of(ctx.leaders.get(id)?) {
            leaders.insert(
                id,
                Leader {
                    name: b.get("name").and_then(NameTemplate::from_node),
                    class: b.string("class"),
                    level: b.i64("level"),
                    traits: b
                        .get_all("traits")
                        .filter_map(Node::as_str)
                        .map(String::from)
                        .collect(),
                },
            );
        }
    }

    let notes = ctx.notes.borrow().clone();
    Ok(Snapshot {
        save: SaveSummary {
            file: save.info.display_name(),
            save_name: save.meta.name.clone(),
            game_version: save.meta.version.clone(),
            date: save.meta.date.clone(),
            required_dlcs: save.meta.required_dlcs.clone(),
        },
        player,
        empire,
        economy,
        research,
        traditions,
        planets,
        fleets: fr.fleets,
        stations: fr.stations,
        starbases: fr.starbases,
        megastructures,
        megastructures_building,
        policies,
        edicts,
        gating,
        species,
        leaders,
        notes,
    })
}
