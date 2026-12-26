//! Typed extractors. Every field read here is documented in docs/save-format.md.

pub mod economy;
pub mod empires;
pub mod fleets;
pub mod galaxy;
pub mod header;
pub mod megastructures;
pub mod people;
pub mod planets;
pub mod science;
pub mod territory;
pub mod timeline;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::ids::{LeaderId, SpeciesRef};
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

pub use header::{
    country_block, detect_player, empire_header, list_players, EmpireFlag, EmpireHeader, FlagLayer,
    PlayerEntry, PlayerInfo,
};

use crate::gamestate::{Database, Gamestate};
use crate::loader::LoadedSave;
use crate::model::{CouncilSeat, Leader, SaveSummary, Snapshot, Species};
use crate::version::{GameVersion, Layout};
use planets::block_of;

/// Indexed database blocks shared by the extractors.
pub struct Ctx<'a> {
    pub colonies: Database<'a>,
    pub planets: Database<'a>,
    pub pop_groups: Database<'a>,
    pub pop_jobs: Database<'a>,
    pub districts: Database<'a>,
    /// `zone_slots`: there exactly when the layout is [`Layout::Current`].
    /// Before 4.6 a district lists its zones itself.
    pub zone_slots: Option<Database<'a>>,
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
    /// How this save is laid out, from the game version that wrote it.
    pub layout: Layout,
    notes: RefCell<Vec<String>>,
}

impl<'a> Ctx<'a> {
    /// The save is from before 4.6. Fallbacks for what those saves lack apply
    /// only here, so 4.6 saves are read exactly as recorded.
    pub fn before_4_6(&self) -> bool {
        self.layout == Layout::Before4_6
    }

