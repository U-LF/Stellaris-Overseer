//! Builds the resolved report (display names + internal keys) from a snapshot.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_core::name::NameTemplate;
use stellaris_core::NOT_FOUND;
use stellaris_gamedata::GameData;
use stellaris_save::model::*;

use crate::config::ExportConfig;

/// A display name with its internal key (the key is kept for JSON output).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Named {
    pub key: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub generated_by: String,
    pub header: Header,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub economy: Option<EconomySection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub research: Option<ResearchSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traditions: Option<TraditionsSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planets: Option<Vec<PlanetSection>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleets: Option<FleetsSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starbases: Option<StarbasesSection>,
    /// Game settings chosen at setup.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub galaxy: Option<crate::world::GalaxySettings>,
    /// Planets to settle or terraform inside the borders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colonization: Option<crate::world::Colonization>,
    /// Owned megastructures in detail, and what each type costs and gives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub megastructures: Option<crate::world::Megastructures>,
    /// Display names of every resource key (for text; not in the JSON).
    #[serde(skip)]
    pub res_names: BTreeMap<String, String>,
    /// Every empire, federations, wars, and who would fight if you declared war.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empires: Option<crate::empires::EmpiresSection>,
    /// Pops, species rights, ethics and factions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub people: Option<crate::people::PeopleSection>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Header {
    pub save_file: String,
    pub save_name: String,
    pub game_version: String,
    pub installed_game_version: Option<String>,
    pub version_mismatch: bool,
    pub date: String,
    pub empire_name: String,
    pub empire_adjective: Option<String>,
    pub player_country: u64,
    pub ethics: Vec<Named>,
    pub civics: Vec<Named>,
    pub origin: Option<Named>,
    pub government: Option<Named>,
    pub authority: Option<Named>,
    pub founder_species: Option<String>,
    /// A nomad: its colonies are arkships, and it owns no systems.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nomadic: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResourceRow {
    pub key: String,
    pub name: String,
    pub stockpile: Option<f64>,
    pub income: Option<f64>,
    pub expense: Option<f64>,
    pub net: Option<f64>,
    /// `budget.last_month.balance` total for this resource.
    pub net_last_month: Option<f64>,
    /// A nomad: about what waystations gather of it a month. No figure of the save has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gathers: Option<f64>,
    /// A nomad's energy and minerals: kept together in the Operational Reserves (`RESERVES`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pooled: bool,
    /// The Operational Reserves: how much fits, and the game's word for how full they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<ReserveLevel>,
}

/// The row of a nomad's Operational Reserves: energy and minerals in one store, one for one.
pub const RESERVES: &str = "operational_reserves";

#[derive(Debug, Clone, Serialize)]
pub struct ReserveLevel {
    /// From 0, the lowest: Critical, Low, Medium, High.
    pub stage: usize,
    pub name: String,
}

