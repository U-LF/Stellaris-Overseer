//! A campaign's history: what each save said, kept after the game has
//! overwritten the save.
//!
//! [`capture`] turns one save into a [`Point`] (figures at one date) and the
//! game's own event log. [`Store`] keeps them in one file per campaign, only
//! ever adding to it, and works out which points belong to the game being
//! shown when an older save was loaded and played on differently.

mod capture;
mod date;
mod line;
mod store;
mod story;

pub use capture::{capture, Capture};
pub use date::day;
pub use line::Line;
pub use store::{Added, FileRef, Reading, Store};
pub use story::{story, End, Fight, Gain, Happening, Life, Story};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Raised when [`capture`] starts keeping something new: a save recorded by an
/// older version is read again while its file is still there.
pub const RECORD_VERSION: u32 = 2;

pub type Amounts = BTreeMap<String, f64>;

/// The whole galaxy at one date, from one save.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Point {
    #[serde(skip)]
    pub date: String,
    /// The game version that wrote the save, e.g. `4.6.2`.
    pub game: String,
    /// Countries people play.
    pub players: Vec<u64>,
    /// Country → id of the newest entry in its event log ([`Event::id`]), empty
    /// for a country that is there but has logged nothing. Like
    /// the date, it is kept beside the figures, where it is read without them.
    #[serde(skip)]
    pub log: BTreeMap<u64, String>,
    pub empires: BTreeMap<u64, Empire>,
    /// Country → the systems it holds.
    pub systems: BTreeMap<u64, Vec<u64>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wars: Vec<War>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub federations: Vec<Federation>,
    /// When wars ended without a winner: the truce's start and everyone who keeps it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub truces: Vec<(String, Vec<u64>)>,
    /// Defensive pacts, each pair once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pacts: Vec<(u64, u64)>,
    /// The played empires in detail.
    pub own: BTreeMap<u64, Own>,
}

/// What every empire has on record.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Empire {
    pub name: String,
    /// `country.type`: `default`, `fallen_empire`, `awakened_fallen_empire`...
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind_since: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruler: Option<Person>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ethics: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub government: Option<String>,
    /// The capital's colony id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capital: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleet_power: Option<f64>,
    #[serde(skip_serializing_if = "is_zero")]
    pub station_power: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub economy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tech: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pops: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub naval: Option<f64>,
    pub colonies: usize,
    pub techs: usize,
    pub traditions: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub perks: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hulls: BTreeMap<String, usize>,
    /// The main resources, whole numbers (a played empire has all of it in [`Own`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub stock: BTreeMap<String, i64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub net: Amounts,
    /// Its five largest species: name and pops.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub species: Vec<(String, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overlord: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct War {
    pub id: u64,
    pub name: String,
    pub since: Option<String>,
    pub attackers: Vec<u64>,
    pub defenders: Vec<u64>,
    pub attacker_goal: Option<String>,
    pub defender_goal: Option<String>,
    /// War exhaustion, 0–1.
    pub attacker_tired: Option<f64>,
    pub defender_tired: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Federation {
    pub id: u64,
    pub name: String,
    pub leader: Option<u64>,
    pub members: Vec<u64>,
}

/// A played empire in detail.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub stock: Amounts,
    /// Budget line → what it brings in a month, by resource.
    pub income: BTreeMap<String, Amounts>,
    pub expenses: BTreeMap<String, Amounts>,
    pub naval_used: Option<f64>,
    /// Worked out from the game files; saves don't keep it.
    pub naval_max: Option<f64>,
    pub starbases_used: Option<f64>,
    pub starbases_max: Option<f64>,
    pub outposts: usize,
    /// Mining and research stations and the like, by ship class.
    pub stations: BTreeMap<String, usize>,
    pub colonies: Vec<Colony>,
    pub fleets: Vec<Fleet>,
    pub megastructures: Vec<Mega>,
    pub factions: Vec<Faction>,
    pub leaders: Vec<Leader>,
    /// Technologies known; repeatable ones as `key*level`.
    pub techs: Vec<String>,
    pub traditions: Vec<String>,
    pub policies: BTreeMap<String, String>,
    pub edicts: Vec<String>,
    /// Empires it has made contact with.
    pub met: Vec<u64>,
    /// Its intel on each empire, so "Your intel only" can look back too.
    pub intel: BTreeMap<u64, i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colony {
    pub id: u64,
    pub planet: Option<u64>,
    pub name: String,
    pub system: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub founded: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub pops: Option<f64>,
    pub stability: Option<f64>,
    pub crime: Option<f64>,
    /// Used and total.
    pub housing: (f64, f64),
    pub amenities: (f64, f64),
    /// Worked and open, civilians and the like left out.
    pub jobs: (f64, f64),
    #[serde(skip_serializing_if = "is_zero")]
    pub unemployed: f64,
    pub net: Amounts,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fleet {
    pub id: u64,
    pub name: String,
    pub power: Option<f64>,
    pub ships: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mega {
    pub id: u64,
    pub kind: String,
    pub system: Option<u64>,
    /// What it brings in and costs a month.
    pub makes: Amounts,
    pub upkeep: Amounts,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Faction {
    pub id: u64,
    pub kind: String,
    pub name: String,
    pub support: Option<f64>,
    pub approval: Option<f64>,
    pub members: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Leader {
    pub id: u64,
    pub name: String,
    pub class: Option<String>,
    pub level: Option<i64>,
    /// Its council seat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
}

/// One entry of a country's event log.
///
/// `id` is made from the entry and the one before it, so the same id means the
/// same entry after the same past. Two games that went different ways share ids
/// up to the first thing that differed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev: Option<String>,
    pub country: u64,
    pub date: String,
    /// The game's name for it, e.g. `first_rebellion`.
    pub what: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<Thing>,
}

/// Something an event is about.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thing {
    /// `country`, `planet`, `megastructure`, `species`...
    pub kind: String,
    pub id: u64,
    /// Its name (a megastructure's type) when the event was first read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<u64>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}
