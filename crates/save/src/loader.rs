//! Finding saves and loading them safely.
//!
//! The original .sav is never opened for parsing: it is copied to a private
//! temp directory first (hard rule 1). If the game is still writing the file
//! (size/mtime changing, sharing violation, or a truncated ZIP) we wait and
//! retry.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use stellaris_core::{OverseerError, Result};

use crate::gamestate::Gamestate;
use crate::meta::Meta;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFileInfo {
    pub path: PathBuf,
    pub modified: SystemTime,
    pub size: u64,
}

impl SaveFileInfo {
    /// "campaign_folder/file.sav"
    pub fn display_name(&self) -> String {
        let file = self
            .path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        match self.path.parent().and_then(|p| p.file_name()) {
            Some(dir) => format!("{}/{}", dir.to_string_lossy(), file),
            None => file,
        }
    }
}

/// All .sav files in the given folders and their campaign subfolders.
pub fn find_saves(dirs: &[PathBuf]) -> Vec<SaveFileInfo> {
    let mut out = Vec::new();
    for dir in dirs {
        collect(dir, 0, &mut out);
    }
    out.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    out
}

fn collect(dir: &Path, depth: usize, out: &mut Vec<SaveFileInfo>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            if depth < 2 {
                collect(&p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("sav")) {
            out.push(SaveFileInfo {
                path: p,
                modified: md.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                size: md.len(),
            });
        }
    }
}

pub fn newest_save(dirs: &[PathBuf]) -> Result<SaveFileInfo> {
    find_saves(dirs)
        .into_iter()
        .next()
        .ok_or_else(|| OverseerError::NoSaveFound {
            dirs: dirs.to_vec(),
        })
}

#[derive(Debug, Clone, Default)]
pub struct LoadTimings {
    pub copy: Duration,
    pub unzip: Duration,
    pub index: Duration,
    pub attempts: u32,
}

#[derive(Debug)]
pub struct LoadedSave {
    pub info: SaveFileInfo,
    pub meta: Meta,
    pub meta_text: String,
    pub gamestate: Gamestate,
    pub timings: LoadTimings,
}

#[derive(Debug, Clone)]
pub struct LoadOptions {
    pub max_attempts: u32,
    pub retry_delay: Duration,
    /// Wait until size and mtime stop changing for this long before copying.
    pub settle_time: Duration,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self {
            max_attempts: 12,
            retry_delay: Duration::from_millis(500),
            settle_time: Duration::from_millis(300),
        }
    }
}

/// The name of the temp folders saves are copied to, and of the copy in them.
const TEMP_PREFIX: &str = "stellaris-overseer-";
const COPY: &str = "save.sav";

/// Clears away copies an earlier run left behind because it was closed in the middle of
/// reading one. Only folders of ours, a day old, with nothing but the copy in them.
pub fn clear_leftovers(temp: &Path) {
    clear_older(temp, Duration::from_secs(24 * 3600));
}

fn clear_older(temp: &Path, than: Duration) {
    let old = |p: &Path| {
        let age = p.metadata().and_then(|m| m.modified()).ok()?.elapsed().ok();
        age.filter(|a| *a >= than)
    };
    let ours = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().starts_with(TEMP_PREFIX);
    for dir in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let path = dir.path();
        if !ours(&dir) || !path.is_dir() || old(&path).is_none() {
            continue;
        }
        let inside: Vec<_> = (std::fs::read_dir(&path).into_iter().flatten().flatten())
            .map(|e| e.file_name())
            .collect();
        if inside.iter().all(|n| n == COPY) {
            // `remove_dir` only takes an empty folder
            let _ = std::fs::remove_file(path.join(COPY));
            let _ = std::fs::remove_dir(&path);
        }
    }
}

pub fn load_save(path: &Path) -> Result<LoadedSave> {
    load_save_with(path, &LoadOptions::default())
}

