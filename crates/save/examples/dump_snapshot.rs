//! Prints the extracted snapshot of a save as JSON (debug helper).
fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: dump_snapshot <file.sav>");
    let save = stellaris_save::load_save(std::path::Path::new(&path)).unwrap();
    let t = std::time::Instant::now();
    let snap = stellaris_save::snapshot(&save, None).unwrap();
    eprintln!("extract: {:?}", t.elapsed());
    println!("{}", serde_json::to_string_pretty(&snap).unwrap());
}
