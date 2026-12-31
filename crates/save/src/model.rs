//! The extracted state of the player's empire.
//!
//! Plain data with internal keys and raw numbers exactly as recorded in the
//! save. `Option::None` means the field was not found in the save. Display
//! names are resolved later by the export crate.

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_core::ids::*;
use stellaris_core::name::NameTemplate;

pub use crate::extract::header::{EmpireHeader, PlayerInfo};

pub type ResourceMap = BTreeMap<String, f64>;

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub save: SaveSummary,
    pub player: PlayerInfo,
    pub empire: EmpireHeader,
    pub economy: Economy,
    pub research: Research,
    pub traditions: Traditions,
    pub planets: Vec<Planet>,
    pub fleets: Vec<Fleet>,
    /// Count of station "fleets" (mining/research stations, observation posts,
    /// starbases, defense platforms) by `ship_class`.
    pub stations: BTreeMap<String, usize>,
    pub starbases: Vec<Starbase>,
    /// Megastructures owned by the player (`megastructures`, owner = player).
    pub megastructures: Vec<Megastructure>,
    /// Megastructures being built by construction ships (fleet orders).
    pub megastructures_building: Vec<MegastructureBuild>,
    /// `country.active_policies`
    pub policies: Vec<Policy>,
    /// `country.edicts`
    pub edicts: Vec<Edict>,
    /// Species rights and factions.
    #[serde(default)]
    pub people: People,
    /// Flags and DLCs used to check which techs the empire can get.
    pub gating: GatingFacts,
    pub species: BTreeMap<SpeciesRef, Species>,
    pub leaders: BTreeMap<LeaderId, Leader>,
    /// Every planet and star in the systems the player holds.
    pub territory: Vec<Body>,
    /// The bodies of every other system in the galaxy, with their system's owner.
    #[serde(default, skip_serializing)]
    pub galaxy_bodies: Vec<Body>,
    /// Every nomad's waystations. In the space of an empire without a Wayline Pact, some of
    /// their modules take a share of what its stations make.
    #[serde(default, skip_serializing)]
    pub waystation_sites: Vec<WaystationSite>,
    /// Galaxy settings chosen at game setup (`galaxy` block): key → value as written.
    pub galaxy: Vec<(String, String)>,
    /// Upgrade and smelting-mode state of the player's megastructures, by id.
    pub megastructure_state: BTreeMap<u64, MegastructureState>,
    /// `country.<player>.variables`: the game's script counters (dyson_swarm_counter...).
    #[serde(default)]
    pub country_variables: BTreeMap<String, f64>,
    /// `country.<player>.timed_modifier`: modifiers on the empire itself, by static modifier key.
    #[serde(default)]
    pub country_modifiers: Vec<String>,
    /// Those of `country_modifiers` that don't count in full (`items[].multiplier`), and how
    /// much of each does.
    #[serde(default)]
    pub country_modifier_mults: BTreeMap<String, f64>,
    /// `situations.situations` with the player as `country`.
    #[serde(default)]
    pub situations: Vec<Situation>,
    /// The ideology the player's empire has adopted (Willpower DLC).
    #[serde(default)]
    pub ideology: Option<Ideology>,
    /// `country.<player>.waystation_networks_manager.connected_countries`: the empires a nomad's
    /// waylines count for (itself, and those it has a Wayline Pact with).
    #[serde(default)]
    pub wayline_partners: Vec<u64>,
    /// `country.<player>.crisis_progression.level`: every level reached on a crisis path.
    #[serde(default)]
    pub crisis_levels: Vec<String>,
    /// `market`: today's price changes on the market the player trades on.
    #[serde(default)]
    pub market: Option<MarketPrices>,
    /// `council_positions`: the player's council seats.
    #[serde(default)]
    pub council: Vec<CouncilSeat>,
    /// `country.<player>.ruler`: the ruler, who also sits on the council.
    #[serde(default)]
    pub ruler: Option<LeaderId>,
    /// `government.council_agenda`: the agenda the council works on now.
    #[serde(default)]
    pub council_agenda: Option<String>,
    /// `government.council_agenda_progress`.
    #[serde(default)]
    pub council_agenda_progress: Option<f64>,
    /// `government.council_agenda_cooldowns`: agendas that can't be picked
    /// again yet, with the `start_date` written for each (a date ahead of
    /// the save's: when the agenda can be picked again).
    #[serde(default)]
    pub agenda_cooldowns: Vec<(String, Option<String>)>,
    /// Countries a human plays (the save's `player` block); every other empire is the AI.
    #[serde(default)]
    pub human_countries: Vec<u64>,
    /// The systems whose planets and deposits the player knows: medium intel or better, now or
    /// before (`highest_intel_level` of 2 or more). None when the save has no such list.
    #[serde(skip)]
    pub surveyed_systems: Option<std::collections::BTreeSet<u64>>,
    /// Every empire, federations, subject terms, pacts and wars.
    pub diplomacy: crate::extract::empires::Diplomacy,
    /// Things that could not be read, for the user to know.
    pub notes: Vec<String>,
}