pub fn load_save_with(path: &Path, opts: &LoadOptions) -> Result<LoadedSave> {
    let mut last_err = None;
    let mut timings = LoadTimings::default();
    for attempt in 1..=opts.max_attempts.max(1) {
        timings.attempts = attempt;
        match try_load(path, opts, &mut timings) {
            Ok((info, meta_text, gs_bytes)) => {
                let meta = Meta::parse(&meta_text)?;
                let t = Instant::now();
                let gamestate = Gamestate::new(gs_bytes)?;
                timings.index = t.elapsed();
                return Ok(LoadedSave {
                    info,
                    meta,
                    meta_text,
                    gamestate,
                    timings,
                });
            }
            Err(LoadFailure::Fatal(e)) => return Err(e),
            Err(LoadFailure::Retry(e)) => {
                tracing::debug!(attempt, error = %e, "save not ready, retrying");
                last_err = Some(e);
                std::thread::sleep(opts.retry_delay);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| OverseerError::SaveRead {
        path: path.into(),
        message: "unknown error".into(),
    }))
}

enum LoadFailure {
    Retry(OverseerError),
    Fatal(OverseerError),
}

fn read_err(path: &Path, msg: impl Into<String>) -> OverseerError {
    OverseerError::SaveRead {
        path: path.to_path_buf(),
        message: msg.into(),
    }
}

fn try_load(
    path: &Path,
    opts: &LoadOptions,
    timings: &mut LoadTimings,
) -> std::result::Result<(SaveFileInfo, String, Vec<u8>), LoadFailure> {
    let md1 = std::fs::metadata(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            LoadFailure::Fatal(read_err(path, "file does not exist"))
        } else {
            LoadFailure::Retry(read_err(path, e.to_string()))
        }
    })?;
    // Only files touched in the last few seconds can still be mid-write.
    let recently_written = md1
        .modified()
        .ok()
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .is_none_or(|age| age < Duration::from_secs(10));
    if !opts.settle_time.is_zero() && recently_written {
        std::thread::sleep(opts.settle_time);
        let md2 = std::fs::metadata(path)
            .map_err(|e| LoadFailure::Retry(read_err(path, e.to_string())))?;
        if md1.len() != md2.len() || md1.modified().ok() != md2.modified().ok() {
            return Err(LoadFailure::Retry(read_err(
                path,
                "file is still being written",
            )));
        }
    }

    let t = Instant::now();
    let tmp = tempfile::Builder::new()
        .prefix(TEMP_PREFIX)
        .tempdir()
        .map_err(|e| LoadFailure::Fatal(read_err(path, format!("cannot create temp dir: {e}"))))?;
    let copy = tmp.path().join(COPY);
    std::fs::copy(path, &copy)
        .map_err(|e| LoadFailure::Retry(read_err(path, format!("copy failed: {e}"))))?;
    timings.copy = t.elapsed();

    let t = Instant::now();
    let file = std::fs::File::open(&copy)
        .map_err(|e| LoadFailure::Retry(read_err(&copy, e.to_string())))?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| LoadFailure::Retry(read_err(path, format!("not a complete ZIP yet ({e})"))))?;
    let meta = read_entry(&mut zip, "meta").map_err(|e| LoadFailure::Retry(read_err(path, e)))?;
    let gamestate =
        read_entry(&mut zip, "gamestate").map_err(|e| LoadFailure::Retry(read_err(path, e)))?;
    timings.unzip = t.elapsed();
    drop(zip);
    drop(tmp); // removes the temp copy

    if looks_binary(&meta) || looks_binary(&gamestate) {
        return Err(LoadFailure::Fatal(read_err(
            path,
            "this save is in binary (Ironman/compressed) format; only plain-text saves are supported",
        )));
    }
    let meta_text = String::from_utf8(meta)
        .map_err(|_| LoadFailure::Fatal(read_err(path, "meta is not UTF-8 text")))?;
    let info = SaveFileInfo {
        path: path.to_path_buf(),
        modified: md1.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        size: md1.len(),
    };
    Ok((info, meta_text, gamestate))
}

