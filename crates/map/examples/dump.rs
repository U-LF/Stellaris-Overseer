//! Writes the map data for a save as JSON, for checking the map by hand.
//!
//! `cargo run -p stellaris-map --example dump -- <save.sav> <game dir> <cache dir> <out.json>`

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("usage: dump <save.sav> <game dir> <cache dir> <out.json>");
        std::process::exit(2);
    }
    let t = std::time::Instant::now();
    let save = stellaris_save::load_save(Path::new(&a[0]))?;
    let snap = stellaris_save::snapshot(&save, None)?;
    let game = stellaris_gamedata::cache::load_cached(
        Path::new(&a[1]),
        Path::new(&a[2]),
        Some(&save.meta.version),
    )?;
    let report = stellaris_export::build(&snap, &game, &stellaris_export::ExportConfig::default());
    let t1 = t.elapsed();
    let galaxy = stellaris_save::extract::galaxy::galaxy(&save, snap.player.country.0)?;
    let t2 = t.elapsed();
    if std::env::var("DUMP_DEBUG").is_ok() {
        let mine: Vec<_> = galaxy
            .colonies
            .iter()
            .filter(|(_, c)| c.owner == Some(snap.player.country.0))
            .collect();
        eprintln!(
            "colonies {} | mine {} | with pops {} | planet_system {} | sample {:?}",
            galaxy.colonies.len(),
            mine.len(),
            galaxy
                .colonies
                .values()
                .filter(|c| c.pops.is_some())
                .count(),
            galaxy.planet_system.len(),
            mine.iter()
                .take(3)
                .map(|(p, c)| (p, c.pops, galaxy.planet_system.get(p)))
                .collect::<Vec<_>>()
        );
    }
    let brief = stellaris_map::build(&galaxy, &snap, &report, &game);
    let t3 = t.elapsed();
    let s = serde_json::to_string(&brief)?;
    std::fs::write(&a[3], &s)?;
    eprintln!(
        "{} KB | load+report {:?} | galaxy {:?} | map {:?}",
        s.len() / 1024,
        t1,
        t2 - t1,
        t3 - t2
    );
    Ok(())
}