    /// `version` is the game version that wrote the save. The layout follows
    /// from it; without a readable version, from whether the save has
    /// `zone_slots`.
    pub fn new(gs: &'a Gamestate, version: Option<GameVersion>) -> Result<Self> {
        let layout = match version {
            Some(v) => Layout::for_version(v),
            None if gs.optional_database(&["zone_slots"])?.is_some() => Layout::Current,
            None => Layout::Before4_6,
        };
        Ok(Self {
            colonies: gs.database(&["colony"])?,
            planets: gs.database(&["planets", "planet"])?,
            pop_groups: gs.database(&["pop_groups"])?,
            pop_jobs: gs.database(&["pop_jobs"])?,
            districts: gs.database(&["districts"])?,
            zone_slots: match layout {
                Layout::Current => Some(gs.database(&["zone_slots"])?),
                Layout::Before4_6 => None,
            },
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
            layout,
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
    let ctx = Ctx::new(gs, save.meta.game_version())?;

    let economy = economy::economy(&country);
    let research = economy::research(&country);
    let traditions = economy::traditions(&country);
    let planets = planets::planets(&ctx, &country)?;
    let fr = fleets::fleets_and_starbases(&ctx, &country)?;
    let megastructures = megastructures::owned(gs, &ctx, player.country.0)?;
    let megastructures_building = megastructures::being_built(&ctx, &country)?;
    let (territory, galaxy_bodies) = territory::bodies(gs, &ctx, player.country.0, &fr.starbases)?;
    let mega_ids: Vec<u64> = megastructures.iter().map(|m| m.id.0).collect();
    let megastructure_state = territory::megastructure_state(gs, &mega_ids)?;
    // `country.<id>.variables`: script counters such as dyson_swarm_counter
    let country_variables = country
        .block("variables")
        .map(|b| {
            b.fields
                .iter()
                .filter_map(|f| {
                    f.value
                        .as_str()
                        .and_then(|v| v.parse::<f64>().ok())
                        .map(|v| (f.key.clone(), v))
                })
                .collect()
        })
        .unwrap_or_default();
    // `country.<id>.timed_modifier.items`: modifiers on the empire itself (static_modifiers).
    let country_modifiers: Vec<String> = country
        .path_block(&["timed_modifier", "items"])
        .map(|items| {
            items
                .items
                .iter()
                .filter_map(|n| n.as_block())
                .chain(items.fields.iter().filter_map(|f| f.value.as_block()))
                .filter_map(|b| b.string("modifier"))
                .collect()
        })
        .unwrap_or_default();
    let market = market_prices(gs, player.country.0);
    // `council_positions.council_positions`: the player's council seats and who holds them.
    let mut council = Vec::new();
    match gs.database(&["council_positions", "council_positions"]) {
        Ok(db) => {
            for k in db.keys() {
                let Ok(Some(n)) = db.get(k) else { continue };
                let Some(b) = n.as_block() else { continue };
                if b.u64("country") != Some(player.country.0) {
                    continue;
                }
                if let Some(position) = b.string("type") {
                    council.push(CouncilSeat {
                        position,
                        leader: b.u64("leader").map(LeaderId),
                    });
                }
            }
        }
        Err(e) => ctx.note(format!("council positions could not be read: {e}")),
    }
    let diplomacy = match empires::diplomacy(gs, &ctx, player.country) {
        Ok(d) => d,
        Err(e) => {
            ctx.note(format!("empires and diplomacy could not be read: {e}"));
            empires::Diplomacy::default()
        }
    };
    let policies = economy::policies(&country);
    let people = match people::people(gs, &country) {
        Ok(p) => p,
        Err(e) => {
            ctx.note(format!(
                "species rights and factions could not be read: {e}"
            ));
            crate::model::People::default()
        }
    };
    let edicts = economy::edicts(&country);
    let keys_of = |b: Option<&stellaris_core::clausewitz::Block>| -> Vec<String> {
        b.map(|b| b.fields.iter().map(|f| f.key.clone()).collect())
            .unwrap_or_default()
    };
    let global_flags = match gs.parse_top("flags")? {
        Some(Node::Block(b)) => keys_of(Some(&b)),
        _ => Vec::new(),
    };
    // galaxy = { template="huge" difficulty=captain crises=0.75 ... }
    let galaxy: Vec<(String, String)> = match gs.parse_top("galaxy")? {
        Some(Node::Block(b)) => b
            .fields
            .iter()
            .filter_map(|f| f.value.as_str().map(|v| (f.key.clone(), v.to_string())))
            .collect(),
        _ => {
            ctx.note("galaxy settings not found in save");
            Vec::new()
        }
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
    leader_ids.extend(council.iter().filter_map(|c| c.leader));
    let ruler = country.u64("ruler").map(LeaderId);
    leader_ids.extend(ruler);
    // the empire's own leaders, and the recruitment pool: leaders whose `country`
    // is the empire but who are not among its `owned_leaders`
    let owned: BTreeSet<LeaderId> = country
        .block("owned_leaders")
        .map(|b| b.items_u64().into_iter().map(LeaderId).collect())
        .unwrap_or_default();
    leader_ids.extend(owned.iter().copied());
    for k in ctx.leaders.keys() {
        let Ok(id) = k.parse::<u64>() else { continue };
        if leader_ids.contains(&LeaderId(id)) {
            continue;
        }
        // cheap check on the raw text first: most leaders belong to other empires
        let needle = format!("country={}", player.country.0);
        let hit = ctx.leaders.raw(k).is_some_and(|raw| {
            raw.windows(needle.len()).enumerate().any(|(i, w)| {
                w == needle.as_bytes() && !raw.get(i + needle.len()).is_some_and(u8::is_ascii_digit)
            })
        });
        if !hit {
            continue;
        }
        if let Ok(Some(n)) = ctx.leaders.get(id) {
            if n.as_block().and_then(|b| b.u64("country")) == Some(player.country.0) {
                leader_ids.insert(LeaderId(id));
            }
        }
    }
    let government = country.block("government");

    let mut species = BTreeMap::new();
    for id in species_ids {
        if let Some(b) = block_of(ctx.species.get(id)?) {
            species.insert(id, species_record(&b));
        } else {
            ctx.note(format!("species {id} not found in species_db"));
        }
    }
    // the species each subspecies comes from, to tell same-named ones apart
    let bases: Vec<SpeciesRef> = species
        .values()
        .filter_map(|s: &Species| s.base)
        .filter(|b| !species.contains_key(b))
        .collect();
    for id in bases {
        if let Some(b) = block_of(ctx.species.get(id)?) {
            species.insert(id, species_record(&b));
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
                    bonus_skill: b.i64("bonus_skill_level"),
                    traits: b
                        .get_all("traits")
                        .filter_map(Node::as_str)
                        .map(String::from)
                        .collect(),
                    ethic: b.string("ethic"),
                    species: b.u64("species").map(SpeciesRef),
                    owned: owned.contains(&id),
                    location: b.path_block(&["location"]).and_then(|l| l.string("type")),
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
        territory,
        galaxy_bodies,
        galaxy,
        megastructure_state,
        country_variables,
        country_modifiers,
        market,
        council,
        ruler,
        council_agenda: government.and_then(|g| g.string("council_agenda")),
        council_agenda_progress: government.and_then(|g| g.f64("council_agenda_progress")),
        agenda_cooldowns: government
            .map(|g| {
                g.get_all("council_agenda_cooldowns")
                    .filter_map(Node::as_block)
                    .filter_map(|c| {
                        c.string("council_agenda")
                            .map(|a| (a, c.string("start_date")))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        surveyed_systems: {
            let sight = galaxy::sight(&country);
            sight.read.then(|| {
                (0u64..)
                    .zip(&sight.best)
                    .filter(|(_, &lvl)| lvl >= 2)
                    .map(|(sys, _)| sys)
                    .collect()
            })
        },
        human_countries: list_players(gs)
            .map(|v| v.into_iter().map(|p| p.country.0).collect())
            .unwrap_or_default(),
        ideologies: gs
            .database(&["ideologies", "ideologies"])
            .map(|db| db.keys().len())
            .unwrap_or(0),
        diplomacy,
        megastructures,
        megastructures_building,
        policies,
        edicts,
        people,
        gating,
        species,
        leaders,
        notes,
    })
}

/// One `species_db` entry: names, class and traits.
pub(crate) fn species_record(b: &Block) -> Species {
    Species {
        name: b.get("name").and_then(NameTemplate::from_node),
        plural: b.get("plural").and_then(NameTemplate::from_node),
        class: b.string("class"),
        base: b.u64("base_ref").map(SpeciesRef),
        sapient: b
            .get("sapient")
            .and_then(|n| n.as_str().map(String::from))
            .as_deref()
            != Some("no"),
        traits: b
            .block("traits")
            .map(|t| {
                t.get_all("trait")
                    .filter_map(|n| n.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// `market`: the galactic market's price changes (one per resource, in
/// `common/strategic_resources` order), whether the player can trade there, and
/// the player's own internal market price changes (`resource = change`).
fn market_prices(gs: &crate::Gamestate, player: u64) -> Option<crate::model::MarketPrices> {
    let m = gs.parse_path(&["market"]).ok()??;
    let m = m.as_block()?;
    let nums = |k: &str| m.block(k).map(|b| b.items_f64()).unwrap_or_default();
    let ids = nums("id");
    let access = nums("galactic_market_access");
    let galactic_access = ids
        .iter()
        .position(|i| *i as u64 == player)
        .and_then(|i| access.get(i))
        .is_some_and(|a| *a > 0.0);
    let mut internal = std::collections::BTreeMap::new();
    if let Some(b) = m.block("internal_market_fluctuations") {
        let mut cur: Option<u64> = None;
        for f in &b.fields {
            match f.key.as_str() {
                "country" => cur = f.value.as_f64().map(|v| v as u64),
                "resources" if cur == Some(player) => {
                    if let Some(r) = f.value.as_block() {
                        for x in &r.fields {
                            if let Some(v) = x.value.as_f64() {
                                internal.insert(x.key.clone(), v);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Some(crate::model::MarketPrices {
        galactic_enabled: m.str("enabled") == Some("yes"),
        galactic_access,
        galactic: nums("fluctuations"),
        galactic_traded: nums("galactic_market_resources")
            .iter()
            .map(|v| *v > 0.0)
            .collect(),
        internal,
    })
}