/// A situation of the player's empire (`situations.situations.<id>`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Situation {
    /// `type`, a key of common/situations.
    pub kind: String,
    /// `stage`: which of its stages it is in, counted from 0. A missing one is 0.
    pub stage: usize,
    pub approach: Option<String>,
    /// `progress`, and the `end` of its last stage (`stage_durations`). For a nomad's Operational
    /// Reserves these are what is stored and what fits.
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub size: Option<f64>,
}

/// The ideology an empire has adopted (`ideologies.ideologies.<id>` with the empire in
/// `adopting_countries`), with its tenets (`tenets.<id>`, named by `tenet_info[].tenet`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Ideology {
    /// `type`: `materialist`, `xenophobe_militarist`, ...
    pub kind: String,
    /// (tenet key, tier from 1)
    pub tenets: Vec<(String, i64)>,
}

/// A planet, moon, asteroid or star in one of the player's systems.
#[derive(Debug, Clone, Serialize)]
pub struct Body {
    pub id: PlanetId,
    pub name: Option<NameTemplate>,
    pub class: Option<String>,
    pub size: Option<i64>,
    pub system: Option<SystemRef>,
    /// `owner`: only colonies (and pre-FTL worlds) have one.
    pub owner: Option<u64>,
    pub owned_by_player: bool,
    /// Deposit types (`deposit.<id>.type` for each id in `deposits`).
    pub deposits: Vec<String>,
    /// `planet_modifier` keys and `timed_modifier.items[].modifier`.
    pub modifiers: Vec<String>,
    /// Keys of `flags`.
    pub flags: Vec<String>,
    /// `shipclass_orbital_station` is set: a mining or research station orbits it.
    /// `planets.planet.<id>.controller`: who works its station (and gets its output).
    #[serde(default)]
    pub controller: Option<u64>,
    pub has_station: bool,
    /// A megastructure is built at it (`megastructures` is not empty).
    pub megastructure: bool,
    /// Types of the megastructures on it (`megastructures.<id>.type`).
    #[serde(default)]
    pub mega_kinds: Vec<String>,
    /// The process an Arc Furnace on it runs (`megastructures.<id>.overclock_type`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overclock: Option<String>,
    /// Owner of its system (`sectors.<id>.owner`); None when unclaimed.
    #[serde(default)]
    pub system_owner: Option<u64>,
    /// `terraformed_by`: the country that terraformed it.
    pub terraformed_by: Option<u64>,
    pub moon_of: Option<PlanetId>,
}

/// A nomad's waystation: where it stands, whose it is and its modules.
#[derive(Debug, Clone, Serialize)]
pub struct WaystationSite {
    pub system: u64,
    pub owner: u64,
    pub modules: Vec<String>,
}

