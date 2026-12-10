//! `export.toml`: which sections and fields the export includes.

use std::path::Path;

use serde::{Deserialize, Serialize};
use stellaris_core::{AdvisorError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct ExportConfig {
    pub sections: Sections,
    pub economy: EconomyOpts,
    pub research: ResearchOpts,
    pub planets: PlanetOpts,
    pub fleets: FleetOpts,
    pub starbases: StarbaseOpts,
    pub format: FormatOpts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sections {
    pub header: bool,
    pub economy: bool,
    pub research: bool,
    pub traditions: bool,
    pub planets: bool,
    pub fleets: bool,
    pub starbases: bool,
    pub notes: bool,
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            header: true,
            economy: true,
            research: true,
            traditions: true,
            planets: true,
            fleets: true,
            starbases: true,
            notes: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EconomyOpts {
    /// Empire size, colonies, pops, naval and starbase capacity.
    pub show_empire_stats: bool,
    /// Income and expenses per budget line (jobs, stations, megastructures, ...).
    pub show_budget_breakdown: bool,
    /// Owned megastructures, ones being built, and their recorded upkeep.
    pub show_megastructures: bool,
    /// Net production of every colony (as recorded).
    pub show_colony_production: bool,
    /// Active policies and edicts.
    pub show_policies_and_edicts: bool,
}

impl Default for EconomyOpts {
    fn default() -> Self {
        Self {
            show_empire_stats: true,
            show_budget_breakdown: true,
            show_megastructures: true,
            show_colony_production: true,
            show_policies_and_edicts: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResearchOpts {
    pub show_options: bool,
    pub show_queue: bool,
    pub show_stored_points: bool,
    /// Full list of researched techs (long).
    pub show_researched_list: bool,
}

impl Default for ResearchOpts {
    fn default() -> Self {
        Self {
            show_options: true,
            show_queue: true,
            show_stored_points: true,
            show_researched_list: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlanetOpts {
    pub show_habitability: bool,
    pub show_districts: bool,
    pub show_buildings: bool,
    pub show_construction: bool,
    pub show_pop_groups: bool,
    pub show_jobs: bool,
    /// Include unlimited jobs (civilian, servant, ...) even when nobody works them.
    pub show_empty_unlimited_jobs: bool,
    pub show_production: bool,
}

impl Default for PlanetOpts {
    fn default() -> Self {
        Self {
            show_habitability: true,
            show_districts: true,
            show_buildings: true,
            show_construction: true,
            show_pop_groups: true,
            show_jobs: true,
            show_empty_unlimited_jobs: false,
            show_production: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FleetOpts {
    pub show_military: bool,
    pub show_civilian: bool,
    pub show_stations_summary: bool,
    pub show_orders: bool,
}

impl Default for FleetOpts {
    fn default() -> Self {
        Self {
            show_military: true,
            show_civilian: true,
            show_stations_summary: true,
            show_orders: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StarbaseOpts {
    /// List outposts as table rows instead of a one-line summary.
    pub include_outposts: bool,
    pub show_construction: bool,
}

impl Default for StarbaseOpts {
    fn default() -> Self {
        Self {
            include_outposts: false,
            show_construction: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FormatOpts {
    /// Decimal places in Markdown (JSON always has full precision).
    pub decimals: usize,
}

impl Default for FormatOpts {
    fn default() -> Self {
        Self { decimals: 1 }
    }
}

impl ExportConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|e| AdvisorError::io(path, e))?;
        toml::from_str(&text).map_err(|e| AdvisorError::Config(format!("{}: {e}", path.display())))
    }

    pub fn load_or_default(path: Option<&Path>) -> Result<Self> {
        match path {
            Some(p) => Self::load(p),
            None => Ok(Self::default()),
        }
    }

    /// Restricts sections to one of: all, economy, planets, fleets, starbases, research.
    pub fn only(self, section: &str) -> Result<Self> {
        self.only_sections(section)
    }

    /// Restricts sections to a comma-separated list of economy, planets, fleets,
    /// starbases and research (research includes traditions). `all` anywhere in
    /// the list keeps every section. The header and notes stay as configured.
    pub fn only_sections(mut self, list: &str) -> Result<Self> {
        let names: Vec<&str> = list
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .collect();
        if let Some(bad) = names.iter().find(|n| {
            !matches!(
                **n,
                "all" | "economy" | "planets" | "fleets" | "starbases" | "research"
            )
        }) {
            return Err(AdvisorError::Config(format!(
                "unknown section `{bad}` (use all, economy, planets, fleets, starbases, research)"
            )));
        }
        if names.is_empty() {
            return Err(AdvisorError::Config(
                "no section given (use all, economy, planets, fleets, starbases, research)".into(),
            ));
        }
        if names.contains(&"all") {
            return Ok(self);
        }
        let s = &mut self.sections;
        *s = Sections {
            header: s.header,
            economy: false,
            research: false,
            traditions: false,
            planets: false,
            fleets: false,
            starbases: false,
            notes: true,
        };
        for n in names {
            match n {
                "economy" => s.economy = true,
                "planets" => s.planets = true,
                "fleets" => s.fleets = true,
                "starbases" => s.starbases = true,
                "research" => {
                    s.research = true;
                    s.traditions = true;
                }
                _ => unreachable!("checked above"),
            }
        }
        Ok(self)
    }
}

pub const DEFAULT_EXPORT_TOML: &str = include_str!("../../../export.toml");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_export_toml_parses_and_matches_defaults() {
        let c: ExportConfig = toml::from_str(DEFAULT_EXPORT_TOML).unwrap();
        let d = ExportConfig::default();
        assert_eq!(
            toml::to_string(&c).unwrap(),
            toml::to_string(&d).unwrap(),
            "export.toml should document the defaults"
        );
    }

    #[test]
    fn only_restricts() {
        let c = ExportConfig::default().only("fleets").unwrap();
        assert!(c.sections.fleets && c.sections.header);
        assert!(!c.sections.planets && !c.sections.economy);
        assert!(ExportConfig::default().only("bogus").is_err());
    }

    #[test]
    fn only_sections_combines() {
        let c = ExportConfig::default()
            .only_sections("economy, planets")
            .unwrap();
        let s = &c.sections;
        assert!(s.header && s.economy && s.planets && s.notes);
        assert!(!s.fleets && !s.starbases && !s.research && !s.traditions);
        let c = ExportConfig::default()
            .only_sections("research,fleets")
            .unwrap();
        assert!(
            c.sections.research
                && c.sections.traditions
                && c.sections.fleets
                && !c.sections.economy
        );
        let all = ExportConfig::default()
            .only_sections("planets,all")
            .unwrap();
        assert!(all.sections.economy && all.sections.fleets);
        assert!(ExportConfig::default()
            .only_sections("economy,bogus")
            .is_err());
        assert!(ExportConfig::default().only_sections(" , ").is_err());
        // a header turned off in export.toml stays off
        let mut off = ExportConfig::default();
        off.sections.header = false;
        assert!(!off.only_sections("economy").unwrap().sections.header);
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let c: ExportConfig = toml::from_str("[sections]\nplanets = false\n").unwrap();
        assert!(!c.sections.planets);
        assert!(c.sections.fleets);
        assert!(c.planets.show_jobs);
    }
}
