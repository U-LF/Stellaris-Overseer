use std::time::Instant;
fn main() {
    let p = std::path::PathBuf::from(std::env::args().nth(1).expect("game path"));
    let t = Instant::now();
    let loc = stellaris_gamedata::Localisation::load_english(&p).unwrap();
    println!("loc {} keys in {:?}", loc.len(), t.elapsed());
    let t = Instant::now();
    let g = stellaris_gamedata::GameData::load(&p).unwrap();
    println!(
        "full load {:?}: {} techs, {} warnings",
        t.elapsed(),
        g.techs.len(),
        g.warnings.len()
    );
    for w in g.warnings.iter().take(10) {
        println!("  warn: {w}");
    }
}