/// `megastructures.<id>.upgrade` and `.overclock_type`.
#[derive(Debug, Clone, Serialize, Default)]
pub struct MegastructureState {
    pub upgrade_to: Option<String>,
    /// Days of work done on the upgrade.
    pub upgrade_progress: Option<f64>,
    pub upgrade_halted: Option<bool>,
    /// Smelting mode of an Arc Furnace (`overclock_arc_furnace_3_balanced`).
    pub overclock: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveSummary {
    pub file: String,
    pub save_name: String,
    pub game_version: String,
    pub date: String,
    pub required_dlcs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Economy {
    /// `modules.standard_economy_module.resources`
    pub stockpile: Option<ResourceMap>,
    /// Σ budget.current_month.income.*.<resource>
    pub income: ResourceMap,
    /// Σ budget.current_month.expenses.*.<resource>
    pub expenses: ResourceMap,
    /// Σ budget.current_month.balance.*.<resource>
    pub net: ResourceMap,
    pub budget_found: bool,
    pub last_month_net: ResourceMap,
    /// `budget.last_month.balance` exists.
    pub last_month_found: bool,
    /// Budget lines in the order the save lists them (category key, amounts).
    pub income_by_category: Vec<(String, ResourceMap)>,
    pub expenses_by_category: Vec<(String, ResourceMap)>,
    pub empire_size: Option<f64>,
    pub colonies: usize,
    pub naval_capacity_used: Option<f64>,
    /// Not stored in saves (always None here); the report works it out with
    /// `stellaris_techtree::naval`.
    pub naval_capacity_max: Option<f64>,

    pub starbase_capacity_used: Option<f64>,
    pub starbase_capacity_max: Option<f64>,
    pub num_pops: Option<f64>,
    pub military_power: Option<f64>,
    pub economy_power: Option<f64>,
    pub tech_power: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Research {
    pub tech_status_found: bool,
    pub areas: Vec<ResearchArea>,
    pub researched: Vec<ResearchedTech>,
    pub stored_points_for_tech: BTreeMap<String, f64>,
    pub always_available: Vec<String>,
    /// Raw `tech_status.potential` entries (tech key, recorded value).
    pub potential: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResearchArea {
    /// "physics" | "society" | "engineering"
    pub area: String,
    /// False when `<area>_queue` is absent (nothing queued).
    pub queue_found: bool,
    pub queue: Vec<QueueEntry>,
    /// `alternatives.<area>`: the current research options.
    pub options: Vec<String>,
    pub auto_research: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueEntry {
    pub tech: String,
    pub progress: Option<f64>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResearchedTech {
    pub tech: String,
    pub level: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Traditions {
    pub categories: Vec<String>,
    pub picks: Vec<String>,
    pub ascension_perks: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemRef {
    pub id: SystemId,
    pub name: Option<NameTemplate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Planet {
    pub colony_id: ColonyId,
    pub planet_id: Option<PlanetId>,
    /// The arkship it lives on, for a nomad's colony.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ship: Option<ShipId>,
    pub name: Option<NameTemplate>,
    pub class: Option<String>,
    pub size: Option<i64>,
    pub designation: Option<String>,
    pub system: Option<SystemRef>,
    pub stability: Option<f64>,
    pub crime: Option<f64>,
    pub amenities: Option<f64>,
    pub amenities_usage: Option<f64>,
    pub free_amenities: Option<f64>,
    pub total_housing: Option<f64>,
    pub housing_usage: Option<f64>,
    pub free_housing: Option<f64>,
    pub num_pops: Option<f64>,
    /// `last_month_growth_data.growth_and_size`: pops at the start of last
    /// month and how many it gained or lost (start + growth = `num_pops`).
    #[serde(default)]
    pub month_start_pops: Option<f64>,
    #[serde(default)]
    pub growth_last_month: Option<f64>,
    pub species: Vec<SpeciesOnPlanet>,
    pub pop_groups: Vec<PopGroup>,
    pub jobs: Vec<Job>,
    /// Σ amount assigned to unlimited working jobs (civilian, servant, ...):
    /// not the purge job and not the `*_unemployment` jobs.
    pub civilians: f64,
    /// Σ amount in the `*_unemployment` jobs (unemployed slaves, bio-trophies,
    /// cruise passengers) plus pop group size never assigned to any job.
    pub unemployed: f64,
    /// Σ amount in the `purge` job: pops being purged.
    #[serde(default)]
    pub purging: f64,
    pub districts: Vec<District>,
    pub buildings: Vec<String>,
    pub construction: Vec<ConstructionItem>,
    pub construction_simultaneous: Option<i64>,
    pub produces: Option<ResourceMap>,
    pub upkeep: Option<ResourceMap>,
    pub profits: Option<ResourceMap>,
    pub governor: Option<LeaderId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeciesOnPlanet {
    pub species: SpeciesRef,
    pub pops: f64,
    /// Lowest and highest habitability among this species' pop groups here.
    pub habitability_min: Option<f64>,
    pub habitability_max: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PopGroup {
    pub id: PopGroupId,
    pub species: Option<SpeciesRef>,
    pub stratum: Option<String>,
    pub size: f64,
    pub happiness: Option<f64>,
    pub habitability: Option<f64>,
    /// `ethos`: how many of the group's pops hold each ethic (`ethic_*`).
    #[serde(default)]
    pub ethics: Vec<(String, f64)>,
    /// `ethics_attraction`: pull toward each ethic, in the order of the game's
    /// `common/ethics` definitions. The group's pops drift toward the split
    /// these give (each value over `total_attraction`).
    #[serde(default)]
    pub attraction: Vec<f64>,
    /// `total_attraction`: the sum of `attraction`.
    #[serde(default)]
    pub total_attraction: Option<f64>,
    /// `wanted_factions`: pops that want a faction type the empire doesn't
    /// have yet (`{ type="xenoist" }` entries), by type.
    #[serde(default)]
    pub wanted_new: Vec<(String, f64)>,
    /// `timed_modifier.items`: static modifiers on the group and the days left
    /// (e.g. `pop_recently_conquered`).
    #[serde(default)]
    pub modifiers: Vec<(String, Option<f64>)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: PopJobId,
    pub job: String,
    /// Filled (pops working it); None for unlimited jobs (-1 in the save).
    pub workforce: Option<f64>,
    /// Available; None for unlimited jobs.
    pub max_workforce: Option<f64>,
    pub workforce_limit: Option<f64>,
    pub bonus_workforce: Option<f64>,
    /// Pops assigned via `pop_groups[].amount`.
    pub assigned: f64,
    pub unlimited: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct District {
    pub id: DistrictId,
    pub district: String,
    pub level: Option<i64>,
    pub slots: Vec<ZoneSlotInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ZoneSlotInfo {
    /// None in saves from before 4.6, which have no zone slots: there a district
    /// lists its zones, one per slot.
    pub id: Option<ZoneSlotId>,
    pub slot: Option<String>,
    pub zone: Option<ZoneInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ZoneInfo {
    pub id: ZoneId,
    pub zone: String,
    pub buildings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConstructionItem {
    pub id: ConstructionItemId,
    /// `buildable_planet_building`, `buildable_district`, ...
    pub kind: String,
    /// The key being built (building/district/upgrade/module key).
    pub what: String,
    pub progress: Option<f64>,
    pub progress_needed: Option<f64>,
    pub cost: ResourceMap,
    /// 0-based position in the queue.
    pub position: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FleetKind {
    Military,
    Civilian,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fleet {
    pub id: FleetId,
    pub name: Option<NameTemplate>,
    pub kind: FleetKind,
    pub ship_class: Option<String>,
    pub location: Option<SystemRef>,
    /// Between systems (no `location`): the system it is moving to,
    /// `movement_manager.target_coordinate.origin`, the last system on its route.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<SystemRef>,
    /// ship_size key → number of ships.
    pub ship_counts: BTreeMap<String, usize>,
    pub ship_count: usize,
    /// Which designs its ships are built to, and what those carry.
    pub loadouts: Vec<ShipLoadout>,
    pub military_power: Option<f64>,
    pub hit_points: Option<f64>,
    pub admiral: Option<LeaderId>,
    pub order: Option<FleetOrder>,
    pub stance: Option<String>,
}

/// The ships of a fleet that are built the same way.
#[derive(Debug, Clone, Serialize)]
pub struct ShipLoadout {
    /// `ship_design.<id>.name`
    pub name: Option<NameTemplate>,
    /// `ship_size` of the growth stage the ships are at.
    pub size: String,
    /// Component template keys fitted, repeats kept: every `section.component.template`,
    /// then each `required_component`.
    pub components: Vec<String>,
    /// The ships' own names, one entry per ship.
    pub ships: Vec<Option<NameTemplate>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetOrder {
    /// First key of `current_order`, e.g. `build_megastructure_fleet_order`.
    pub order: String,
    /// First key of `sub_order`, when present.
    pub sub_order: Option<String>,
    /// Selected scalar details (e.g. type="dyson_swarm_1").
    pub details: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Starbase {
    pub id: StarbaseId,
    pub system: Option<SystemRef>,
    pub level: Option<String>,
    pub starbase_type: Option<String>,
    pub modules: Vec<String>,
    pub buildings: Vec<String>,
    pub station_ship: Option<ShipId>,
    pub defense_platforms: usize,
    pub defense_platform_power: f64,
    pub construction: Vec<ConstructionItem>,
    /// A waystation's stockpile (`ships.<station>.resources`): what it collected and holds
    /// until an arkship or logistic ship picks it up. No budget line shows it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stock: ResourceMap,
    /// How full that stockpile is, 0 to 1 (`variables.waystation_collection_fill`, kept by
    /// the game each month).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<f64>,
    /// The wayline a waystation is on (`waystation_networks.<id>.waystations` lists it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<u64>,
    /// A waystation's star (`galactic_object.<id>.star_class`): an observatory there is worth
    /// more at some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub star_class: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Species {
    pub name: Option<NameTemplate>,
    pub plural: Option<NameTemplate>,
    pub class: Option<String>,
    /// `base_ref`: the species this subspecies came from.
    #[serde(default)]
    pub base: Option<SpeciesRef>,
    pub traits: Vec<String>,
    /// `sapient=no` marks a pre-sapient species; absent means sapient.
    #[serde(default)]
    pub sapient: bool,
}

/// One council seat: its `councilor_*` position and the leader in it.
#[derive(Debug, Clone, Serialize)]
pub struct CouncilSeat {
    pub position: String,
    pub leader: Option<LeaderId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Leader {
    pub name: Option<NameTemplate>,
    pub class: Option<String>,
    pub level: Option<i64>,
    /// `bonus_skill_level`: skill on top of the level.
    #[serde(default)]
    pub bonus_skill: Option<i64>,
    pub traits: Vec<String>,
    /// `ethic`: the one ethic a leader holds.
    #[serde(default)]
    pub ethic: Option<String>,
    #[serde(default)]
    pub species: Option<SpeciesRef>,
    /// In the empire's `owned_leaders`. A leader with the empire as `country`
    /// but not owned is a candidate in the recruitment pool.
    #[serde(default)]
    pub owned: bool,
    /// `location.type` (`planet`, `ship`, `spy_network`, ...): where the leader
    /// works. None: no assignment.
    #[serde(default)]
    pub location: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Megastructure {
    pub id: MegastructureId,
    /// Megastructure type key, e.g. `dyson_swarm_1` (stage is part of the key).
    pub kind: String,
    pub system: Option<SystemRef>,
    pub planet: Option<PlanetId>,
    pub planet_name: Option<NameTemplate>,
    /// Upgrade/build queued on it (construction queue items), if any.
    pub construction: Vec<ConstructionItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MegastructureBuild {
    pub kind: String,
    pub fleet: FleetId,
    pub system: Option<SystemRef>,
    pub planet: Option<PlanetId>,
    pub planet_name: Option<NameTemplate>,
    /// `progress` of the build order (build-time units, days at normal speed).
    pub progress: Option<f64>,
    pub in_progress: Option<bool>,
    pub cost: ResourceMap,
}

/// The rights set for one species
/// (`country.<player>.modules.standard_species_rights_module`).
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct SpeciesRights {
    pub living_standard: Option<String>,
    pub citizenship: Option<String>,
    pub military_service: Option<String>,
    pub slavery: Option<String>,
    pub purge: Option<String>,
    pub population_control: Option<String>,
    pub colonization_control: Option<String>,
    pub migration_control: Option<String>,
}

/// One of the player's factions (`pop_factions`, `country` = the player).
#[derive(Debug, Clone, Serialize)]
pub struct Faction {
    pub id: u64,
    /// `type`: the faction type (`common/pop_faction_types`), e.g. `imperialist`.
    pub kind: String,
    pub name: Option<NameTemplate>,
    /// `support_percent`: share of the empire's political power, 0–1.
    pub support: Option<f64>,
    /// `faction_approval`, 0–1.
    pub approval: Option<f64>,
    /// `last_month_pops`: members.
    pub members: Option<f64>,
    /// `pops_change`: members gained or lost last month.
    pub change: Option<f64>,
    /// `support_power`: the political power behind it; its unity is 0.1 × this × approval.
    #[serde(default)]
    pub power: Option<f64>,
    /// `timed_modifier` holds `suppressed_faction`.
    pub suppressed: bool,
    /// `timed_modifier.items`: every static modifier on the faction.
    #[serde(default)]
    pub modifiers: Vec<String>,
    /// `flags`: the faction's flag names.
    #[serde(default)]
    pub flags: Vec<String>,
    /// Whether the block has an `ideology` (Force of Will ideology factions).
    #[serde(default)]
    pub has_ideology: bool,
}

/// Rights, factions and the faction module of the player's empire.
#[derive(Debug, Clone, Serialize, Default)]
pub struct People {
    /// `standard_species_rights_module.default`: rights for species without their own entry.
    pub rights_default: Option<SpeciesRights>,
    /// `primary`, `built_species` and `species_rights` entries, by `species_index`.
    pub rights: BTreeMap<SpeciesRef, SpeciesRights>,
    pub factions: Vec<Faction>,
    /// `standard_pop_factions_module.potential`: faction types that could form now.
    pub potential_factions: Vec<String>,
    /// `standard_pop_factions_module.last_created`: when the last faction formed.
    pub last_faction_created: Option<String>,
    /// `standard_pop_factions_module.total_potential_members`.
    pub potential_members: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Policy {
    pub policy: String,
    pub selected: String,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Edict {
    pub edict: String,
    pub perpetual: bool,
    pub start_date: Option<String>,
    /// `date`: end date for timed edicts (perpetual ones carry a placeholder).
    pub end_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GatingFacts {
    /// `country.flags` keys.
    pub country_flags: Vec<String>,
    /// Top-level `flags` keys (galaxy-wide).
    pub global_flags: Vec<String>,
    /// `country.policy_flags`.
    pub policy_flags: Vec<String>,
    /// `country.type` (e.g. `default`).
    pub country_type: Option<String>,
    /// meta `required_dlcs`: DLCs active in this save.
    pub required_dlcs: Vec<String>,
}

/// Today's market prices, as change from each resource's base price in percent
/// (`market.fluctuations`, MARKET_MIN/MAX_FLUCTUATION_FROM_BASE_PRICE bound it).
#[derive(Debug, Clone, Serialize, Default)]
pub struct MarketPrices {
    /// `market.enabled`: the galactic market has been founded.
    pub galactic_enabled: bool,
    /// `market.galactic_market_access` at the player's place in `market.id`.
    pub galactic_access: bool,
    /// `market.fluctuations`, one per resource in the order of
    /// `common/strategic_resources` (the save does not name them).
    pub galactic: Vec<f64>,
    /// `market.galactic_market_resources`: 1 where the resource is on the galactic market.
    pub galactic_traded: Vec<bool>,
    /// `market.internal_market_fluctuations` entry of the player: resource → change.
    pub internal: BTreeMap<String, f64>,
    /// `market.monthly_trades` of the player. The budget the save keeps leaves them out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monthly: Vec<MonthlyTrade>,
}

/// A trade the market repeats every month.
#[derive(Debug, Clone, Serialize)]
pub struct MonthlyTrade {
    pub resource: String,
    pub amount: f64,
    /// Bought, not sold.
    pub buys: bool,
    /// The price per unit it stops at (`price`); None when it is made at any price.
    pub limit: Option<f64>,
}
