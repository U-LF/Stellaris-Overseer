//! Records the shown campaign's saves in the background, each one once, and
//! answers what its history holds (see `stellaris_history`).
//!
//! It works beside the dashboard, never in its way: it waits while a save is
//! being loaded, and whatever goes wrong here only costs history.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Error, Result};
use serde_json::{json, Value};
use stellaris_history::{capture, Added, FileRef, Store, Story};
use stellaris_save::{load_save, SaveFileInfo};

use super::{fmt_time, App, Bundle};

/// Time left to the rest of the computer after each save, while catching up.
const BREATH: Duration = Duration::from_millis(250);

/// How long until something that went wrong is tried again.
const PAUSE: Duration = Duration::from_secs(60);

/// A save that can't be read is given up on after this many times: it is broken, not busy.
const TRIES: u32 = 3;

/// What went wrong with a save.
enum Fault {
    /// The save itself couldn't be read.
    Save(Error),
    /// The history couldn't be written: a full disk, or a file another program holds.
    /// No save is to blame, so none is given up on.
    File(Error),
}

#[derive(Default)]
struct State {
    /// The save folder these are about.
    folder: Option<PathBuf>,
    /// The folder's histories: one, unless saves of several campaigns share it.
    stores: Vec<Store>,
    /// Files that couldn't be read: how many times, and from when it is worth another try.
    failed: HashMap<FileRef, (u32, Instant)>,
    /// Files that are recorded under another size or time than the one the folder lists
    /// (a link does that).
    done: HashSet<FileRef>,
    /// Files still to be read.
    waiting: usize,
    error: Option<String>,
    /// Why the history can't be written, and until when nothing is read because of it.
    trouble: Option<String>,
    paused: Option<Instant>,
    /// The last story told: for which file and empire, and how long the history was.
    told: Option<((FileRef, u64, u64), Arc<String>)>,
}

impl State {
    fn knows(&self, f: &FileRef) -> bool {
        let tried = self.failed.get(f);
        tried.is_some_and(|(n, next)| *n >= TRIES || Instant::now() < *next)
            || self.done.contains(f)
            || self.stores.iter().any(|s| s.knows(f))
    }

    /// Follows what happened to the files: another window recorded something, or they were deleted.
    fn catch_up(&mut self) {
        for s in &mut self.stores {
            if let Err(e) = s.refresh() {
                tracing::warn!("history {}: {e:#}", s.path().display());
            }
        }
    }

    fn went_wrong(&mut self, file: &SaveFileInfo, fault: Fault) {
        let next = Instant::now() + PAUSE;
        let why = match &fault {
            Fault::Save(e) => {
                let x = self.failed.entry(FileRef::from(file)).or_insert((0, next));
                *x = (x.0 + 1, next);
                format!("{} was not recorded: {e:#}", file.display_name())
            }
            Fault::File(e) => {
                self.paused = Some(next);
                self.trouble = Some(format!("{e:#}"));
                format!("nothing can be recorded right now: {e:#}")
            }
        };
        if self.error.as_ref() != Some(&why) {
            eprintln!("[{}] history: {why}", fmt_time(SystemTime::now()));
        }
        self.error = Some(why);
    }

    /// Turns to the campaign in `folder`.
    fn turn_to(&mut self, dir: &Path, folder: &Path) {
        if self.folder.as_deref() == Some(folder) {
            return;
        }
        *self = State {
            folder: Some(folder.to_path_buf()),
            stores: Store::of_folder(dir, &folder_name(folder)),
            failed: std::mem::take(&mut self.failed),
            done: std::mem::take(&mut self.done),
            trouble: self.trouble.take(),
            paused: self.paused,
            ..Default::default()
        };
    }
}

pub(crate) struct History {
    dir: PathBuf,
    record: bool,
    save_dirs: Vec<PathBuf>,
    state: Mutex<State>,
}

fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The saves in one folder (not in folders inside it), oldest first.
fn saves_in(folder: &Path) -> Vec<SaveFileInfo> {
    let mut v: Vec<SaveFileInfo> = stellaris_save::find_saves(&[folder.to_path_buf()])
        .into_iter()
        .filter(|f| f.path.parent() == Some(folder))
        .collect();
    v.reverse();
    v
}

/// Whether `folder` is `dir` or somewhere in it. Windows doesn't care about case.
fn inside(folder: &Path, dir: &Path) -> bool {
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .map(|c| if cfg!(windows) { c.to_lowercase() } else { c })
            .collect()
    };
    parts(folder).starts_with(&parts(dir))
}

impl History {
    pub fn new(cfg: &stellaris_core::ResolvedConfig) -> History {
        let mut state = State::default();
        // the game's folders are only ever read
        let theirs = cfg.save_dirs.iter().chain(&cfg.game_path);
        let refused = theirs.into_iter().any(|d| inside(&cfg.history_dir, d));
        if refused && cfg.raw.history.record {
            let why = format!(
                "[history] dir is inside the game's own folders ({}). Choose another one",
                cfg.history_dir.display()
            );
            eprintln!("history: {why}");
            state.trouble = Some(why);
        }
        History {
            dir: cfg.history_dir.clone(),
            record: cfg.raw.history.record && !refused,
            save_dirs: cfg.save_dirs.clone(),
            state: Mutex::new(state),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether `folder` is one of your campaigns: a save opened from
    /// somewhere else (a friend's, a bug report's) is not your game.
    fn ours(&self, folder: &Path) -> bool {
        self.save_dirs.iter().any(|d| inside(folder, d))
    }

    /// Whether the campaign in `folder` is recorded.
    fn records(&self, folder: &Path) -> bool {
        self.record && self.ours(folder)
    }

    /// Follows the dashboard: whenever its campaign has a save that isn't
    /// recorded yet, reads it.
    pub fn run(&self, app: &Arc<App>) {
        let interval = Duration::from_millis(app.cfg.raw.watch.poll_interval_ms.max(500));
        let mut caught = 0;
        loop {
            let shown = {
                let s = app.lock();
                s.bundle.clone().filter(|_| s.loading.is_none())
            };
            let next = shown.as_ref().and_then(|b| self.next(b));
            let (Some(b), Some(file)) = (shown, next) else {
                if caught > 1 {
                    eprintln!(
                        "[{}] history: {caught} saves recorded",
                        fmt_time(SystemTime::now())
                    );
                }
                caught = 0;
                std::thread::sleep(interval);
                continue;
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.read(&b, &file)))
                .unwrap_or_else(|_| Err(Fault::Save(anyhow::anyhow!("this save tripped a bug"))));
            match r {
                Ok(Added::New) => caught += 1,
                Ok(_) => {}
                Err(e) => self.lock().went_wrong(&file, e),
            }
            // `b` is dropped first: a replaced dashboard state isn't kept in memory
            drop(b);
            std::thread::sleep(BREATH);
        }
    }

    /// The next save to read: the shown one, then the oldest (the game
    /// overwrites the oldest autosave next).
    fn next(&self, b: &Bundle) -> Option<SaveFileInfo> {
        let folder = b.campaign.as_deref()?;
        if !self.records(folder) {
            return None;
        }
        let mut files = saves_in(folder);
        let mut s = self.lock();
        s.turn_to(&self.dir, folder);
        s.catch_up();
        files.retain(|f| !s.knows(&FileRef::from(f)));
        s.waiting = files.len();
        if s.paused.is_some_and(|until| Instant::now() < until) {
            return None;
        }
        let shown = files.iter().position(|f| f.path == b.save.path);
        (!files.is_empty()).then(|| files.swap_remove(shown.unwrap_or(0)))
    }

    fn read(&self, b: &Bundle, file: &SaveFileInfo) -> Result<Added, Fault> {
        let broken = |e: stellaris_core::OverseerError| Fault::Save(e.into());
        let save = load_save(&file.path).map_err(broken)?;
        // an observer game has no player: keep the empire that is shown
        let players = stellaris_save::extract::list_players(&save.gamestate).map_err(broken)?;
        let also = b
            .player_country
            .or_else(|| players.is_empty().then_some(b.snap.player.country.0));
        let cap = capture(&save, &b.game, also).map_err(Fault::Save)?;
        let home = file.path.parent().unwrap_or(Path::new(""));
        let folder = folder_name(home);
        let id = cap.campaign.clone().unwrap_or_else(|| folder.clone());

        let mut s = self.lock();
        // the file as it was when it was read, not when it was listed
        let read = FileRef::from(&save.info);
        if s.folder.as_deref() != Some(home) {
            // the page turned to another campaign meanwhile: this one is finished on its own
            return Store::open(&self.dir, &id, &folder, &cap.save_name)
                .and_then(|mut x| x.add(&read, cap))
                .map_err(Fault::File);
        }
        let i = match s.stores.iter().position(|x| x.id() == id) {
            Some(i) => i,
            None => {
                let new = Store::open(&self.dir, &id, &folder, &cap.save_name);
                s.stores.push(new.map_err(Fault::File)?);
                s.stores.len() - 1
            }
        };
        let added = s.stores[i].add(&read, cap).map_err(Fault::File)?;
        let listed = FileRef::from(file);
        if !s.stores[i].knows(&listed) {
            s.done.insert(listed);
        }
        s.waiting = s.waiting.saturating_sub(1);
        (s.error, s.trouble, s.paused) = (None, None, None);
        Ok(added)
    }

    /// The recorded history the shown save belongs to.
    fn store<'a>(&self, s: &'a mut State, b: &Bundle) -> Option<&'a Store> {
        let folder = b.campaign.clone().unwrap_or_default();
        if self.ours(&folder) {
            s.turn_to(&self.dir, &folder);
            s.catch_up();
        }
        let file = FileRef::from(&b.save);
        let mine = s.folder.as_deref() == Some(&*folder);
        s.stores
            .iter()
            .filter(|_| mine)
            .max_by_key(|x| (x.has(&file), x.len()))
    }

    /// What is recorded of the shown save's campaign. The dates are those of its
    /// own past: saves of a game that was left when an older save was loaded are
    /// not among them.
    pub fn status(&self, b: &Bundle) -> Value {
        let folder = b.campaign.clone().unwrap_or_default();
        let mut s = self.lock();
        let store = self.store(&mut s, b);
        let mut out = json!({
            "recording": self.records(&folder),
            "switched_off": !self.record,
            "saves": store.map_or(0, Store::len),
            "damaged": store.map_or(0, |x| x.damaged),
            "file": store.map(|x| x.path().display().to_string()),
            "dates": store.map(|x| x.dates(&x.line(Some(&FileRef::from(&b.save))))),
        });
        if s.folder.as_deref() == Some(&*folder) {
            out["waiting"] = json!(s.waiting);
            out["error"] = json!(s.error);
        }
        out
    }

    /// Changes whenever something was recorded, so an open History page knows.
    pub fn pulse(&self) -> Value {
        let s = self.lock();
        json!({
            "at": s.stores.iter().map(Store::size).sum::<u64>(),
            "waiting": s.waiting,
            "trouble": s.trouble,
        })
    }

    /// The History page's data: [`stellaris_history::story`] from the shown
    /// empire's side, the shapes to draw its map with, and what it is made from.
    /// A save that isn't recorded tells its own story from the log it carries.
    pub fn story(&self, b: &Bundle) -> Result<Arc<String>> {
        let me = b.snap.player.country.0;
        let file = FileRef::from(&b.save);
        let mut s = self.lock();
        let store = self.store(&mut s, b).filter(|x| x.has(&file));
        let key = (file.clone(), me, store.map_or(0, Store::size));
        if let Some((_, v)) = s.told.as_ref().filter(|(k, _)| *k == key) {
            return Ok(v.clone());
        }
        let store = self.store(&mut s, b).filter(|x| x.has(&file));
        let kept = store.map(|x| x.reading(&file));
        // reading takes a while: nobody waits for the lock meanwhile
        drop(s);
        let points = kept.as_ref().map(|k| k.points()).unwrap_or_default();
        let (mut mine, mut recorded) = (true, false);
        let story = match (kept, points.last()) {
            (Some(k), Some(last)) => {
                let events: Vec<_> = k.events.iter().collect();
                let mut story = stellaris_history::story(me, &points, &events);
                mine = last.own.contains_key(&me);
                recorded = true;
                if !mine {
                    seen_today(b, &mut story);
                }
                story
            }
            // not recorded, or the file is gone
            _ => {
                let save = load_save(&b.save.path)?;
                let cap = capture(&save, &b.game, Some(me))?;
                let events: Vec<_> = cap.logs.values().flatten().collect();
                stellaris_history::story(me, std::slice::from_ref(&cap.point), &events)
            }
        };
        let mut v = told(b, me, &story);
        v["own_intel"] = json!(mine);
        v["recorded"] = json!(recorded);
        v["recording"] = json!(self.records(b.campaign.as_deref().unwrap_or(Path::new(""))));
        v["switched_off"] = json!(!self.record);
        let v = Arc::new(v.to_string());
        let mut s = self.lock();
        s.told = Some((key, v.clone()));
        Ok(v)
    }
}