fn read_entry<R: std::io::Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
) -> std::result::Result<Vec<u8>, String> {
    let mut f = zip
        .by_name(name)
        .map_err(|e| format!("missing `{name}` in save archive: {e}"))?;
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut buf)
        .map_err(|e| format!("cannot read `{name}`: {e}"))?;
    Ok(buf)
}

fn looks_binary(data: &[u8]) -> bool {
    let head = &data[..data.len().min(64)];
    head.starts_with(b"SAV") || head.iter().filter(|&&b| b == 0).count() > 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, meta: &str, gs: &str) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts: zip::write::SimpleFileOptions = Default::default();
        w.start_file("meta", opts).unwrap();
        w.write_all(meta.as_bytes()).unwrap();
        w.start_file("gamestate", opts).unwrap();
        w.write_all(gs.as_bytes()).unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn clears_only_its_own_leftovers() {
        let t = tempfile::tempdir().unwrap();
        let dir = |name: &str, files: &[&str]| {
            let d = t.path().join(name);
            std::fs::create_dir(&d).unwrap();
            for f in files {
                std::fs::write(d.join(f), b"x").unwrap();
            }
            d
        };
        let left = dir("stellaris-overseer-abc", &["save.sav"]);
        let empty = dir("stellaris-overseer-def", &[]);
        let other = dir("stellaris-overseer-ghi", &["save.sav", "notes.txt"]);
        let foreign = dir("something-else", &["save.sav"]);
        clear_leftovers(t.path());
        assert!(left.exists(), "may still be in use");
        clear_older(t.path(), Duration::ZERO);
        assert!(!left.exists() && !empty.exists());
        assert!(other.join("notes.txt").exists() && other.join("save.sav").exists());
        assert!(foreign.join("save.sav").exists());
    }

    #[test]
    fn loads_and_never_modifies_original() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.sav");
        make_zip(
            &p,
            "version=\"v4.6.1\"\nname=\"Test\"\ndate=\"2200.01.01\"\n",
            "date=\"2200.01.01\"\nplayer={ { name=\"a\" country=3 } }\n",
        );
        let before = std::fs::read(&p).unwrap();
        let mtime = std::fs::metadata(&p).unwrap().modified().unwrap();
        let s = load_save_with(
            &p,
            &LoadOptions {
                settle_time: Duration::ZERO,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(s.meta.date, "2200.01.01");
        assert_eq!(s.meta.name, "Test");
        assert_eq!(s.gamestate.top_scalar("date"), Some("2200.01.01"));
        assert_eq!(std::fs::read(&p).unwrap(), before);
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), mtime);
    }

    #[test]
    fn truncated_zip_retries_then_fails() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bad.sav");
        std::fs::write(&p, b"PK\x03\x04garbage").unwrap();
        let opts = LoadOptions {
            max_attempts: 2,
            retry_delay: Duration::from_millis(1),
            settle_time: Duration::ZERO,
        };
        let err = load_save_with(&p, &opts).unwrap_err();
        assert!(err.to_string().contains("ZIP"), "{err}");
    }

    #[test]
    fn newest_save_picks_latest() {
        let dir = tempfile::tempdir().unwrap();
        let camp = dir.path().join("camp_1");
        std::fs::create_dir(&camp).unwrap();
        std::fs::write(camp.join("a.sav"), b"x").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(camp.join("b.sav"), b"x").unwrap();
        std::fs::write(camp.join("notes.txt"), b"x").unwrap();
        let n = newest_save(&[dir.path().to_path_buf()]).unwrap();
        assert!(n.path.ends_with("b.sav"));
        assert_eq!(n.display_name(), "camp_1/b.sav");
        assert!(newest_save(&[dir.path().join("missing")]).is_err());
    }
}
