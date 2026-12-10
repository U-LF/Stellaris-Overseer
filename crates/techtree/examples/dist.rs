fn main() {
    let args: Vec<String> = std::env::args().collect();
    let game = stellaris_gamedata::GameData::load(std::path::Path::new(&args[1])).unwrap();
    let mut m: std::collections::BTreeMap<(String, i64, bool), usize> = Default::default();
    for t in game.techs.techs.values() {
        *m.entry((
            t.area.clone().unwrap_or_default(),
            t.tier.unwrap_or(-1),
            t.is_repeatable,
        ))
        .or_default() += 1;
    }
    for (k, v) in m {
        println!("{k:?}: {v}");
    }
    let edges: usize = game
        .techs
        .techs
        .values()
        .map(|t| t.prerequisites.len())
        .sum();
    println!("edges {edges}");
}
