use std::collections::BTreeMap;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let game = stellaris_gamedata::GameData::load(std::path::Path::new(&args[1])).unwrap();
    let save = stellaris_save::load_save(std::path::Path::new(&args[2])).unwrap();
    let snap = stellaris_save::snapshot(&save, None).unwrap();
    let dlc = stellaris_core::config::DlcConfig {
        not_owned: vec!["Nomads".into(), "Willpower".into()],
        assume_others_owned: true,
    };
    let t = stellaris_techtree::analyse(Some(&snap), &game, &dlc);
    println!("counts: {:?}", t.counts);
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut gate_vals: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &t.techs {
        *gate_vals.entry(n.gate.value).or_default() += 1;
        if n.gate.value == "unknown" {
            for r in &n.gate.reasons {
                *reasons.entry(r.clone()).or_default() += 1;
            }
        }
    }
    println!("gate values: {gate_vals:?}");
    let mut rv: Vec<_> = reasons.into_iter().collect();
    rv.sort_by(|a, b| b.1.cmp(&a.1));
    for (r, c) in rv.iter().take(25) {
        println!("  unknown x{c}: {r}");
    }
    // tier check: options/researched techs of tier>=2 vs researched count of previous tier in same area
    println!("tier check (option techs):");
    for n in t.techs.iter().filter(|n| {
        n.state == stellaris_techtree::State::Option
            || n.state == stellaris_techtree::State::Researching
    }) {
        if let Some(g) = &n.tier_gate {
            println!(
                "  {} T{} {} prev-tier in area: {} (needed {})",
                n.name, n.tier, n.area, g.have_in_area, g.needed
            );
        }
    }
    for a in &t.areas {
        println!("{} researched_by_tier {:?}", a.area, a.researched_by_tier);
    }
    // options whose gate is not yes
    for n in t.techs.iter().filter(|n| {
        n.state == stellaris_techtree::State::Option
            && n.gate.value != "yes"
            && n.gate.value != "none"
    }) {
        println!(
            "OPTION with gate {}: {} {:?}",
            n.gate.value, n.key, n.gate.reasons
        );
    }
    // researched techs whose gate is "no"
    for n in t
        .techs
        .iter()
        .filter(|n| n.state == stellaris_techtree::State::Researched && n.gate.value == "no")
    {
        println!("RESEARCHED but gate no: {} {:?}", n.key, n.gate.reasons);
    }
}
