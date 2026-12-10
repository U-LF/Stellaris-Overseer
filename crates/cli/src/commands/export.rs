//! `export`: status export to terminal, file or clipboard.

use std::path::Path;

use anyhow::{Context as _, Result};
use stellaris_export::{ExportConfig, Format};

use crate::{context, Cli};

pub fn run(cli: &Cli, section: &str, format: &str, copy: bool, out: Option<&Path>) -> Result<()> {
    let cfg = context::config(cli)?;
    let format: Format = format.parse().map_err(anyhow::Error::msg)?;
    let export_cfg = ExportConfig::load_or_default(cfg.export_config.as_deref())?.only(section)?;
    let pick = context::pick_save(cli, &cfg)?;
    let loaded = context::load_everything(&cfg, &pick.path)?;
    let text = stellaris_export::render(&loaded.snapshot, &loaded.game, &export_cfg, format);

    if let Some(path) = out {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        std::fs::write(path, &text).with_context(|| format!("writing {}", path.display()))?;
        eprintln!(
            "wrote {} ({} bytes) from {}",
            path.display(),
            text.len(),
            pick.display_name()
        );
    }
    if copy {
        context::copy_to_clipboard(&text)?;
        eprintln!(
            "copied {} characters to the clipboard",
            text.chars().count()
        );
    }
    if out.is_none() && !copy {
        print!("{text}");
    }
    Ok(())
}
