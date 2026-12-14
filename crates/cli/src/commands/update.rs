//! `update`: ask GitHub for a newer version and install it.

use std::io::Write as _;

use anyhow::{bail, Result};
use stellaris_update as upd;

pub fn run(check_only: bool) -> Result<()> {
    let built = if upd::RELEASE_BUILD {
        ""
    } else {
        " (built from source)"
    };
    println!("This version   : {}{built}", upd::VERSION);
    let feed = upd::Feed::github();
    let releases = upd::check(&feed)?;
    let newer = upd::newer_than(&releases, upd::VERSION);
    let Some(newest) = newer.first() else {
        match releases.first() {
            Some(r) => println!("Newest release : {}. You're up to date.", r.version),
            None => println!("Newest release : none published yet"),
        }
        return Ok(());
    };
    println!(
        "Newest release : {} ({})",
        newest.version,
        newest.published.get(..10).unwrap_or("date unknown")
    );
    for r in &newer {
        println!("\n== {} ==", r.version);
        print_notes(&r.notes);
    }
    println!("\nRelease page   : {}", newest.url);
    if check_only {
        return Ok(());
    }

    let paths = upd::Paths::current()?;
    upd::cleanup(&paths);
    if let Some(why) = upd::blocker(&paths, newest) {
        bail!("{why}\nDownload it from {}", newest.url);
    }
    let mut out = std::io::stdout();
    upd::download(&feed, newest, &paths, &mut |done, total| {
        let mb = |b: u64| b as f64 / 1_048_576.0;
        let _ = write!(
            out,
            "\rDownloading    : {:.1} of {:.1} MB",
            mb(done),
            mb(total)
        );
        let _ = out.flush();
    })?;
    println!();
    upd::verify_runs(&paths.new, &newest.version)?;
    upd::swap(&paths)?;
    println!(
        "Updated to {}. Start Stellaris Overseer again to use it.",
        newest.version
    );
    Ok(())
}

/// Release notes as plain text: headings without their marks, bullets kept.
fn print_notes(notes: &str) {
    let mut blank = false;
    for line in notes.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            if !blank {
                println!();
            }
            blank = true;
            continue;
        }
        blank = false;
        match line.trim_start().strip_prefix('#') {
            Some(h) => println!("{}", h.trim_start_matches('#').trim().to_uppercase()),
            None => println!("{line}"),
        }
    }
}