/// The history keeps whom the people playing had met, and their intel. For any other
/// empire you look through, the shown save says it, for its own date only.
fn seen_today(b: &Bundle, story: &mut Story) {
    let dates = story.dates.len();
    for e in &b.snap.diplomacy.empires {
        let met = (e.player_view.as_ref()).is_some_and(|v| v.contact || v.communications);
        let Some(l) = story.empires.get_mut(&e.header.country.0).filter(|_| met) else {
            continue;
        };
        l.met = true;
        l.intel = vec![None; dates];
        if let Some(now) = l.intel.last_mut() {
            *now = e.intel;
        }
    }
}

/// A story as the page reads it: with colours, and the shapes for its map.
fn told(b: &Bundle, me: u64, story: &Story) -> Value {
    let held: Vec<BTreeMap<u64, u64>> = (0..story.dates.len())
        .map(|i| {
            let owner = |l: &Vec<(usize, Option<u64>)>| {
                l.iter()
                    .rev()
                    .find(|(from, _)| *from <= i)
                    .and_then(|x| x.1)
            };
            story
                .systems
                .iter()
                .filter_map(|(s, l)| Some((*s, owner(l)?)))
                .collect()
        })
        .collect();
    let shapes = stellaris_map::shapes(&b.stars, &held);
    let mut v = json!(story);
    v["me"] = json!(me);
    v["shown"] = json!(b.snap.save.date);
    v["stars"] = b
        .stars
        .iter()
        .map(|s| {
            let r = |v: f64| (v * 10.0).round() / 10.0;
            (
                s.id.to_string(),
                json!([s.name, r(s.x), r(s.y), shapes.cells.get(&s.id)]),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    v["gaps"] = json!(shapes.gaps);
    for (id, l) in &story.empires {
        let mut c = l
            .colors
            .iter()
            .filter_map(|n| stellaris_map::rgb_of(&b.game, n));
        let e = &mut v["empires"][id.to_string()];
        e["color"] = json!(c.next().unwrap_or([90, 80, 72]));
        e["color2"] = json!(c.next());
        e["here"] = json!(l.colonies.last().is_some_and(Option::is_some));
        if let Some(o) = e.as_object_mut() {
            o.remove("colors");
        }
    }
    v
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
