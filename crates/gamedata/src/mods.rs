//! Text from the mods a save was played with, so names they add can be shown.
//!
//! Only text the base game doesn't have is taken. A mod's rules, costs and its
//! rewordings of the game's own text are left out: everything else the tool
//! shows comes from the base game's files, and its names should match.

use std::path::{Path, PathBuf};

use stellaris_core::clausewitz::parse_document;

use crate::Localisation;

/// Adds the English text of `mods` (names as in the save's `meta.mods`) to `loc`.
/// `mod_dirs` are the game's `mod` folders, whose .mod files say where each mod is.
/// Mods that aren't installed any more are skipped. When two mods add the same key,
/// the one listed first in the save wins. Returns how many entries were added.
pub fn add_text(loc: &mut Localisation, mod_dirs: &[PathBuf], mods: &[String]) -> usize {
    if mods.is_empty() {
        return 0;
    }
    let installed: Vec<(String, PathBuf)> = mod_dirs.iter().flat_map(|d| installed(d)).collect();
    let mut added = 0;
    for name in mods {
        let mut found = false;
        for (_, folder) in installed.iter().filter(|(n, _)| n == name) {
            found = true;
            added += loc.add_missing(Localisation::load_mod_english(folder));
        }
        if !found {
            tracing::info!(
                "mod \"{name}\" isn't installed as a folder: its names show as raw keys"
            );
        }
    }
    added
}

/// Name and folder of every mod with a .mod file in `mod_dir`.
fn installed(mod_dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(mod_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mod")))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|f| {
            let text = std::fs::read(f).ok()?;
            let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
            let doc = parse_document(text).ok()?;
            // a path in the file can be relative to the folder that holds `mod`
            let folder = mod_dir.parent()?.join(doc.string("path")?);
            folder.is_dir().then_some((doc.string("name")?, folder))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellaris_core::name::NameTemplate;

    fn write(p: PathBuf, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn adds_only_what_the_game_lacks() {
        let t = tempfile::tempdir().unwrap();
        let user = t.path();
        let far = user.join("workshop").join("1");
        // one mod by its full path, one relative to the user folder, one not in the save
        write(
            user.join("mod/ugc_1.mod"),
            &format!(
                "name=\"Empire Names\"\ntags={{ \"x\" }}\npath=\"{}\"",
                far.display().to_string().replace('\\', "/")
            ),
        );
        write(
            user.join("mod/fleets.mod"),
            "\u{feff}name=\"Fleets\"\npath=\"mod/fleets\"",
        );
        write(user.join("mod/off.mod"), "name=\"Off\"\npath=\"mod/off\"");
        write(
            far.join("localisation/english/names_l_english.yml"),
            "\u{feff}l_english:\n the_c:0 \"The\"\n GAME:0 \"Changed\"\n",
        );
        write(
            far.join("localisation/french/names_l_french.yml"),
            "l_french:\n only_french:0 \"Le\"\n",
        );
        write(
            user.join("mod/fleets/localisation/fleets_l_english.yml"),
            "l_english:\n the_c:0 \"Second\"\n F_ORD:0 \"$ORD$ Hunting Party\"\n",
        );
        write(
            user.join("mod/off/localisation/english/off_l_english.yml"),
            "l_english:\n off_key:0 \"Off\"\n",
        );

        let mut loc = Localisation::from_text(" GAME:0 \"Original\"");
        let mods = ["Empire Names", "Gone", "Fleets"].map(String::from);
        assert_eq!(add_text(&mut loc, &[user.join("mod")], &mods), 2);
        assert_eq!(loc.raw("GAME"), Some("Original"));
        assert_eq!(loc.raw("the_c"), Some("The"));
        assert_eq!(loc.raw("F_ORD"), Some("$ORD$ Hunting Party"));
        assert!(!loc.contains("only_french") && !loc.contains("off_key"));

        // the empire name the save writes as %ADJ% -> the_c -> Virani
        let mut word = NameTemplate::key("the_c");
        word.variables = vec![("1".into(), NameTemplate::key("Virani"))];
        let mut name = NameTemplate::key("%ADJ%");
        name.variables = vec![("1".into(), word)];
        assert_eq!(loc.name(&name), "The Virani");
    }

    #[test]
    fn no_mods_changes_nothing() {
        let mut loc = Localisation::from_text(" GAME:0 \"Original\"");
        assert_eq!(add_text(&mut loc, &[PathBuf::from("nowhere")], &[]), 0);
        assert_eq!(
            add_text(&mut loc, &[PathBuf::from("nowhere")], &["X".into()]),
            0
        );
        assert_eq!(loc.len(), 1);
    }
}