/// (base + Σ add) × (1 + Σ mult) × galaxy_mult, less any federation fleet share.
#[derive(Debug, Clone, Serialize)]
pub struct NavalBlock {
    pub max: f64,
    pub base: f64,
    pub add: f64,
    pub mult: f64,
    pub galaxy_mult: f64,
    pub sources: Vec<NavalSourceRow>,
    /// Bonuses that might apply but can't be settled from the save (not counted).
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NavalSourceRow {
    /// base, tech, tradition, perk, civic, ethic, authority, policy, edict,
    /// empire, council, job, starbase_module, starbase_building, building,
    /// megastructure, difficulty, vacant_seat, federation_perk, federation_fleet
    pub kind: String,
    pub key: String,
    pub name: String,
    /// Jobs (of 100 workforce), modules, buildings; for the AI's difficulty
    /// bonus, the share that applies so far; for a federation, its share.
    pub count: f64,
    pub add: f64,
    pub mult: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EconomySection {
    pub resources: Vec<ResourceRow>,
    pub budget_found: bool,
    pub empire_size: Option<f64>,
    pub colonies: usize,
    pub total_pops: Option<f64>,
    /// Sum of the colonies' recorded `num_pops` (used when the country total is missing).
    pub pops_sum_of_planets: Option<f64>,
    pub naval_capacity_used: Option<f64>,
    /// Worked out from the game files (see `naval`); saves don't keep it.
    pub naval_capacity_max: Option<f64>,
    /// How the maximum naval capacity adds up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub naval: Option<NavalBlock>,
    pub starbase_capacity_used: Option<f64>,
    pub starbase_capacity_max: Option<f64>,
    /// Monthly income per budget line (game order).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub income_sources: Option<Vec<BudgetLine>>,
    /// Monthly expenses per budget line (game order).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expense_sources: Option<Vec<BudgetLine>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub megastructures: Option<MegastructuresBlock>,
    /// Mining/research stations and observation posts (not fleets).
    pub orbital_stations: Vec<(Named, usize)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colony_production: Option<Vec<ColonyEconRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policies: Option<Vec<PolicyRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edicts: Option<Vec<EdictRow>>,
    /// Nomads: what waits in their waystations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waystations: Option<WaystationStock>,
}

/// What a nomad's waystations have collected and hold until an arkship or a logistic ship
/// picks it up. The save's monthly income leaves it out, as the game's own does.
#[derive(Debug, Clone, Serialize)]
pub struct WaystationStock {
    pub count: usize,
    /// Those that are full of something: it stops piling up until a ship collects it.
    pub full: usize,
    pub total: ResourceMap,
    /// About what all of them gather a month, by the game's rules (`gather`). The save has no
    /// figure for it.
    pub gathers: ResourceMap,
    /// Fullest first.
    pub stations: Vec<WaystationRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WaystationRow {
    /// The starbase, as in `StarbaseRow::id`.
    pub id: u64,
    pub system: Option<String>,
    pub level: Option<Named>,
    pub stock: ResourceMap,
    /// About what it gathers a month.
    pub gathers: ResourceMap,
    /// 0 to 1, as the game last noted it (once a month).
    pub fill: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BudgetLine {
    pub key: String,
    pub name: String,
    pub amounts: ResourceMap,
}

#[derive(Debug, Clone, Serialize)]
pub struct MegastructureRow {
    pub id: u64,
    pub kind: Named,
    pub system: Option<String>,
    /// Planet/star it is built at.
    pub location: Option<String>,
    /// Unconditional upkeep from game files (before modifiers).
    pub base_upkeep: ResourceMap,
    /// Its output comes from the planet/star it is built on (game files: use_planet_resource).
    pub uses_planet_resource: bool,
    pub construction: Vec<ConstructionRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MegastructureBuildRow {
    pub kind: Named,
    pub fleet: Option<String>,
    pub system: Option<String>,
    pub location: Option<String>,
    /// Build progress as recorded in the fleet order (days).
    pub progress: Option<f64>,
    /// `in_progress=yes`: the ship is building (otherwise still on its way).
    pub started: bool,
    /// `build_time` from game files (days, before modifiers).
    pub base_build_time: Option<f64>,
    /// The same with your megastructure build speed bonus.
    pub build_time: Option<f64>,
    pub cost: ResourceMap,
}

#[derive(Debug, Clone, Serialize)]
pub struct MegastructuresBlock {
    pub owned: Vec<MegastructureRow>,
    pub building: Vec<MegastructureBuildRow>,
    /// `budget.current_month.expenses.megastructures`.
    pub recorded_upkeep: Option<ResourceMap>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ColonyEconRow {
    pub name: String,
    pub designation: Option<Named>,
    pub pops: Option<f64>,
    /// `profits` as recorded (produces − upkeep).
    pub net: Option<ResourceMap>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PolicyRow {
    pub policy: Named,
    pub selected: Named,
}

#[derive(Debug, Clone, Serialize)]
pub struct EdictRow {
    pub edict: Named,
    pub perpetual: bool,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TechRef {
    pub key: String,
    pub name: String,
    /// Base cost from game files (before any modifiers).
    pub base_cost: Option<f64>,
    /// What it costs this empire: [`stellaris_techtree::pace::price`].
    pub cost: Option<f64>,
    /// Repeatables: what each further level adds to the cost (for this empire).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_per_level: Option<f64>,
    pub tier: Option<i64>,
    /// The game flags it as dangerous (`is_dangerous`).
    pub dangerous: bool,
    /// Why it is dangerous, for this game (checked against the game files).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub danger: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CurrentResearch {
    pub tech: TechRef,
    /// `progress` of the queue entry; None when the save records none.
    pub progress: Option<f64>,
    /// `stored_techpoints_for_tech` for this tech, if any (kept separately; not added to progress).
    pub stored_points: Option<f64>,
    pub started: Option<String>,
    /// Months left at this area's research income this month.
    pub months_left: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResearchAreaRow {
    pub area: Named,
    /// Research points this area gets a month (budget net).
    pub per_month: Option<f64>,
    /// Research speed bonus for the area: progress a month is `per_month` ×
    /// (1 + speed + the tech's category bonus).
    pub speed: f64,
    pub queue_found: bool,
    pub current: Option<CurrentResearch>,
    pub queued_after: Vec<TechRef>,
    pub options: Vec<TechRef>,
    pub auto_research: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResearchSection {
    pub found: bool,
    /// Tech cost for this empire over base cost: the galaxy's tech cost setting ×
    /// (1 + EMPIRE_SIZE_TECH_COST_PENALTY × (empire size − EMPIRE_SIZE_BASE)).
    pub cost_mult: Option<f64>,
    /// How much more a tech costs per tier by the difficulty (0 when the galaxy has that off),
    /// and the difficulty.
    pub cost_step: f64,
    pub difficulty: Option<String>,
    /// A nomad: what its ships pick up at waystations comes on top of the monthly research.
    pub nomadic: bool,
    pub empire_size: Option<f64>,
    /// The galaxy setting `technology` (tech cost slider).
    pub cost_setting: Option<f64>,
    /// Research speed bonuses: (source, "all" / area / category, amount).
    pub speed_sources: Vec<(String, String, f64)>,
    /// `category_<category>_research_speed_mult` by category.
    pub category_speed: BTreeMap<String, f64>,
    pub areas: Vec<ResearchAreaRow>,
    pub researched_count: usize,
    pub repeatable_levels: Vec<(Named, i64)>,
    pub stored_points: Vec<(Named, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub researched: Option<Vec<Named>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraditionTree {
    pub category: Named,
    pub picks: Vec<Named>,
    /// Picks out of the tree's total (adoption and finish included), per game files.
    pub total_in_tree: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraditionsSection {
    pub trees: Vec<TraditionTree>,
    /// Picks whose tree could not be determined from game files.
    pub other_picks: Vec<Named>,
    pub ascension_perks: Vec<Named>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeciesRow {
    pub species: String,
    pub pops: f64,
    pub habitability_min: Option<f64>,
    pub habitability_max: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ZoneRow {
    pub slot: Option<String>,
    pub zone: Option<Named>,
    pub buildings: Vec<Named>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DistrictRow {
    pub district: Named,
    pub level: Option<i64>,
    pub zones_built: usize,
    pub zone_slots: usize,
    pub zones: Vec<ZoneRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConstructionRow {
    pub position: usize,
    pub kind: String,
    pub item: Named,
    pub progress: Option<f64>,
    pub progress_needed: Option<f64>,
    /// progress_needed − progress, in build-time units (days at normal speed).
    pub remaining: Option<f64>,
    pub cost: ResourceMap,
}

#[derive(Debug, Clone, Serialize)]
pub struct PopGroupRow {
    pub species: String,
    pub stratum: Named,
    pub size: f64,
    pub happiness: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobRow {
    pub job: Named,
    pub filled: Option<f64>,
    pub available: Option<f64>,
    pub limit: Option<f64>,
    pub assigned: f64,
    pub unlimited: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductionRow {
    pub key: String,
    pub name: String,
    pub produces: Option<f64>,
    pub upkeep: Option<f64>,
    pub net: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanetSection {
    pub colony_id: u64,
    pub planet_id: Option<u64>,
    pub name: String,
    pub class: Option<Named>,
    pub size: Option<i64>,
    pub designation: Option<Named>,
    pub system: Option<String>,
    pub stability: Option<f64>,
    pub crime: Option<f64>,
    pub amenities: Option<f64>,
    pub amenities_usage: Option<f64>,
    pub free_amenities: Option<f64>,
    pub total_housing: Option<f64>,
    pub housing_usage: Option<f64>,
    pub free_housing: Option<f64>,
    pub pops: Option<f64>,
    pub species: Vec<SpeciesRow>,
    pub districts: Vec<DistrictRow>,
    pub buildings: Vec<Named>,
    pub construction: Vec<ConstructionRow>,
    pub construction_simultaneous: Option<i64>,
    pub pop_groups: Vec<PopGroupRow>,
    pub jobs: Vec<JobRow>,
    pub civilians: f64,
    pub unemployed: f64,
    /// Pops being purged.
    pub purging: f64,
    pub production: Option<Vec<ProductionRow>>,
    pub governor: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetRow {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub ship_class: Option<Named>,
    pub location: Option<String>,
    /// Between systems (no `location`): the system it is moving to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    pub ships: Vec<(Named, usize)>,
    pub ship_total: usize,
    /// Military fleets: the designs its ships are built to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub designs: Vec<FleetDesign>,
    pub power: Option<f64>,
    pub admiral: Option<String>,
    pub order: Option<String>,
    pub order_raw: Option<FleetOrder>,
}

/// The ships of one fleet that are built the same way.
#[derive(Debug, Clone, Serialize)]
pub struct FleetDesign {
    pub name: String,
    pub hull: Named,
    /// The names of the ships built to it.
    pub ships: Vec<String>,
    pub fit: Vec<crate::empires::FitGroup>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetsSection {
    pub military: Vec<FleetRow>,
    pub civilian: Vec<FleetRow>,
    pub total_military_power: f64,
    /// The part of it in a nomad's arkships, which aren't in the list of fleets.
    pub arkship_power: f64,
    pub stations: Vec<(Named, usize)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StarbaseRow {
    pub id: u64,
    pub system: Option<String>,
    pub level: Option<Named>,
    pub modules: Vec<Named>,
    pub buildings: Vec<Named>,
    pub defense_platforms: usize,
    pub defense_platform_power: f64,
    pub construction: Vec<ConstructionRow>,
    pub is_outpost: bool,
    /// `ark` or `way` for a nomad's arkship or waystation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nomad: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StarbasesSection {
    pub starbases: Vec<StarbaseRow>,
    /// Outpost systems when outposts are summarised instead of listed.
    pub outpost_systems: Vec<String>,
    pub outpost_count: usize,
}

/// A nomad's energy and minerals sit in one store, which the game shows as Operational Reserves and
/// keeps as a situation. The stockpiles the save still lists for them run on past its capacity and
/// mean nothing.
fn pool_reserves(rows: &mut Vec<ResourceRow>, snap: &Snapshot, game: &GameData) {
    const KIND: &str = "situation_nomad_economy";
    let Some(s) = (snap.situations.iter()).find(|s| s.kind == KIND && snap.empire.nomadic) else {
        return;
    };
    let mut both = ResourceRow {
        key: RESERVES.into(),
        name: game.loc.display(&format!("concept_{RESERVES}")),
        stockpile: Some(s.progress),
        income: None,
        expense: None,
        net: None,
        net_last_month: None,
        gathers: None,
        pooled: false,
        capacity: s.size,
        level: (game.modifiers.situations.get(KIND))
            .and_then(|d| d.stages.get(s.stage))
            .map(|(k, _)| ReserveLevel {
                stage: s.stage,
                name: game.loc.display(k),
            }),
    };
    for r in rows.iter_mut() {
        if r.key != "energy" && r.key != "minerals" {
            continue;
        }
        r.stockpile = None;
        r.pooled = true;
        for (to, v) in [
            (&mut both.income, r.income),
            (&mut both.expense, r.expense),
            (&mut both.net, r.net),
            (&mut both.net_last_month, r.net_last_month),
            (&mut both.gathers, r.gathers),
        ] {
            if let Some(v) = v {
                *to = Some(to.unwrap_or(0.0) + v);
            }
        }
    }
    rows.insert(0, both);
}

fn waystation_stock(snap: &Snapshot, n: &Names) -> Option<WaystationStock> {
    if !snap.empire.nomadic {
        return None;
    }
    let mut stations: Vec<&stellaris_save::model::Starbase> = (snap.starbases.iter())
        .filter(|s| s.level.as_deref().is_some_and(|l| l.contains("waystation")))
        .collect();
    if stations.is_empty() {
        return None;
    }
    let held = |s: &stellaris_save::model::Starbase| s.stock.values().sum::<f64>();
    stations.sort_by(|a, b| {
        (b.fill.unwrap_or(0.0).total_cmp(&a.fill.unwrap_or(0.0)))
            .then(held(b).total_cmp(&held(a)))
            .then(a.id.0.cmp(&b.id.0))
    });
    let mut total = ResourceMap::new();
    for (k, v) in stations.iter().flat_map(|s| s.stock.iter()) {
        *total.entry(k.clone()).or_insert(0.0) += v;
    }
    let em = crate::mods::empire_modifiers(snap, n.game);
    let month = crate::gather::Gatherer::new(snap, n.game, &em).month();
    let mut gathers = ResourceMap::new();
    for (k, v) in month.values().flatten() {
        *gathers.entry(k.clone()).or_insert(0.0) += v;
    }
    Some(WaystationStock {
        count: stations.len(),
        full: (stations.iter())
            .filter(|s| s.fill.is_some_and(|f| f >= 1.0))
            .count(),
        total,
        gathers,
        stations: (stations.iter())
            .map(|s| WaystationRow {
                id: s.id.0,
                system: s.system.as_ref().map(|x| n.template(&x.name)),
                level: s.level.as_deref().map(|l| n.starbase_level(l)),
                stock: s.stock.clone(),
                gathers: month.get(&s.id.0).cloned().unwrap_or_default(),
                fill: s.fill,
            })
            .collect(),
    })
}

/// Name lookups against the game's localisation.
pub struct Names<'a> {
    pub game: &'a GameData,
}

impl<'a> Names<'a> {
    pub fn key(&self, k: &str) -> Named {
        Named {
            key: k.to_string(),
            name: self.game.loc.display(k),
        }
    }
    fn any(&self, k: &str, candidates: &[&str]) -> Named {
        Named {
            key: k.to_string(),
            name: self.game.loc.display_any(candidates),
        }
    }
    pub fn job(&self, t: &str) -> Named {
        self.any(t, &[&format!("job_{t}"), t])
    }
    pub fn stratum(&self, c: &str) -> Named {
        self.any(c, &[&format!("pop_cat_{c}"), c])
    }
    pub fn starbase_part(&self, k: &str) -> Named {
        self.any(k, &[&format!("sm_{k}"), &format!("sb_{k}"), k])
    }
    pub fn starbase_level(&self, l: &str) -> Named {
        match self.game.defs.starbase_level_ship_size.get(l) {
            Some(ss) => self.any(l, &[ss, l]),
            None => self.key(l),
        }
    }
    pub fn area(&self, a: &str) -> Named {
        let cap = match a {
            "physics" => "Physics",
            "society" => "Society",
            "engineering" => "Engineering",
            other => other,
        };
        Named {
            key: a.to_string(),
            name: self
                .game
                .loc
                .text(a)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| cap.to_string()),
        }
    }
    pub fn template(&self, t: &Option<NameTemplate>) -> String {
        t.as_ref()
            .map(|t| self.game.loc.name(t))
            .unwrap_or_else(|| NOT_FOUND.to_string())
    }
    pub fn tech(&self, k: &str) -> TechRef {
        let info = self.game.techs.get(k);
        TechRef {
            key: k.to_string(),
            name: info
                .map(|t| t.name.clone())
                .unwrap_or_else(|| self.game.loc.display(k)),
            base_cost: info.and_then(|t| t.cost),
            cost: None,
            cost_per_level: info.and_then(|t| t.cost_per_level),
            tier: info.and_then(|t| t.tier),
            dangerous: info.is_some_and(|t| t.is_dangerous),
            danger: None,
        }
    }
    /// Names a construction item by its kind.
    pub fn buildable(&self, kind: &str, what: &str) -> Named {
        match kind {
            "buildable_starbase_upgrade" => self.starbase_level(what),
            "buildable_starbase_module" | "buildable_starbase_building" => self.starbase_part(what),
            _ => self.key(what),
        }
    }
}

fn budget_lines(lines: &[(String, ResourceMap)], game: &GameData) -> Vec<BudgetLine> {
    lines
        .iter()
        .filter(|(_, m)| m.values().any(|v| *v != 0.0))
        .map(|(k, m)| BudgetLine {
            key: k.clone(),
            name: budget_category_name(k, game),
            amounts: m.clone(),
        })
        .collect()
}

/// Budget categories are localised under their own key; fall back to a readable form.
fn budget_category_name(k: &str, game: &GameData) -> String {
    if k == "none" {
        return "Uncategorised".to_string();
    }
    match game.loc.text(k).filter(|t| !t.trim().is_empty()) {
        Some(t) => t,
        None => {
            let mut out = String::new();
            for (i, w) in k.split('_').filter(|w| !w.is_empty()).enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                let mut c = w.chars();
                if let Some(f) = c.next() {
                    out.extend(f.to_uppercase());
                    out.push_str(c.as_str());
                }
            }
            out
        }
    }
}

pub(crate) const RESOURCE_ORDER: [&str; 11] = [
    "energy",
    "minerals",
    "food",
    "consumer_goods",
    "alloys",
    "influence",
    "unity",
    "trade",
    "physics_research",
    "society_research",
    "engineering_research",
];

fn humanize_order(o: &FleetOrder) -> String {
    let clean = |s: &str| {
        let s = s
            .trim_end_matches("_fleet_order")
            .trim_end_matches("_order");
        match s {
            "cultural_envoy_automate" => "automatic".to_string(),
            "cultural_envoy_convert" => "converting pops".to_string(),
            _ => s.replace('_', " "),
        }
    };
    let mut s = clean(&o.order);
    if let Some(sub) = &o.sub_order {
        s.push_str(&format!(": {}", clean(sub)));
    }
    let details: Vec<String> = o
        .details
        .iter()
        .filter(|(k, _)| k == "type")
        .map(|(_, v)| v.clone())
        .collect();
    if !details.is_empty() {
        s.push_str(&format!(" ({})", details.join(", ")));
    }
    s
}

pub fn build(snap: &Snapshot, game: &GameData, cfg: &ExportConfig) -> Report {
    let n = Names { game };
    let mut notes = snap.notes.clone();

    let empire_name = n.template(&snap.empire.name);
    let installed = game.installed_version.clone();
    let save_ver = snap
        .save
        .game_version
        .rsplit(' ')
        .next()
        .unwrap_or(&snap.save.game_version)
        .trim_start_matches('v')
        .to_string();
    let version_mismatch = installed
        .as_deref()
        .map(|i| i.trim_start_matches('v') != save_ver)
        .unwrap_or(false);
    if version_mismatch {
        notes.push(format!(
            "Save was written by {} but the installed game is {}; tech data comes from the installed game.",
            snap.save.game_version,
            installed.clone().unwrap_or_default()
        ));
    }
    let header = Header {
        save_file: snap.save.file.clone(),
        save_name: snap.save.save_name.clone(),
        game_version: snap.save.game_version.clone(),
        installed_game_version: installed,
        version_mismatch,
        date: snap.save.date.clone(),
        empire_name,
        empire_adjective: snap.empire.adjective.as_ref().map(|a| game.loc.name(a)),
        player_country: snap.player.country.0,
        ethics: snap.empire.ethics.iter().map(|e| n.key(e)).collect(),
        civics: snap.empire.civics.iter().map(|e| n.key(e)).collect(),
        origin: snap.empire.origin.as_deref().map(|e| n.key(e)),
        government: snap.empire.government.as_deref().map(|e| n.key(e)),
        authority: snap.empire.authority.as_deref().map(|e| n.key(e)),
        nomadic: snap.empire.nomadic,
        founder_species: snap
            .empire
            .founder_species
            .and_then(|s| snap.species.get(&s))
            .map(|s| n.template(&s.name)),
    };

    let species_name = |r: Option<stellaris_core::ids::SpeciesRef>| -> String {
        r.and_then(|r| snap.species.get(&r))
            .map(|s| n.template(&s.name))
            .unwrap_or_else(|| NOT_FOUND.to_string())
    };
    let leader_name = |id: Option<stellaris_core::ids::LeaderId>| -> Option<String> {
        let id = id?;
        Some(match snap.leaders.get(&id) {
            Some(l) => {
                let mut s = n.template(&l.name);
                if let Some(lv) = l.level {
                    s.push_str(&format!(" (lvl {lv})"));
                }
                s
            }
            None => format!("leader {id} ({NOT_FOUND})"),
        })
    };

    // Economy
    let economy = cfg.sections.economy.then(|| {
        let e = &snap.economy;
        let naval = stellaris_techtree::naval::naval_capacity(snap, game);
        let mut keys: Vec<String> = RESOURCE_ORDER.iter().map(|s| s.to_string()).collect();
        let mut extra: BTreeSet<String> = BTreeSet::new();
        if let Some(st) = &e.stockpile {
            extra.extend(st.keys().cloned());
        }
        extra.extend(e.income.keys().cloned());
        extra.extend(e.expenses.keys().cloned());
        extra.extend(e.net.keys().cloned());
        for k in extra {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let budget_val = |m: &ResourceMap, k: &str| -> Option<f64> {
            if e.budget_found {
                Some(m.get(k).copied().unwrap_or(0.0))
            } else {
                None
            }
        };
        let waystations = waystation_stock(snap, &n);
        let mut resources: Vec<ResourceRow> = keys
            .iter()
            .map(|k| ResourceRow {
                key: k.clone(),
                name: game.loc.display(k),
                stockpile: e.stockpile.as_ref().and_then(|s| s.get(k).copied()),
                income: budget_val(&e.income, k),
                expense: budget_val(&e.expenses, k),
                net: budget_val(&e.net, k),
                net_last_month: e
                    .last_month_found
                    .then(|| e.last_month_net.get(k).copied().unwrap_or(0.0)),
                gathers: waystations.as_ref().and_then(|w| w.gathers.get(k).copied()),
                pooled: false,
                capacity: None,
                level: None,
            })
            .collect();
        pool_reserves(&mut resources, snap, game);
        EconomySection {
            resources,
            budget_found: e.budget_found,
            empire_size: e.empire_size,
            colonies: e.colonies,
            total_pops: e.num_pops,
            pops_sum_of_planets: {
                let v: Vec<f64> = snap.planets.iter().filter_map(|p| p.num_pops).collect();
                (!v.is_empty()).then(|| v.iter().sum())
            },
            naval_capacity_used: e.naval_capacity_used,
            naval_capacity_max: e.naval_capacity_max.or(Some(naval.max)),
            naval: Some(NavalBlock {
                max: naval.max,
                base: naval.base,
                add: naval.add,
                mult: naval.mult,
                galaxy_mult: naval.galaxy_mult,
                sources: naval
                    .sources
                    .iter()
                    .map(|s| NavalSourceRow {
                        kind: s.kind.clone(),
                        key: s.key.clone(),
                        name: stellaris_techtree::naval::source_name(game, s),
                        count: s.count,
                        add: s.add,
                        mult: s.mult,
                    })
                    .collect(),
                unknown: naval.unknown.clone(),
            }),
            starbase_capacity_used: e.starbase_capacity_used,
            starbase_capacity_max: e.starbase_capacity_max,
            income_sources: cfg
                .economy
                .show_budget_breakdown
                .then(|| budget_lines(&e.income_by_category, game)),
            expense_sources: cfg
                .economy
                .show_budget_breakdown
                .then(|| budget_lines(&e.expenses_by_category, game)),
            megastructures: cfg.economy.show_megastructures.then(|| {
                let defs = &game.defs.megastructures;
                let build_speed =
                    crate::mods::empire_modifiers(snap, game).get("megastructure_build_speed_mult");
                let sysname = |s: &Option<SystemRef>| s.as_ref().map(|x| n.template(&x.name));
                let place = |t: &Option<NameTemplate>| t.as_ref().map(|t| game.loc.name(t));
                MegastructuresBlock {
                    owned: snap
                        .megastructures
                        .iter()
                        .map(|m| MegastructureRow {
                            id: m.id.0,
                            kind: n.key(&m.kind),
                            system: sysname(&m.system),
                            location: place(&m.planet_name),
                            base_upkeep: defs
                                .get(&m.kind)
                                .map(|d| d.upkeep.clone())
                                .unwrap_or_default(),
                            uses_planet_resource: defs
                                .get(&m.kind)
                                .is_some_and(|d| d.use_planet_resource),
                            construction: m
                                .construction
                                .iter()
                                .map(|c| construction_row(&n, c))
                                .collect(),
                        })
                        .collect(),
                    building: snap
                        .megastructures_building
                        .iter()
                        .map(|b| MegastructureBuildRow {
                            kind: n.key(&b.kind),
                            fleet: snap
                                .fleets
                                .iter()
                                .find(|f| f.id == b.fleet)
                                .map(|f| n.template(&f.name)),
                            system: sysname(&b.system),
                            location: place(&b.planet_name),
                            progress: b.progress,
                            started: b.in_progress.unwrap_or(false),
                            base_build_time: defs.get(&b.kind).and_then(|d| d.build_time),
                            build_time: defs
                                .get(&b.kind)
                                .and_then(|d| d.build_time)
                                .map(|t| t / (1.0 + build_speed).max(0.01)),
                            cost: b.cost.clone(),
                        })
                        .collect(),
                    recorded_upkeep: e.budget_found.then(|| {
                        e.expenses_by_category
                            .iter()
                            .find(|(k, _)| k == "megastructures")
                            .map(|(_, m)| m.clone())
                            .unwrap_or_default()
                    }),
                }
            }),
            orbital_stations: snap
                .stations
                .iter()
                .filter(|(k, _)| {
                    matches!(
                        k.as_str(),
                        "shipclass_mining_station"
                            | "shipclass_research_station"
                            | "shipclass_observation_station"
                    )
                })
                .map(|(k, v)| (n.key(k), *v))
                .collect(),
            colony_production: cfg.economy.show_colony_production.then(|| {
                snap.planets
                    .iter()
                    .map(|p| ColonyEconRow {
                        name: n.template(&p.name),
                        designation: p.designation.as_deref().map(|d| n.key(d)),
                        pops: p.num_pops,
                        net: p.profits.clone(),
                    })
                    .collect()
            }),
            policies: cfg.economy.show_policies_and_edicts.then(|| {
                snap.policies
                    .iter()
                    .map(|p| PolicyRow {
                        policy: Named {
                            key: p.policy.clone(),
                            name: game
                                .loc
                                .display_any(&[&format!("policy_{}", p.policy), &p.policy]),
                        },
                        selected: n.key(&p.selected),
                    })
                    .collect()
            }),
            waystations,
            edicts: cfg.economy.show_policies_and_edicts.then(|| {
                snap.edicts
                    .iter()
                    .map(|x| EdictRow {
                        edict: Named {
                            key: x.edict.clone(),
                            name: game
                                .loc
                                .display_any(&[&format!("edict_{}", x.edict), &x.edict]),
                        },
                        perpetual: x.perpetual,
                        start_date: x.start_date.clone(),
                        end_date: x.end_date.clone(),
                    })
                    .collect()
            }),
        }
    });

    // Research
    let research = cfg.sections.research.then(|| {
        let r = &snap.research;
        let cost_setting = snap
            .galaxy
            .iter()
            .find(|(k, _)| k == "technology")
            .and_then(|(_, v)| v.parse::<f64>().ok());
        let cost_mult = snap.economy.empire_size.map(|size| {
            let d = &game.world.defines;
            let pen = d
                .get("EMPIRE_SIZE_TECH_COST_PENALTY")
                .copied()
                .unwrap_or(0.002);
            let base = d.get("EMPIRE_SIZE_BASE").copied().unwrap_or(100.0);
            cost_setting.unwrap_or(1.0) * (1.0 + pen * (size - base).max(0.0))
        });
        let cost_step = stellaris_techtree::pace::difficulty_step(game, &snap.galaxy);
        // levels already researched: each makes a repeatable tech's next one cost more
        let levels: BTreeMap<&str, i64> = (r.researched.iter())
            .map(|t| (t.tech.as_str(), t.level))
            .collect();
        let tech = |k: &str| {
            let mut t = n.tech(k);
            let mult = cost_mult.unwrap_or(1.0);
            let level = levels.get(k).copied().unwrap_or(0);
            t.cost = (game.techs.get(k))
                .and_then(|x| stellaris_techtree::pace::price(x, level, mult, cost_step));
            let by_tier = 1.0 + cost_step * t.tier.unwrap_or(0) as f64;
            t.cost_per_level = t.cost_per_level.map(|c| c * by_tier * mult);
            if t.dangerous {
                t.danger = stellaris_techtree::danger::danger_info(k, Some(snap), game).map(|d| {
                    let mut s = d.risk;
                    for y in d.yours {
                        s.push_str(&format!(" {y}"));
                    }
                    s
                });
            }
            t
        };
        let (speed, category_speed, speed_sources) =
            stellaris_techtree::analysis::research_speed(snap, game);
        let cat_bonus = |key: &str| -> f64 {
            game.techs
                .techs
                .get(key)
                .map(|t| {
                    t.categories
                        .iter()
                        .filter_map(|c| category_speed.get(c))
                        .sum()
                })
                .unwrap_or(0.0)
        };
        let areas = r
            .areas
            .iter()
            .map(|a| {
                let rkey = if a.area.ends_with("_research") {
                    a.area.clone()
                } else {
                    format!("{}_research", a.area)
                };
                let per_month = snap
                    .economy
                    .budget_found
                    .then(|| snap.economy.net.get(&rkey).copied().unwrap_or(0.0));
                let area_speed = speed
                    .get(a.area.trim_end_matches("_research"))
                    .copied()
                    .unwrap_or(0.0);
                let current = a.queue.first().map(|q| {
                    let t = tech(&q.tech);
                    let rate = per_month.map(|pm| pm * (1.0 + area_speed + cat_bonus(&q.tech)));
                    let months_left = match (t.cost, rate) {
                        (Some(c), Some(pm)) if pm > 0.0 => {
                            Some((c - q.progress.unwrap_or(0.0)).max(0.0) / pm)
                        }
                        _ => None,
                    };
                    CurrentResearch {
                        tech: t,
                        progress: q.progress,
                        stored_points: r.stored_points_for_tech.get(&q.tech).copied(),
                        started: q.date.clone(),
                        months_left,
                    }
                });
                ResearchAreaRow {
                    area: n.area(&a.area),
                    per_month,
                    speed: area_speed,
                    queue_found: a.queue_found,
                    current,
                    queued_after: a.queue.iter().skip(1).map(|q| tech(&q.tech)).collect(),
                    options: a.options.iter().map(|t| tech(t)).collect(),
                    auto_research: a.auto_research,
                }
            })
            .collect();
        ResearchSection {
            found: r.tech_status_found,
            cost_mult,
            cost_step,
            difficulty: stellaris_techtree::pace::difficulty_name(&snap.galaxy),
            nomadic: snap.empire.nomadic,
            empire_size: snap.economy.empire_size,
            cost_setting,
            speed_sources,
            category_speed: category_speed.clone(),
            areas,
            researched_count: r.researched.len(),
            repeatable_levels: r
                .researched
                .iter()
                .filter(|t| t.level > 1)
                .map(|t| (n.key(&t.tech), t.level))
                .collect(),
            stored_points: r
                .stored_points_for_tech
                .iter()
                .map(|(k, v)| (n.key(k), *v))
                .collect(),
            researched: cfg
                .research
                .show_researched_list
                .then(|| r.researched.iter().map(|t| n.key(&t.tech)).collect()),
        }
    });

    // Traditions
    let traditions = cfg.sections.traditions.then(|| {
        let t = &snap.traditions;
        let mut trees: Vec<TraditionTree> = t
            .categories
            .iter()
            .map(|c| TraditionTree {
                category: n.key(c),
                picks: Vec::new(),
                total_in_tree: game
                    .defs
                    .tradition_categories
                    .get(c)
                    .map(|tc| tc.all().count()),
            })
            .collect();
        let mut other_picks = Vec::new();
        for p in &t.picks {
            match game
                .defs
                .tradition_category_of(p)
                .and_then(|cat| trees.iter_mut().find(|tr| tr.category.key == cat))
            {
                Some(tree) => tree.picks.push(n.key(p)),
                None => other_picks.push(n.key(p)),
            }
        }
        TraditionsSection {
            trees,
            other_picks,
            ascension_perks: t.ascension_perks.iter().map(|p| n.key(p)).collect(),
        }
    });

    // Planets
    let planets = cfg.sections.planets.then(|| {
        snap.planets
            .iter()
            .map(|p| {
                let mut jobs: Vec<JobRow> = p
                    .jobs
                    .iter()
                    .filter(|j| {
                        cfg.planets.show_empty_unlimited_jobs || !j.unlimited || j.assigned > 0.0
                    })
                    .map(|j| JobRow {
                        job: n.job(&j.job),
                        filled: j.workforce,
                        available: j.max_workforce,
                        limit: j.workforce_limit,
                        assigned: j.assigned,
                        unlimited: j.unlimited,
                    })
                    .collect();
                jobs.sort_by(|a, b| {
                    b.filled
                        .unwrap_or(b.assigned)
                        .partial_cmp(&a.filled.unwrap_or(a.assigned))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let production = match (&p.produces, &p.upkeep, &p.profits) {
                    (None, None, None) => None,
                    (pr, up, pf) => {
                        let mut keys: BTreeSet<String> = BTreeSet::new();
                        for m in [pr, up, pf].into_iter().flatten() {
                            keys.extend(m.keys().cloned());
                        }
                        let mut ordered: Vec<String> = RESOURCE_ORDER
                            .iter()
                            .filter(|k| keys.contains(**k))
                            .map(|s| s.to_string())
                            .collect();
                        ordered.extend(
                            keys.into_iter()
                                .filter(|k| !RESOURCE_ORDER.contains(&k.as_str())),
                        );
                        Some(
                            ordered
                                .into_iter()
                                .map(|k| ProductionRow {
                                    name: game.loc.display(&k),
                                    produces: pr
                                        .as_ref()
                                        .map(|m| m.get(&k).copied().unwrap_or(0.0)),
                                    upkeep: up.as_ref().map(|m| m.get(&k).copied().unwrap_or(0.0)),
                                    net: pf.as_ref().map(|m| m.get(&k).copied().unwrap_or(0.0)),
                                    key: k,
                                })
                                .collect(),
                        )
                    }
                };
                PlanetSection {
                    colony_id: p.colony_id.0,
                    planet_id: p.planet_id.map(|x| x.0),
                    name: n.template(&p.name),
                    class: p.class.as_deref().map(|c| n.key(c)),
                    size: p.size,
                    designation: p.designation.as_deref().map(|d| n.key(d)),
                    system: p.system.as_ref().map(|s| n.template(&s.name)),
                    stability: p.stability,
                    crime: p.crime,
                    amenities: p.amenities,
                    amenities_usage: p.amenities_usage,
                    free_amenities: p.free_amenities,
                    total_housing: p.total_housing,
                    housing_usage: p.housing_usage,
                    free_housing: p.free_housing,
                    pops: p.num_pops,
                    species: p
                        .species
                        .iter()
                        .map(|s| SpeciesRow {
                            species: species_name(Some(s.species)),
                            pops: s.pops,
                            habitability_min: s.habitability_min,
                            habitability_max: s.habitability_max,
                        })
                        .collect(),
                    districts: p
                        .districts
                        .iter()
                        .map(|d| DistrictRow {
                            district: n.key(&d.district),
                            level: d.level,
                            zones_built: d.slots.iter().filter(|s| s.zone.is_some()).count(),
                            zone_slots: d.slots.len(),
                            zones: d
                                .slots
                                .iter()
                                .map(|s| ZoneRow {
                                    slot: s.slot.clone(),
                                    zone: s.zone.as_ref().map(|z| n.key(&z.zone)),
                                    buildings: s
                                        .zone
                                        .as_ref()
                                        .map(|z| z.buildings.iter().map(|b| n.key(b)).collect())
                                        .unwrap_or_default(),
                                })
                                .collect(),
                        })
                        .collect(),
                    buildings: p.buildings.iter().map(|b| n.key(b)).collect(),
                    construction: p
                        .construction
                        .iter()
                        .map(|c| construction_row(&n, c))
                        .collect(),
                    construction_simultaneous: p.construction_simultaneous,
                    pop_groups: p
                        .pop_groups
                        .iter()
                        .map(|g| PopGroupRow {
                            species: species_name(g.species),
                            stratum: g.stratum.as_deref().map(|s| n.stratum(s)).unwrap_or_else(
                                || Named {
                                    key: String::new(),
                                    name: NOT_FOUND.into(),
                                },
                            ),
                            size: g.size,
                            happiness: g.happiness,
                        })
                        .collect(),
                    jobs,
                    civilians: p.civilians,
                    unemployed: p.unemployed,
                    purging: p.purging,
                    production,
                    governor: leader_name(p.governor),
                }
            })
            .collect()
    });

    // Fleets
    let fleets = cfg.sections.fleets.then(|| {
        let row = |f: &Fleet| FleetRow {
            id: f.id.0,
            name: n.template(&f.name),
            kind: match f.kind {
                FleetKind::Military => "Military".into(),
                FleetKind::Civilian => "Civilian".into(),
            },
            ship_class: f.ship_class.as_deref().map(|c| n.key(c)),
            location: f.location.as_ref().map(|s| n.template(&s.name)),
            destination: f.destination.as_ref().map(|s| n.template(&s.name)),
            ships: f.ship_counts.iter().map(|(k, v)| (n.key(k), *v)).collect(),
            ship_total: f.ship_count,
            designs: match f.kind {
                FleetKind::Military => (f.loadouts.iter())
                    .map(|l| FleetDesign {
                        name: (l.name.as_ref())
                            .map(|t| game.loc.name(t))
                            .unwrap_or_else(|| "Unnamed design".into()),
                        hull: n.key(&l.size),
                        ships: l.ships.iter().map(|s| n.template(s)).collect(),
                        fit: crate::empires::fit_groups(game, &l.components),
                    })
                    .collect(),
                FleetKind::Civilian => Vec::new(),
            },
            power: f.military_power,
            admiral: leader_name(f.admiral),
            order: f.order.as_ref().map(humanize_order),
            order_raw: f.order.clone(),
        };
        let military: Vec<FleetRow> = snap
            .fleets
            .iter()
            .filter(|f| f.kind == FleetKind::Military)
            .map(row)
            .collect();
        let civilian: Vec<FleetRow> = snap
            .fleets
            .iter()
            .filter(|f| f.kind == FleetKind::Civilian)
            .map(row)
            .collect();
        let arkship_power = (snap.diplomacy.empires.iter())
            .find(|e| e.header.country == snap.player.country)
            .map_or(0.0, |e| e.arkship_power);
        FleetsSection {
            // warships only (the game leaves army transports out of fleet power), special ones
            // too, and a nomad's arkships
            total_military_power: arkship_power
                + (snap.fleets.iter())
                    .filter(|f| {
                        let class = f.ship_class.as_deref();
                        f.kind == FleetKind::Military
                            && matches!(
                                class,
                                Some("shipclass_military" | "shipclass_military_special")
                            )
                    })
                    .filter_map(|f| f.military_power)
                    .sum::<f64>(),
            arkship_power,
            military,
            civilian,
            stations: snap.stations.iter().map(|(k, v)| (n.key(k), *v)).collect(),
        }
    });

    // Starbases
    let starbases = cfg.sections.starbases.then(|| {
        let mut rows = Vec::new();
        let mut outposts = Vec::new();
        for s in &snap.starbases {
            let is_outpost = s.level.as_deref() == Some("starbase_level_outpost");
            let system = s.system.as_ref().map(|x| n.template(&x.name));
            if is_outpost && !cfg.starbases.include_outposts {
                outposts.push(system.unwrap_or_else(|| NOT_FOUND.into()));
                continue;
            }
            rows.push(StarbaseRow {
                id: s.id.0,
                system,
                level: s.level.as_deref().map(|l| n.starbase_level(l)),
                modules: s.modules.iter().map(|m| n.starbase_part(m)).collect(),
                buildings: s.buildings.iter().map(|m| n.starbase_part(m)).collect(),
                defense_platforms: s.defense_platforms,
                defense_platform_power: s.defense_platform_power,
                construction: s
                    .construction
                    .iter()
                    .map(|c| construction_row(&n, c))
                    .collect(),
                is_outpost,
                nomad: match s.level.as_deref().unwrap_or_default() {
                    l if l.contains("arkship") => Some("ark"),
                    l if l.contains("waystation") => Some("way"),
                    _ => None,
                },
            });
        }
        let outpost_count = snap
            .starbases
            .iter()
            .filter(|s| s.level.as_deref() == Some("starbase_level_outpost"))
            .count();
        StarbasesSection {
            starbases: rows,
            outpost_systems: outposts,
            outpost_count,
        }
    });

    Report {
        generated_by: format!("stellaris-overseer {}", env!("CARGO_PKG_VERSION")),
        header,
        economy,
        research,
        traditions,
        planets,
        fleets,
        starbases,
        galaxy: if cfg.sections.game_setup {
            crate::world::galaxy_settings(snap, game)
        } else {
            None
        },
        // nomads don't settle planets
        colonization: (cfg.sections.colonization && !snap.empire.nomadic)
            .then(|| crate::world::colonization(snap, game)),
        megastructures: cfg
            .sections
            .megastructures
            .then(|| crate::world::megastructures(snap, game)),
        empires: if cfg.sections.empires {
            crate::empires::empires(snap, game)
        } else {
            None
        },
        people: if cfg.sections.people {
            crate::people::people(snap, game)
        } else {
            None
        },
        res_names: res_names(snap, game),
        notes,
    }
}

/// Names for every resource key the game defines or the save mentions.
fn res_names(snap: &Snapshot, game: &GameData) -> BTreeMap<String, String> {
    let e = &snap.economy;
    let mut keys: BTreeSet<String> = RESOURCE_ORDER.iter().map(|s| s.to_string()).collect();
    if let Some(st) = &e.stockpile {
        keys.extend(st.keys().cloned());
    }
    keys.extend(e.income.keys().cloned());
    keys.extend(game.world.market_value.keys().cloned());
    keys.into_iter()
        .map(|k| {
            let v = game.loc.display(&k);
            (k, v)
        })
        .collect()
}

fn construction_row(n: &Names, c: &ConstructionItem) -> ConstructionRow {
    ConstructionRow {
        position: c.position,
        kind: c.kind.trim_start_matches("buildable_").replace('_', " "),
        item: n.buildable(&c.kind, &c.what),
        progress: c.progress,
        progress_needed: c.progress_needed,
        remaining: match (c.progress, c.progress_needed) {
            (Some(p), Some(t)) => Some((t - p).max(0.0)),
            _ => None,
        },
        cost: c.cost.clone(),
    }
}
