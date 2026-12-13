//! Player detection and the empire header (name, ethics, civics, origin).

use serde::Serialize;
use stellaris_core::clausewitz::Block;
use stellaris_core::ids::{ColonyId, CountryId, SpeciesRef};
use stellaris_core::name::NameTemplate;
use stellaris_core::{OverseerError, Result};

use crate::gamestate::Gamestate;

#[derive(Debug, Clone, Serialize)]
pub struct PlayerInfo {
    pub country: CountryId,
    /// `player.name` (the multiplayer name; "unknown" in single player).
    pub name: Option<String>,
    /// True when the country came from config instead of the save.
    pub overridden: bool,
}

/// Reads `player = { { name="..." country=N } }`.
pub fn detect_player(gs: &Gamestate, override_country: Option<u64>) -> Result<PlayerInfo> {
    if let Some(c) = override_country {
        return Ok(PlayerInfo {
            country: CountryId(c),
            name: None,
            overridden: true,
        });
    }
    let player = gs
        .parse_top("player")?
        .ok_or_else(|| OverseerError::missing("player"))?;
    let first = player
        .as_block()
        .and_then(|b| b.item_blocks().next())
        .ok_or_else(|| {
            OverseerError::format(
                "player",
                "no player entry (observer game?). Set player_country in the config",
            )
        })?;
    let country = first
        .u64("country")
        .ok_or_else(|| OverseerError::missing("player[0].country"))?;
    Ok(PlayerInfo {
        country: CountryId(country),
        name: first.string("name"),
        overridden: false,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct EmpireHeader {
    pub country: CountryId,
    pub name: Option<NameTemplate>,
    pub adjective: Option<NameTemplate>,
    pub ethics: Vec<String>,
    pub civics: Vec<String>,
    pub origin: Option<String>,
    pub government: Option<String>,
    pub authority: Option<String>,
    pub capital: Option<ColonyId>,
    pub founder_species: Option<SpeciesRef>,
    pub personality: Option<String>,
    /// `flag`: the empire's flag (emblem, background, colour names).
    pub flag: Option<EmpireFlag>,
}

/// `country.flag`: `icon` and `background` name files under `flags/`, and
/// `colors` names the flag colours (`"null"` = unused slot).
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct EmpireFlag {
    pub emblem: Option<FlagLayer>,
    pub background: Option<FlagLayer>,
    pub colors: Vec<String>,
}

/// A flag texture: `flags/<category>/<file>`.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FlagLayer {
    pub category: String,
    pub file: String,
}

fn flag(c: &Block) -> Option<EmpireFlag> {
    let f = c.block("flag")?;
    let layer = |k: &str| {
        let b = f.block(k)?;
        Some(FlagLayer {
            category: b.string("category")?,
            file: b.string("file")?,
        })
    };
    Some(EmpireFlag {
        emblem: layer("icon"),
        background: layer("background"),
        colors: f
            .block("colors")
            .map(|b| b.items_str().into_iter().map(String::from).collect())
            .unwrap_or_default(),
    })
}

pub fn empire_header(country_id: CountryId, c: &Block) -> EmpireHeader {
    let gov = c.block("government");
    EmpireHeader {
        country: country_id,
        name: c.get("name").and_then(NameTemplate::from_node),
        adjective: c.get("adjective").and_then(NameTemplate::from_node),
        ethics: c
            .path_block(&["ethos", "ethics"])
            .map(|b| b.items_str().into_iter().map(String::from).collect())
            .or_else(|| {
                c.block("ethos").map(|e| {
                    e.get_all("ethic")
                        .filter_map(|n| n.as_str().map(String::from))
                        .collect()
                })
            })
            .unwrap_or_default(),
        civics: gov
            .and_then(|g| g.block("civics"))
            .map(|b| b.items_str().into_iter().map(String::from).collect())
            .unwrap_or_default(),
        origin: gov.and_then(|g| g.string("origin")),
        government: gov.and_then(|g| g.string("type")),
        authority: gov.and_then(|g| g.string("authority")),
        capital: c.u64("capital").map(ColonyId).and_then(ColonyId::some),
        founder_species: c.u64("founder_species_ref").map(SpeciesRef),
        personality: c.string("personality"),
        flag: flag(c),
    }
}

/// Parses the player's `country` entry.
pub fn country_block(gs: &Gamestate, id: CountryId) -> Result<Block> {
    let node = gs
        .parse_path(&["country", &id.key()])?
        .ok_or_else(|| OverseerError::missing(format!("country.{id}")))?;
    match node {
        stellaris_core::clausewitz::Node::Block(b) => Ok(b),
        _ => Err(OverseerError::format(
            format!("country.{id}"),
            "country entry is not a block (deleted country?)",
        )),
    }
}
