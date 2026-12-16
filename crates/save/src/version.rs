//! The game version a save was written by, and how that version lays the save out.

use serde::Serialize;

/// A Stellaris version, such as 4.6.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct GameVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl GameVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Reads "Corona Borealis v4.6.2", "v4.6.2" or "4.6.2". A missing patch number
    /// counts as 0, and anything after a number ("4.6.0-beta") is ignored. None if
    /// there's no major and minor number.
    pub fn parse(s: &str) -> Option<Self> {
        let number = s.trim().rsplit(' ').next()?;
        let mut parts = number.trim_start_matches(['v', 'V']).split('.');
        let mut next = || {
            let p = parts.next()?;
            let digits = p.len() - p.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            p[..digits].parse().ok()
        };
        let major = next()?;
        let minor = next()?;
        Some(Self::new(major, minor, next().unwrap_or(0)))
    }
}

impl std::fmt::Display for GameVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// How a save is laid out where game versions differ, picked from the version
/// that wrote it. Each layout is read the way that version writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Layout {
    /// 4.6 and later: the version this app is built and checked against.
    /// Later versions are read the same way until a change needs its own layout.
    Current,
    /// Before 4.6 (checked with 4.5.4 saves): districts list their zones
    /// themselves, as there's no `zone_slots` section, and colonies and empires
    /// don't record `num_pops`.
    Before4_6,
}

impl Layout {
    /// The first version read as [`Layout::Current`].
    pub const CURRENT_FROM: GameVersion = GameVersion::new(4, 6, 0);

    pub fn for_version(v: GameVersion) -> Self {
        if v < Self::CURRENT_FROM {
            Self::Before4_6
        } else {
            Self::Current
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_version_numbers() {
        let v = |s| GameVersion::parse(s);
        assert_eq!(v("Corona Borealis v4.6.2"), Some(GameVersion::new(4, 6, 2)));
        assert_eq!(v("Cygnus v4.5.4"), Some(GameVersion::new(4, 5, 4)));
        assert_eq!(v("v4.6"), Some(GameVersion::new(4, 6, 0)));
        assert_eq!(v("4.6.0-beta"), Some(GameVersion::new(4, 6, 0)));
        assert_eq!(
            v("Pyxis v3.14.159265"),
            Some(GameVersion::new(3, 14, 159265))
        );
        assert_eq!(v("Corona Borealis"), None);
        assert_eq!(v(""), None);
        assert_eq!(GameVersion::new(4, 5, 4).to_string(), "4.5.4");
    }

    #[test]
    fn the_version_picks_the_layout() {
        let l = |s| Layout::for_version(GameVersion::parse(s).unwrap());
        assert_eq!(l("Cygnus v4.5.4"), Layout::Before4_6);
        assert_eq!(l("v4.0.0"), Layout::Before4_6);
        assert_eq!(l("v4.6.0"), Layout::Current);
        assert_eq!(l("Corona Borealis v4.6.2"), Layout::Current);
        // newer versions are read like 4.6 until they need a layout of their own
        assert_eq!(l("v4.7.0"), Layout::Current);
    }
}
