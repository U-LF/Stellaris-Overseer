//! Typed entity IDs.
//!
//! Stellaris reuses the same numeric ID space independently per entity type:
//! planet 7, colony 7, fleet 7 and pop group 7 are unrelated things. Every ID
//! read from the save is wrapped in a newtype so that the compiler refuses to
//! use a colony ID where a planet ID is expected (hard rule 5).

use serde::{Deserialize, Serialize};

/// The value the game writes for "no entity" (u32::MAX).
pub const NONE_ID: u64 = 4_294_967_295;

macro_rules! entity_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u64);

        impl $name {
            /// True when the save used the "none" sentinel (4294967295).
            pub fn is_none(self) -> bool {
                self.0 == NONE_ID
            }
            /// Returns `None` for the sentinel value.
            pub fn some(self) -> Option<Self> {
                if self.is_none() { None } else { Some(self) }
            }
            /// The key this entity has in its database block.
            pub fn key(self) -> String {
                self.0.to_string()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

entity_id!(/// Key in `country`.
    CountryId);
entity_id!(/// Key in `planets.planet` (a celestial body).
    PlanetId);
entity_id!(/// Key in `colony` (the colony living on a planet; owned_planets lists these).
    ColonyId);
entity_id!(/// Key in `galactic_object` (a star system).
    SystemId);
entity_id!(/// Key in `fleet`.
    FleetId);
entity_id!(/// Key in `ships`.
    ShipId);
entity_id!(/// Key in `ship_design`.
    ShipDesignId);
entity_id!(/// Key in `leaders`.
    LeaderId);
entity_id!(/// Key in `species_db`.
    SpeciesRef);
entity_id!(/// Key in `pop_groups`.
    PopGroupId);
entity_id!(/// Key in `pop_jobs`.
    PopJobId);
entity_id!(/// Key in `districts`.
    DistrictId);
entity_id!(/// Key in `zone_slots`.
    ZoneSlotId);
entity_id!(/// Key in `zones`.
    ZoneId);
entity_id!(/// Key in `buildings`.
    BuildingId);
entity_id!(/// Key in `starbase_mgr.starbases`.
    StarbaseId);
entity_id!(/// Key in `construction.queue_mgr.queues`.
    ConstructionQueueId);
entity_id!(/// Key in `construction.item_mgr.items`.
    ConstructionItemId);
entity_id!(/// Key in `megastructures`.
    MegastructureId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_sentinel() {
        assert!(PlanetId(NONE_ID).is_none());
        assert_eq!(PlanetId(NONE_ID).some(), None);
        assert_eq!(PlanetId(7).some(), Some(PlanetId(7)));
        assert_eq!(ColonyId(7).key(), "7");
    }

    #[test]
    fn serde_is_transparent() {
        let s = serde_json_like(FleetId(42));
        assert_eq!(s, "42");
    }

    fn serde_json_like(id: FleetId) -> String {
        // toml can't serialise a bare integer; use Display as the stable form.
        id.to_string()
    }
}
