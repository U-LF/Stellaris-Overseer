//! `techtree`: offline HTML tech tree page, or a text view.

use std::path::Path;

use anyhow::{Context as _, Result};

use crate::{context, Cli};

pub fn run(
    cli: &Cli,
    open: bool,
    text: bool,
    hide_researched: bool,
    out: Option<&Path>,
    no_save: bool,
) -> Result<()> {
    let cfg = context::config(cli)?;
    let tree = super::tech::load_tree(cli, &cfg, no_save)?;
    if text {
        let s = stellaris_techtree::text::render(&tree, hide_researched);
        match out {
            Some(p) => {
                write(p, s.as_bytes())?;
                eprintln!("wrote {}", super::show_path(p));
            }
            None => print!("{s}"),
        }
        return Ok(());
    }
    let path = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| cfg.output_dir.join("techtree.html"));
    let html = stellaris_techtree::html::render(&tree);
    write(&path, html.as_bytes())?;
    let c = |s| tree.counts.get(&s).copied().unwrap_or(0);
    use stellaris_techtree::State::*;
    eprintln!(
        "wrote {} ({} KB): {} techs{}",
        super::show_path(&path),
        html.len() / 1024,
        tree.techs.len(),
        if tree.has_save {
            format!(
                ", {} researched, {} researching, {} options, {} available, {} locked, {} may not be available",
                c(Researched),
                c(Researching),
                c(Option),
                c(Available),
                c(Locked),
                c(MaybeUnavailable)
            )
        } else {
            String::new()
        }
    );
    if open {
        let abs = std::fs::canonicalize(&path).unwrap_or(path.clone());
        open::that(&abs).with_context(|| format!("opening {} in the browser", abs.display()))?;
    }
    Ok(())
}

fn write(p: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    super::watch::write_atomic(p, bytes)
}
