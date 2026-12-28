//! Local web UI: a small HTTP server on 127.0.0.1 that shows the status export
//! and the tech tree for the newest save, and reloads when a new save appears.
//! Read-only like the rest of the tool: it reads saves (through a temp copy)
//! and game files, nothing else.
//!
//! The page ("State Wire") is plain HTML, CSS and JavaScript in `assets/`,
//! built into the binary. Game art (icons, planet pictures, the flag) is read
//! from the game install on request and sent as PNG (see `stellaris_gamedata::art`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{bail, Context as _, Result};
use serde_json::{json, Value};
use stellaris_core::ResolvedConfig;
use stellaris_export::{ExportConfig, Format};
use stellaris_gamedata::{art, GameData};
use stellaris_save::extract::EmpireFlag;
use stellaris_save::{find_saves, load_save, newest_save, SaveFileInfo, Snapshot};
use stellaris_techtree::TechTree;

mod history;
mod updates;
use history::History;
use updates::Updates;

/// Set on the new process by an update: the pinned save and the chosen empire to pick up.
const RESUME_ENV: &str = "STELLARIS_OVERSEER_RESUME";

const INDEX: &str = include_str!("../assets/index.html");

/// The page's other files, served under `/assets/`.
const ASSETS: &[(&str, &str, &str)] = &[
    (
        "wire.css",
        "text/css; charset=utf-8",
        include_str!("../assets/wire.css"),
    ),
    (
        "overseer.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/overseer.js"),
    ),
    (
        "techtree.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/techtree.js"),
    ),
    (
        "core.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/core.js"),
    ),
    (
        "control.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/control.js"),
    ),
    (
        "edition.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/edition.js"),
    ),
    (
        "views.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/views.js"),
    ),
    (
        "tree.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/tree.js"),
    ),
    (
        "world.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/world.js"),
    ),
    (
        "map.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/map.js"),
    ),
    (
        "map.css",
        "text/css; charset=utf-8",
        include_str!("../assets/map.css"),
    ),
    (
        "science.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/science.js"),
    ),
    (
        "science.css",
        "text/css; charset=utf-8",
        include_str!("../assets/science.css"),
    ),
    (
        "empires.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/empires.js"),
    ),
    (
        "brief.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/brief.js"),
    ),
    (
        "people.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/people.js"),
    ),
    (
        "people.css",
        "text/css; charset=utf-8",
        include_str!("../assets/people.css"),
    ),
    (
        "pace.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/pace.js"),
    ),
    (
        "pace.css",
        "text/css; charset=utf-8",
        include_str!("../assets/pace.css"),
    ),
    (
        "history.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/history.js"),
    ),
    (
        "stage.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/stage.js"),
    ),
    (
        "history.css",
        "text/css; charset=utf-8",
        include_str!("../assets/history.css"),
    ),
];

/// Export sections the copy dialog offers.
pub const SECTIONS: [&str; 8] = [
    "economy",
    "megastructures",
    "research",
    "planets",
    "colonization",
    "fleets",
    "starbases",
    "empires",
];

pub struct Options {
    pub port: u16,
    pub open_browser: bool,
    /// Show this save instead of following the newest one.
    pub pinned: Option<PathBuf>,
}

/// Everything shown for one save, prepared once per load.
struct Bundle {
    snap: Snapshot,
    game: GameData,
    export_cfg: ExportConfig,
    state_json: String,
    tree_html: String,
    /// The tech tree as JSON, for the page's tree view.
    tree_json: String,
    /// The galaxy map's data (or `{"error": …}`), for the map view: as the save knows the
    /// galaxy, as the shown empire's intel shows it, and with other empires unmet (the
    /// three settings of "Other empires").
    map_json: [String; 3],
    /// Every star, for the history's map.
    stars: Vec<stellaris_map::Star>,
    /// The empire flag (256 px) and its emblem alone, as PNG.
    flag_png: Option<Vec<u8>>,
    emblem_png: Option<Vec<u8>>,
    /// The flag's background alone, widened into a banner (3:1), for the overview.
    banner_png: Option<Vec<u8>>,
    /// Goes into art URLs, so a different game version gets fresh images.
    art_version: String,
    /// The same for the empires' flags: they differ from campaign to campaign.
    flags_version: String,
    /// The shown save's file.
    save: SaveFileInfo,
    /// `player_country` from the config.
    player_country: Option<u64>,
    /// The folder of the shown save: an empire choice holds for that campaign only.
    campaign: Option<PathBuf>,
    /// The empire chosen on the page couldn't be shown (the save's player is shown instead).
    choice_failed: bool,
}

#[derive(Default)]
struct Shared {
    bundle: Option<Arc<Bundle>>,
    gen: u64,
    loading: Option<String>,
    error: Option<String>,
    pinned: Option<PathBuf>,
    /// The empire chosen on the page, for the campaign (save folder) it was chosen in.
    /// Unset: the save's own player (or `player_country` from the config).
    empire: Option<(PathBuf, u64)>,
    wake: bool,
}

struct App {
    cfg: ResolvedConfig,
    shared: Mutex<Shared>,
    cv: Condvar,
    /// Rendered art by URL path and version.
    art: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    updates: Arc<Updates>,
    history: History,
    /// The listener, so an update can stop it and hand the port to the new version.
    server: Mutex<Option<Arc<tiny_http::Server>>>,
    restart: AtomicBool,
}

impl App {
    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn wake(&self) {
        self.lock().wake = true;
        self.cv.notify_all();
    }
    /// After an update: stop taking requests, so `serve` can start the new version.
    fn request_restart(&self) {
        self.restart.store(true, Ordering::SeqCst);
        if let Some(s) = self
            .server
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            s.unblock();
        }
    }
    fn restarter(self: &Arc<Self>) -> Arc<dyn Fn() + Send + Sync> {
        let app = self.clone();
        Arc::new(move || app.request_restart())
    }
}

fn fmt_time(t: SystemTime) -> String {
    let local: chrono::DateTime<chrono::Local> = t.into();
    local.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn mtime(p: Option<&Path>) -> Option<SystemTime> {
    p.and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok())
}

fn file_info(p: &Path) -> Result<SaveFileInfo> {
    let md = std::fs::metadata(p).with_context(|| format!("cannot open {}", p.display()))?;
    Ok(SaveFileInfo {
        path: p.to_path_buf(),
        modified: md.modified()?,
        size: md.len(),
    })
}

/// Starts the server and blocks. Binds to 127.0.0.1 only.
pub fn serve(cfg: ResolvedConfig, opts: Options) -> Result<()> {
    cfg.require_game_path()?;
    // started by an update: wait for the old version's port and pick up where it was
    let restarted = std::env::var_os(stellaris_update::RESTARTED_ENV).is_some();
    let resume: Value = std::env::var(RESUME_ENV)
        .ok()
        .filter(|_| restarted)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let (server, port) = bind(opts.port, restarted)?;
    let server = Arc::new(server);
    let url = format!("http://127.0.0.1:{port}/");
    let pinned = resume
        .get("pinned")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or(opts.pinned);
    let empire = resume
        .get("empire")
        .and_then(|e| Some((PathBuf::from(e.get(0)?.as_str()?), e.get(1)?.as_u64()?)));
    stellaris_save::loader::clear_leftovers(&std::env::temp_dir());
    let app = Arc::new(App {
        updates: Arc::new(Updates::new(!cfg.raw.updates.check)),
        history: History::new(&cfg),
        cfg,
        shared: Mutex::new(Shared {
            pinned,
            empire,
            ..Default::default()
        }),
        cv: Condvar::new(),
        art: Mutex::new(HashMap::new()),
        server: Mutex::new(Some(server.clone())),
        restart: AtomicBool::new(false),
    });
    {
        let app = app.clone();
        std::thread::Builder::new()
            .name("save-loader".into())
            .spawn(move || loader(app))
            .context("starting the save loader")?;
    }
    {
        let app = app.clone();
        std::thread::Builder::new()
            .name("history".into())
            .spawn(move || app.history.run(&app))
            .context("starting the history recorder")?;
    }
    {
        let up = app.updates.clone();
        let restart = app.restarter();
        std::thread::Builder::new()
            .name("updates".into())
            .spawn(move || up.run(restart))
            .context("starting the update check")?;
    }
    eprintln!("Stellaris Overseer dashboard: {url}");
    eprintln!("Keep this window open while you use it. Close it or press Ctrl+C to stop.");
    if port != opts.port {
        eprintln!("note: port {} was busy, using {port}", opts.port);
    }
    if let Ok(from) = std::env::var(stellaris_update::RESTARTED_ENV) {
        eprintln!(
            "Updated from version {from} to {}.",
            stellaris_update::VERSION
        );
    } else if opts.open_browser {
        if let Err(e) = open_in_browser(&url) {
            eprintln!("could not open the browser ({e}); open {url} yourself");
        }
    }
    let nudge = nudger(port);
    for req in server.incoming_requests() {
        let _ = nudge.send(());
        let app = app.clone();
        std::thread::spawn(move || {
            if let Err(e) = handle(&app, req, port) {
                tracing::warn!("request failed: {e:#}");
            }
        });
    }
    drop(nudge);
    if !app.restart.load(Ordering::SeqCst) {
        return Ok(());
    }
    // An update put the new version in place: free the port, then start it (on macOS
    // and Linux it replaces this process, keeping the terminal window).
    app.server.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(server);
    let deadline = Instant::now() + Duration::from_secs(5);
    while std::net::TcpListener::bind(("127.0.0.1", port)).is_err() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    let resume = {
        let s = app.lock();
        json!({
            "pinned": s.pinned.as_ref().map(|p| p.display().to_string()),
            "empire": s.empire.as_ref().map(|(dir, c)| json!([dir.display().to_string(), c])),
        })
    };
    eprintln!("Starting the new version...");
    app.updates
        .start_new(&[(RESUME_ENV, resume.to_string())])
        .context("the new version is in place but didn't start; start Stellaris Overseer again")
}

/// Opens a page (a URL or a file) in the user's browser.
///
/// On Linux `xdg-open` can stay for as long as the browser it starts, and the browser
/// is then part of this program's terminal: so it isn't waited for, or no page would
/// be answered until the browser closes, and it gets a session of its own, or Ctrl+C
/// here would close it too.
pub fn open_in_browser(page: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    if cfg!(target_os = "linux") {
        open::that_detached(page)
    } else {
        open::that(page)
    }
}

/// Frees connections that tiny_http left waiting. Send to it for every request.
///
/// tiny_http gives a new connection to a pool thread it believes is idle, but still counts a
/// thread as idle until it has woken up. Of the handful a browser opens at the same moment, one
/// can end up queued behind connections that stay open for minutes, and the script it asked
/// for never arrives. A thread takes queued connections once it is done with its own, and with
/// no idle thread left a new connection starts one: so shortly after each burst of requests,
/// open one and close it again.
fn nudger(port: u16) -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            std::thread::sleep(Duration::from_millis(100));
            while rx.try_recv().is_ok() {}
            let _ = std::net::TcpStream::connect(("127.0.0.1", port));
        }
    });
    tx
}

/// Listens on `port`, or the next free one. After an update the old version is still
/// letting go of `port`, so `patient` waits for it rather than moving the page.
fn bind(port: u16, patient: bool) -> Result<(tiny_http::Server, u16)> {
    if patient {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if let Ok(s) = tiny_http::Server::http(("127.0.0.1", port)) {
                return Ok((s, port));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let mut last = String::new();
    for p in port..port.saturating_add(10) {
        match tiny_http::Server::http(("127.0.0.1", p)) {
            Ok(s) => return Ok((s, p)),
            Err(e) => last = e.to_string(),
        }
    }
    bail!(
        "could not listen on 127.0.0.1 ports {port}-{}: {last}",
        port.saturating_add(9)
    )
}

/// Background thread: follows the newest (or pinned) save and rebuilds the
/// bundle when the save or export.toml changes.
fn loader(app: Arc<App>) {
    let interval = Duration::from_millis(app.cfg.raw.watch.poll_interval_ms.max(500));
    type Sig = (PathBuf, SystemTime, u64, Option<SystemTime>, Option<u64>);
    let mut last_sig: Option<Sig> = None;
    loop {
        let (pinned, empire, force) = {
            let mut s = app.lock();
            (
                s.pinned.clone(),
                s.empire.clone(),
                std::mem::take(&mut s.wake),
            )
        };
        let target = match &pinned {
            Some(p) => file_info(p),
            None => newest_save(&app.cfg.save_dirs).map_err(anyhow::Error::from),
        };
        match target {
            Ok(info) => {
                let country = empire
                    .as_ref()
                    .filter(|(dir, _)| info.path.parent() == Some(dir.as_path()))
                    .map(|(_, c)| *c);
                let mut sig = (
                    info.path.clone(),
                    info.modified,
                    info.size,
                    mtime(app.cfg.export_config.as_deref()),
                    country,
                );
                if force || last_sig.as_ref() != Some(&sig) {
                    app.lock().loading = Some(info.display_name());
                    let started = Instant::now();
                    // a save that trips a bug says so on the page; the watcher lives on
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        build(&app.cfg, &info, country)
                    }))
                    .unwrap_or_else(|_| {
                        Err(anyhow::anyhow!(
                            "this save could not be worked through (a bug)"
                        ))
                    });
                    let mut s = app.lock();
                    s.loading = None;
                    match result {
                        Ok(mut b) => {
                            // a choice that can't be shown is dropped, so it isn't tried (and
                            // warned about) again with every new save
                            if b.choice_failed {
                                s.empire = None;
                                sig.4 = None;
                            }
                            s.gen += 1;
                            b.state_json = finish_state(&b.state_json, s.gen, started.elapsed());
                            s.bundle = Some(Arc::new(b));
                            s.error = None;
                            eprintln!(
                                "[{}] loaded {} in {} ms",
                                fmt_time(SystemTime::now()),
                                info.display_name(),
                                started.elapsed().as_millis()
                            );
                        }
                        Err(e) => {
                            eprintln!(
                                "[{}] could not load {}: {e:#}",
                                fmt_time(SystemTime::now()),
                                info.display_name()
                            );
                            s.error =
                                Some(format!("Could not load {}: {e:#}", info.display_name()));
                        }
                    }
                    last_sig = Some(sig);
                }
            }
            Err(e) => {
                let mut s = app.lock();
                s.error = Some(format!("{e:#}"));
            }
        }
        let s = app.lock();
        let _ = app.cv.wait_timeout_while(s, interval, |s| !s.wake);
    }
}

/// `country`: the empire chosen on the page, shown instead of the save's player.
/// If it can't be shown (gone from this save, say), the save's player is shown
/// and `viewing.note` says why.
fn build(cfg: &ResolvedConfig, info: &SaveFileInfo, country: Option<u64>) -> Result<Bundle> {
    let save = load_save(&info.path).with_context(|| format!("loading {}", info.path.display()))?;
    let players = stellaris_save::extract::list_players(&save.gamestate)?;
    let (snap, note) = match country {
        Some(c) => match stellaris_save::snapshot(&save, Some(c)) {
            Ok(s) => (s, None),
            Err(e) => (
                stellaris_save::snapshot(&save, cfg.raw.player_country)?,
                Some(format!("Could not show that empire from this save ({e})")),
            ),
        },
        None => (
            stellaris_save::snapshot(&save, cfg.raw.player_country)?,
            None,
        ),
    };
    // whose empire the save shows when nothing is chosen on the page
    let default_country = cfg
        .raw
        .player_country
        .or_else(|| players.first().map(|p| p.country.0));
    let mut game = stellaris_gamedata::cache::load_cached(
        cfg.require_game_path()?,
        &cfg.cache_dir,
        Some(&save.meta.version),
    )?;
    stellaris_gamedata::mods::add_text(&mut game.loc, &cfg.mod_dirs(), &save.meta.mods);
    let export_cfg = ExportConfig::load_or_default(cfg.export_config.as_deref())?;

    // The views always get every section; copying follows export.toml.
    let overview = stellaris_export::build(&snap, &game, &ExportConfig::default());
    // the galaxy map is built beside the tech tree; if it fails the rest still loads
    let (tree, (map_json, stars)) = std::thread::scope(|sc| {
        let map = sc.spawn(|| map_json(&save, &snap, &overview, &game));
        let tree = stellaris_techtree::analyse(Some(&snap), &game, &cfg.raw.dlc);
        let map = map.join().unwrap_or_else(|_| {
            let err = json!({ "error": "The map could not be built from this save" }).to_string();
            ([err.clone(), err.clone(), err], Vec::new())
        });
        (tree, map)
    });
    let tree_html = stellaris_techtree::html::render(&tree);
    let tree_json = serde_json::to_string(&tree).context("tech tree as JSON")?;

    let art_version: String = format!(
        "{}-{}-r{}",
        game.installed_version.as_deref().unwrap_or("x"),
        env!("CARGO_PKG_VERSION"),
        art::ART_REV
    )
    .chars()
    .map(|c| {
        if c.is_ascii_alphanumeric() || c == '.' {
            c
        } else {
            '_'
        }
    })
    .collect();
    let flags_version = {
        use std::hash::{Hash as _, Hasher as _};
        let mut h = std::hash::DefaultHasher::new();
        for e in &snap.diplomacy.empires {
            (e.header.country.0, format!("{:?}", e.header.flag)).hash(&mut h);
        }
        format!("{art_version}-{:x}", h.finish())
    };
    let report_json = serde_json::to_value(&overview).context("report as JSON")?;
    let index = art_index(&game, &report_json);
    let (flag_png, emblem_png, banner_png, flag_colors) =
        flag_art(&game, snap.empire.flag.as_ref());

    let state = json!({
        "save": {
            "name": info.display_name(),
            "path": info.path.display().to_string(),
            "modified": fmt_time(info.modified),
            "size": info.size,
        },
        "loaded_at": fmt_time(SystemTime::now()),
        // human players in the save ("unknown" is the name single player records)
        "players": players
            .iter()
            .map(|p| json!({
                "name": p.name.as_deref().filter(|n| !n.is_empty() && *n != "unknown"),
                "country": p.country.0,
            }))
            .collect::<Vec<_>>(),
        // the empire this data is for, and whether the page chose it
        "viewing": {
            "country": snap.player.country.0,
            "default": default_country,
            "chosen": country.is_some() && note.is_none(),
            "note": note,
        },
        "report": report_json,
        "sections": SECTIONS,
        "next": next_summary(&tree),
        // the Research page's comparison with every regular empire, and the
        // Military page's war chest (beside the report: the brief doesn't use them)
        "pace": stellaris_techtree::pace::pace(&snap, &game),
        "war_chest": stellaris_export::warchest::war_chest(&snap, &game),
        "export_toml": cfg.export_config.as_ref().map(|p| p.display().to_string()),
        "art": {
            "v": art_version,
            "fv": flags_version,
            "index": index,
            "flag": flag_png.is_some(),
            "emblem": emblem_png.is_some(),
            "banner": banner_png.is_some(),
            "flag_colors": flag_colors,
        },
    });
    Ok(Bundle {
        snap,
        game,
        export_cfg,
        state_json: state.to_string(),
        tree_html,
        tree_json,
        map_json,
        stars,
        flag_png,
        emblem_png,
        banner_png,
        art_version,
        flags_version,
        save: info.clone(),
        player_country: cfg.raw.player_country,
        campaign: info.path.parent().map(Path::to_path_buf),
        choice_failed: country.is_some() && note.is_some(),
    })
}

/// The galaxy map's data as JSON, from the shown empire's side, for each setting of
/// "Other empires": everything, your intel, none met. And where every star is.
fn map_json(
    save: &stellaris_save::LoadedSave,
    snap: &Snapshot,
    report: &stellaris_export::Report,
    game: &GameData,
) -> ([String; 3], Vec<stellaris_map::Star>) {
    use stellaris_map::fog::View;
    match stellaris_save::extract::galaxy::galaxy(save, snap.player.country.0) {
        Ok(g) => {
            let stars = stellaris_map::stars(&g, game);
            // the three settings side by side: none needs another's result
            let views = std::thread::scope(|sc| {
                [View::All, View::Intel, View::Hidden]
                    .map(|v| {
                        let g = &g;
                        let job =
                            sc.spawn(move || stellaris_map::view_json(v, g, snap, report, game));
                        (v, job)
                    })
                    .map(|(v, job)| {
                        job.join()
                            .map_err(|_| "it failed partway".to_string())
                            .and_then(|r| r.map_err(|e| e.to_string()))
                            .unwrap_or_else(|e| {
                                tracing::warn!("galaxy map ({}): {e}", v.key());
                                json!({ "error": format!("The map could not be built from this save: {e}") })
                                    .to_string()
                            })
                    })
            });
            (views, stars)
        }
        Err(e) => {
            tracing::warn!("galaxy map: {e:#}");
            let err =
                json!({ "error": format!("The galaxy could not be read from this save: {e}") })
                    .to_string();
            ([err.clone(), err.clone(), err], Vec::new())
        }
    }
}

/// The art keys the report mentions, by kind (the page only asks for these).
fn art_keys(r: &Value) -> BTreeMap<&'static str, BTreeSet<String>> {
    let mut k: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    let key = |v: &Value| v.get("key").and_then(Value::as_str).map(String::from);
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut add = |cat: &'static str, v: Option<String>| {
        if let Some(v) = v {
            k.entry(cat).or_default().insert(v);
        }
    };
    let h = &r["header"];
    for x in arr(&h["ethics"]) {
        add("ethics", key(&x));
    }
    for x in arr(&h["civics"]) {
        add("civics", key(&x));
    }
    add("authority", key(&h["authority"]));
    add("origin", key(&h["origin"]));
    let e = &r["economy"];
    for x in arr(&e["resources"]) {
        add("resources", key(&x));
    }
    for part in ["owned", "building"] {
        for m in arr(&e["megastructures"][part]) {
            add("megastructures", key(&m["kind"]));
            if let Some(u) = m["base_upkeep"].as_object() {
                for r in u.keys() {
                    add("resources", Some(r.clone()));
                }
            }
        }
    }
    for p in arr(&r["planets"]) {
        add("planets", key(&p["class"]));
        add("planet_scenes", key(&p["class"]));
        for x in arr(&p["production"]) {
            add("resources", key(&x));
        }
        for j in arr(&p["jobs"]) {
            add("jobs", key(&j["job"]));
        }
        for b in arr(&p["buildings"]) {
            add("buildings", key(&b));
        }
        for d in arr(&p["districts"]) {
            add("districts", key(&d["district"]));
            for z in arr(&d["zones"]) {
                add("zones", key(&z["zone"]));
                for b in arr(&z["buildings"]) {
                    add("buildings", key(&b));
                }
            }
        }
    }
    // new worlds: every planet class shown, today's and after terraforming
    let c = &r["colonization"];
    for t in arr(&c["targets"]) {
        add("globes", key(&t["class"]));
    }
    for t in arr(&c["terraform"]) {
        add("globes", key(&t["class"]));
        for o in arr(&t["options"]) {
            add("globes", key(&o["to"]));
            for k in o["cost"]
                .as_object()
                .map(|m| m.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
            {
                add("resources", Some(k));
            }
        }
    }
    for b in arr(&c["best"]) {
        add("globes", key(&b["class"]));
        add("globes", key(&b["from_class"]));
    }
    for s in arr(&c["seen"]) {
        add("globes", key(&s["class"]));
    }
    add("globes", key(&c["species"]["ideal_class"]));
    // megastructures: yours, and the picture of each type you could build
    let m = &r["megastructures"];
    let res_of = |v: &Value| {
        v.as_object()
            .map(|m| m.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let mut res_keys = Vec::new();
    for o in arr(&m["owned"]) {
        add("megastructures", key(&o["kind"]));
        for f in ["upkeep", "produces", "deposit_output"] {
            res_keys.extend(res_of(&o[f]));
        }
        res_keys.extend(res_of(&o["next"]["cost"]));
    }
    for f in arr(&m["catalog"]) {
        add("megastructures", f["icon_key"].as_str().map(String::from));
        for g in ["cost", "upkeep", "produces"] {
            res_keys.extend(res_of(&f[g]));
        }
    }
    res_keys.extend(res_of(&m["recorded_upkeep"]));
    for k in res_keys {
        add("resources", Some(k));
    }
    // empires: ethics, planet classes and resources on each card
    let em = &r["empires"];
    let mut cards = vec![em["you"].clone()];
    for g in arr(&em["groups"]) {
        cards.extend(arr(&g["empires"]));
    }
    for c in &cards {
        for x in arr(&c["ethics"]) {
            add("ethics", key(&x));
        }
        add("authority", key(&c["authority"]));
        for x in arr(&c["classes"]) {
            add("globes", key(&x));
        }
        for x in arr(&c["top_colonies"]) {
            add("globes", key(&x["class"]));
        }
        for x in arr(&c["stock"]).iter().chain(arr(&c["net"]).iter()) {
            add("resources", key(x));
        }
        for sp in arr(&c["species"]) {
            add("traits", key(&sp["preference"]));
            for t in arr(&sp["traits"]) {
                add("traits", key(&t));
            }
            for h in arr(&sp["hab"]) {
                add("globes", key(&h["class"]));
            }
        }
    }
    let t = &r["traditions"];
    for tree in arr(&t["trees"]) {
        add("traditions", key(&tree["category"]));
        for p in arr(&tree["picks"]) {
            add("traditions", key(&p));
        }
    }
    for p in arr(&t["other_picks"]) {
        add("traditions", key(&p));
    }
    for p in arr(&t["ascension_perks"]) {
        add("perks", key(&p));
    }
    for s in arr(&r["starbases"]["starbases"]) {
        for m in arr(&s["modules"]) {
            add("starbase_modules", key(&m));
        }
        for b in arr(&s["buildings"]) {
            add("starbase_buildings", key(&b));
        }
    }
    k
}

/// Kind → the keys that have art in the game files (UI glyphs always listed).
fn art_index(game: &GameData, report: &Value) -> Value {
    let mut keys = art_keys(report);
    keys.entry("ui").or_default().extend(
        [
            "species",
            "planets",
            "fleets",
            "traditions",
            "housing",
            "amenities",
        ]
        .map(String::from),
    );
    let out: serde_json::Map<String, Value> = keys
        .into_iter()
        .map(|(cat, ks)| {
            let found: Vec<String> = ks
                .into_iter()
                .filter(|k| art::source(&game.game_path, &game.sprites, cat, k).is_some())
                .collect();
            (cat.to_string(), json!(found))
        })
        .collect();
    Value::Object(out)
}

fn id_key(v: &str, cat: &str, key: &str) -> String {
    format!("{v}|{cat}|{key}")
}

/// A flag as PNG at the given size.
fn flag_png(game: &GameData, f: &EmpireFlag, size: u32) -> Option<Vec<u8>> {
    let layer = |l: &Option<stellaris_save::extract::FlagLayer>| {
        l.as_ref()
            .and_then(|l| art::flag_layer(&game.game_path, &l.category, &l.file))
    };
    let colors: Vec<Option<[u8; 3]>> = f
        .colors
        .iter()
        .map(|c| game.flag_colors.get(c).copied())
        .collect();
    art::compose_flag(
        layer(&f.background).as_ref(),
        layer(&f.emblem).as_ref(),
        &colors,
        size,
    )
    .and_then(|i| art::encode_png(&i))
}

/// The flag as PNG, the emblem alone (enlarged for big display), the background
/// widened into a banner, and the flag colours.
#[allow(clippy::type_complexity)]
fn flag_art(
    game: &GameData,
    flag: Option<&EmpireFlag>,
) -> (Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>, Value) {
    let Some(f) = flag else {
        return (None, None, None, json!([]));
    };
    let layer = |l: &Option<stellaris_save::extract::FlagLayer>| {
        l.as_ref()
            .and_then(|l| art::flag_layer(&game.game_path, &l.category, &l.file))
    };
    let (bg, em) = (layer(&f.background), layer(&f.emblem));
    let colors: Vec<Option<[u8; 3]>> = f
        .colors
        .iter()
        .map(|c| game.flag_colors.get(c).copied())
        .collect();
    let flag =
        art::compose_flag(bg.as_ref(), em.as_ref(), &colors, 256).and_then(|i| art::encode_png(&i));
    let banner = bg.as_ref().and_then(|b| {
        let field = art::compose_flag(Some(b), None, &colors, 256)?;
        art::encode_png(&art::widen(&field, 768, 256))
    });
    let emblem = em.and_then(|e| art::encode_png(&art::enlarge(e, art::min_side("emblem"))));
    (flag, emblem, banner, json!(colors))
}

/// Adds the generation and load time to the prepared state JSON.
fn finish_state(state: &str, gen: u64, took: Duration) -> String {
    let mut v: Value = serde_json::from_str(state).expect("own JSON");
    v["gen"] = json!(gen);
    v["load_ms"] = json!(took.as_millis() as u64);
    v.to_string()
}

/// Research view data: what's being researched, options, what opens up.
fn next_summary(t: &TechTree) -> Value {
    let brief = |k: &str| {
        t.get(k).map(|x| {
            json!({
                "key": x.key, "name": x.name, "tier": x.tier, "weight": x.weight, "cost": x.cost,
                "rare": x.is_rare, "dangerous": x.is_dangerous, "progress": x.progress, "stored": x.stored_points,
                "state": x.state,
            })
        })
    };
    let name = |k: &str| {
        t.get(k)
            .map(|x| x.name.clone())
            .unwrap_or_else(|| k.to_string())
    };
    let areas: Vec<Value> = t
        .areas
        .iter()
        .map(|a| {
            json!({
                "area": a.area,
                "name": a.name,
                "auto_research": a.auto_research,
                "researching": a.researching.as_deref().and_then(brief),
                "queued": a.queued.iter().filter_map(|k| brief(k)).collect::<Vec<_>>(),
                "options": a.options.iter().filter(|k| a.researching.as_ref() != Some(*k)).filter_map(|k| brief(k)).collect::<Vec<_>>(),
                "could": a.could_be_offered.iter().take(8).filter_map(|k| brief(k)).collect::<Vec<_>>(),
                "could_total": a.could_be_offered.len(),
                "one_step": a.one_step_away.iter().map(|(x, via)| json!({"key": x, "name": name(x), "via": name(via)})).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "counts": t.counts, "areas": areas, "notes": t.notes })
}

// ---------------------------------------------------------------- HTTP

fn header(name: &str, value: &str) -> tiny_http::Header {
    tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid header")
}

fn send(req: tiny_http::Request, status: u16, ctype: &str, body: impl Into<Vec<u8>>) -> Result<()> {
    let mut r = tiny_http::Response::from_data(body.into())
        .with_status_code(status)
        .with_header(header("Content-Type", ctype))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Referrer-Policy", "no-referrer"));
    if ctype.starts_with("text/html") {
        r = r.with_header(header(
            "Content-Security-Policy",
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'self'; form-action 'none'",
        ));
    }
    req.respond(r).context("sending response")
}

/// An image whose URL carries a version (`?v=`), so the browser may keep it.
fn send_image(req: tiny_http::Request, png: &[u8], keep: bool) -> Result<()> {
    let r = tiny_http::Response::from_data(png.to_vec())
        .with_status_code(200)
        .with_header(header("Content-Type", "image/png"))
        .with_header(header(
            "Cache-Control",
            if keep { "max-age=86400" } else { "no-store" },
        ))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Referrer-Policy", "no-referrer"));
    req.respond(r).context("sending response")
}

/// Game art for `/gfx/<kind>/<key>.png` (`tech` for tech icons), rendered once.
fn game_art(app: &App, b: &Bundle, cat: &str, key: &str) -> Option<Arc<Vec<u8>>> {
    if !art::safe_name(key) {
        return None;
    }
    let version = match cat {
        "flags" => &b.flags_version,
        _ => &b.art_version,
    };
    let id = id_key(version, cat, key);
    if let Some(png) = app.art.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        return Some(png.clone());
    }
    let game = &b.game;
    if cat == "flags" {
        // another empire's flag, drawn from its `flag` block like the player's
        let id: u64 = key.parse().ok()?;
        let e = b
            .snap
            .diplomacy
            .empires
            .iter()
            .find(|e| e.header.country.0 == id)?;
        let png = Arc::new(flag_png(game, e.header.flag.as_ref()?, 160)?);
        let mut cache = app.art.lock().unwrap_or_else(|e| e.into_inner());
        cache.insert(id_key(&b.flags_version, cat, key), png.clone());
        return Some(png);
    }
    let (src, min) = if cat == "tech" {
        let t = game.techs.techs.get(key)?;
        (
            art::Source::File(stellaris_gamedata::icons::icon_path(&game.game_path, t)?),
            art::min_side("tech"),
        )
    } else {
        if !art::CATEGORIES.contains(&cat) {
            return None;
        }
        (
            art::source(&game.game_path, &game.sprites, cat, key)?,
            art::min_side(cat),
        )
    };
    let png = Arc::new(art::render_source(&src, min)?);
    let mut cache = app.art.lock().unwrap_or_else(|e| e.into_inner());
    if cache.len() > 4000 {
        cache.clear();
    }
    cache.insert(id, png.clone());
    Some(png)
}

fn send_json(req: tiny_http::Request, status: u16, v: &Value) -> Result<()> {
    send(
        req,
        status,
        "application/json; charset=utf-8",
        v.to_string(),
    )
}

fn query(url: &str) -> BTreeMap<String, String> {
    url.split_once('?')
        .map(|(_, q)| {
            q.split('&')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn handle(app: &Arc<App>, mut req: tiny_http::Request, port: u16) -> Result<()> {
    // Only answer requests addressed to this server by name (blocks DNS rebinding).
    let host = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Host"))
        .map(|h| h.value.as_str().to_ascii_lowercase())
        .unwrap_or_default();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return send(req, 403, "text/plain; charset=utf-8", "forbidden host");
    }
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or("/").to_string();
    let method = req.method().clone();
    use tiny_http::Method::*;

    if method == Post {
        // JSON bodies only: a cross-site form cannot send these without CORS.
        let is_json = req.headers().iter().any(|h| {
            h.field.equiv("Content-Type") && h.value.as_str().starts_with("application/json")
        });
        if !is_json {
            return send(
                req,
                415,
                "text/plain; charset=utf-8",
                "expected application/json",
            );
        }
    }

    match (method, path.as_str()) {
        (Get, "/") | (Get, "/index.html") => send(req, 200, "text/html; charset=utf-8", INDEX),
        (Get, p) if p.starts_with("/assets/") => {
            match ASSETS.iter().find(|(n, _, _)| p == format!("/assets/{n}")) {
                Some((_, ctype, body)) => send(req, 200, ctype, *body),
                None => send(req, 404, "text/plain; charset=utf-8", "not found"),
            }
        }
        (Get, "/api/techtree") => {
            let b = app.lock().bundle.clone();
            match b {
                Some(b) => send(
                    req,
                    200,
                    "application/json; charset=utf-8",
                    b.tree_json.clone(),
                ),
                None => send_json(req, 503, &json!({ "error": "no save loaded yet" })),
            }
        }
        (Get, p) if p.starts_with("/gfx/") => {
            let Some(b) = app.lock().bundle.clone() else {
                return send(req, 503, "text/plain; charset=utf-8", "no save loaded yet");
            };
            let rest = &p["/gfx/".len()..];
            let png = match rest {
                "flag.png" => b.flag_png.clone().map(Arc::new),
                "emblem.png" => b.emblem_png.clone().map(Arc::new),
                "banner.png" => b.banner_png.clone().map(Arc::new),
                _ => rest
                    .strip_suffix(".png")
                    .and_then(|r| r.split_once('/'))
                    .and_then(|(cat, key)| game_art(app, &b, cat, key)),
            };
            match png {
                Some(png) => send_image(req, &png, rest.contains('/')),
                None => send(req, 404, "text/plain; charset=utf-8", "no such art"),
            }
        }
        (Get, "/api/map") => {
            let b = app.lock().bundle.clone();
            // ?view=intel or ?view=off: the map as far as the shown empire's intel goes
            let which = match query(&url).get("view").map(String::as_str) {
                Some("intel") => 1,
                Some("off") => 2,
                _ => 0,
            };
            match b {
                Some(b) => send(
                    req,
                    200,
                    "application/json; charset=utf-8",
                    b.map_json[which].clone(),
                ),
                None => send_json(req, 503, &json!({ "error": "no save loaded yet" })),
            }
        }
        // what is recorded, and the History page's data
        (Get, "/api/history" | "/api/history/story") => {
            let b = app.lock().bundle.clone();
            let Some(b) = b else {
                return send_json(req, 503, &json!({ "error": "no save loaded yet" }));
            };
            if path == "/api/history" {
                return send_json(req, 200, &app.history.status(&b));
            }
            match app.history.story(&b) {
                Ok(s) => send(
                    req,
                    200,
                    "application/json; charset=utf-8",
                    s.as_bytes().to_vec(),
                ),
                Err(e) => send_json(req, 500, &json!({ "error": format!("{e:#}") })),
            }
        }
        (Get, "/api/poll") => {
            let s = app.lock();
            let mut v = json!({ "gen": s.gen, "loading": s.loading, "error": s.error, "pinned": s.pinned.as_ref().map(|p| p.display().to_string()) });
            drop(s);
            v["version"] = json!(stellaris_update::VERSION);
            v["upd"] = app.updates.poll();
            v["history"] = app.history.pulse();
            send_json(req, 200, &v)
        }
        (Get, "/api/state") => {
            let b = app.lock().bundle.clone();
            match b {
                Some(b) => send(
                    req,
                    200,
                    "application/json; charset=utf-8",
                    b.state_json.clone(),
                ),
                None => send_json(req, 503, &json!({ "error": "no save loaded yet" })),
            }
        }
        (Get, "/techtree") => {
            let b = app.lock().bundle.clone();
            match b {
                Some(b) => send(req, 200, "text/html; charset=utf-8", b.tree_html.clone()),
                None => send(req, 503, "text/plain; charset=utf-8", "no save loaded yet"),
            }
        }
        (Get, "/api/export") => {
            let q = query(&url);
            // `sections=economy,planets` (copy dialog) or `section=economy`
            let section = q
                .get("sections")
                .or_else(|| q.get("section"))
                .map(|s| s.replace("%2C", ",").replace("%2c", ","))
                .unwrap_or_else(|| "all".into());
            let format: Format = match q.get("format").map(String::as_str).unwrap_or("md").parse() {
                Ok(f) => f,
                Err(e) => return send(req, 400, "text/plain; charset=utf-8", e),
            };
            let Some(b) = app.lock().bundle.clone() else {
                return send(req, 503, "text/plain; charset=utf-8", "no save loaded yet");
            };
            let c = match b.export_cfg.clone().only_sections(&section) {
                Ok(c) => c,
                Err(e) => return send(req, 400, "text/plain; charset=utf-8", e.to_string()),
            };
            let text = stellaris_export::render(&b.snap, &b.game, &c, format);
            let ctype = if format == Format::Json {
                "application/json; charset=utf-8"
            } else {
                "text/markdown; charset=utf-8"
            };
            send(req, 200, ctype, text)
        }
        // The copy window's brief: `{format, view, cfg, colonies}`, where `cfg` holds only
        // the options that differ from export.toml (same names and groups), `view` is
        // all | intel | off for other empires, and `colonies` lists colony ids (all when
        // left out).
        (Post, "/api/export") => {
            let mut body = String::new();
            req.as_reader().take(64 * 1024).read_to_string(&mut body)?;
            let v: Value = match serde_json::from_str(&body) {
                Ok(v) => v,
                Err(e) => {
                    return send(
                        req,
                        400,
                        "text/plain; charset=utf-8",
                        format!("bad request: {e}"),
                    )
                }
            };
            let format: Format = match v
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("md")
                .parse()
            {
                Ok(f) => f,
                Err(e) => return send(req, 400, "text/plain; charset=utf-8", e),
            };
            let others: stellaris_export::intel::Others = match v
                .get("view")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .parse()
            {
                Ok(o) => o,
                Err(e) => return send(req, 400, "text/plain; charset=utf-8", e),
            };
            let colonies = match v.get("colonies") {
                None | Some(Value::Null) => None,
                Some(Value::Array(a)) => Some(a.iter().filter_map(Value::as_u64).collect()),
                Some(_) => {
                    return send(
                        req,
                        400,
                        "text/plain; charset=utf-8",
                        "colonies must be a list of ids",
                    )
                }
            };
            let Some(b) = app.lock().bundle.clone() else {
                return send(req, 503, "text/plain; charset=utf-8", "no save loaded yet");
            };
            let mut base = serde_json::to_value(&b.export_cfg).unwrap_or(Value::Null);
            if let Some(over) = v.get("cfg") {
                merge_json(&mut base, over);
            }
            let cfg: stellaris_export::ExportConfig = match serde_json::from_value(base) {
                Ok(c) => c,
                Err(e) => {
                    return send(
                        req,
                        400,
                        "text/plain; charset=utf-8",
                        format!("bad options: {e}"),
                    )
                }
            };
            let brief = stellaris_export::Brief { others, colonies };
            let text = stellaris_export::brief(&b.snap, &b.game, &cfg, format, &brief);
            let ctype = if format == Format::Json {
                "application/json; charset=utf-8"
            } else {
                "text/markdown; charset=utf-8"
            };
            send(req, 200, ctype, text)
        }
        // What each part of the copy window's brief adds: `{format, view}`.
        (Post, "/api/export/sizes") => {
            let mut body = String::new();
            req.as_reader().take(4 * 1024).read_to_string(&mut body)?;
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let format: Format = match v
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("md")
                .parse()
            {
                Ok(f) => f,
                Err(e) => return send(req, 400, "text/plain; charset=utf-8", e),
            };
            let others: stellaris_export::intel::Others = match v
                .get("view")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .parse()
            {
                Ok(o) => o,
                Err(e) => return send(req, 400, "text/plain; charset=utf-8", e),
            };
            let Some(b) = app.lock().bundle.clone() else {
                return send(req, 503, "text/plain; charset=utf-8", "no save loaded yet");
            };
            let brief = stellaris_export::Brief {
                others,
                colonies: None,
            };
            let z = stellaris_export::sizes::sizes(&b.snap, &b.game, &b.export_cfg, format, &brief);
            send_json(req, 200, &serde_json::to_value(&z).unwrap_or(Value::Null))
        }
        (Get, "/api/saves") => {
            let pinned = app.lock().pinned.clone();
            let saves: Vec<Value> = find_saves(&app.cfg.save_dirs)
                .into_iter()
                .take(100)
                .map(|s| json!({ "path": s.path.display().to_string(), "name": s.display_name(), "modified": fmt_time(s.modified), "size": s.size }))
                .collect();
            send_json(
                req,
                200,
                &json!({ "saves": saves, "pinned": pinned.map(|p| p.display().to_string()) }),
            )
        }
        (Post, "/api/select") => {
            let mut body = String::new();
            req.as_reader().take(64 * 1024).read_to_string(&mut body)?;
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let chosen = match v.get("path") {
                Some(Value::String(p)) => {
                    // Only saves from the configured save folders can be chosen.
                    let p = PathBuf::from(p);
                    if !find_saves(&app.cfg.save_dirs).iter().any(|s| s.path == p) {
                        return send_json(
                            req,
                            400,
                            &json!({ "error": "not a save in the configured save folders" }),
                        );
                    }
                    Some(p)
                }
                _ => None,
            };
            app.lock().pinned = chosen.clone();
            app.wake();
            send_json(
                req,
                200,
                &json!({ "pinned": chosen.map(|p| p.display().to_string()) }),
            )
        }
        (Post, "/api/empire") => {
            let mut body = String::new();
            req.as_reader().take(64 * 1024).read_to_string(&mut body)?;
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            // a country ID from the save, or null for the save's own player
            let country = match v.get("country") {
                None | Some(Value::Null) => None,
                Some(n) => match n.as_u64() {
                    Some(c) => Some(c),
                    None => {
                        return send_json(
                            req,
                            400,
                            &json!({ "error": "country must be a number or null" }),
                        )
                    }
                },
            };
            let mut s = app.lock();
            // the choice holds for the campaign of the save shown; before the first save there is none
            let Some(campaign) = s.bundle.as_ref().map(|b| b.campaign.clone()) else {
                drop(s);
                return send_json(req, 503, &json!({ "error": "no save loaded yet" }));
            };
            s.empire = country.zip(campaign).map(|(c, dir)| (dir, c));
            drop(s);
            app.wake();
            send_json(req, 200, &json!({ "country": country }))
        }
        (Get, "/api/update") => send_json(req, 200, &app.updates.status()),
        (Post, "/api/update/check") => {
            app.updates.check_now(true);
            send_json(req, 200, &app.updates.status())
        }
        (Post, "/api/update/install") => match app.updates.install(app.restarter(), true) {
            Ok(()) => send_json(req, 202, &app.updates.status()),
            Err(why) => send_json(req, 409, &json!({ "error": why })),
        },
        (Post, "/api/update/mode") => {
            let mut body = String::new();
            req.as_reader().take(4 * 1024).read_to_string(&mut body)?;
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let Some(mode) = v
                .get("mode")
                .and_then(|m| serde_json::from_value::<stellaris_update::Mode>(m.clone()).ok())
            else {
                return send_json(
                    req,
                    400,
                    &json!({ "error": "mode must be ask, auto or off" }),
                );
            };
            app.updates.set_mode(mode, &app.restarter());
            send_json(req, 200, &app.updates.status())
        }
        (Post, "/api/update/seen") => {
            let mut body = String::new();
            req.as_reader().take(4 * 1024).read_to_string(&mut body)?;
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            match app
                .updates
                .mark_seen(v.get("version").and_then(Value::as_str).unwrap_or(""))
            {
                Ok(()) => send_json(req, 200, &app.updates.status()),
                Err(why) => send_json(req, 400, &json!({ "error": why })),
            }
        }
        (Post, "/api/reload") => {
            app.wake();
            send_json(req, 200, &json!({ "ok": true }))
        }
        (Get, "/favicon.ico") => send(req, 204, "image/x-icon", Vec::new()),
        _ => send(req, 404, "text/plain; charset=utf-8", "not found"),
    }
}

/// Lays `over` onto `base`: objects merge key by key, anything else replaces.
fn merge_json(base: &mut Value, over: &Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(bv) if bv.is_object() && v.is_object() => merge_json(bv, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, o) => *b = o.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_parsing() {
        let q = query("/api/export?sections=economy,planets&format=json");
        assert_eq!(
            q.get("sections").map(String::as_str),
            Some("economy,planets")
        );
        let q = query("/api/export?section=economy&format=json");
        assert_eq!(q.get("section").map(String::as_str), Some("economy"));
        assert_eq!(q.get("format").map(String::as_str), Some("json"));
        assert!(query("/api/export").is_empty());
    }

    /// Connections made at the same moment and kept open, as a browser does, all get an answer.
    #[test]
    fn no_connection_is_left_waiting() {
        use std::io::Write as _;
        use std::net::{TcpListener, TcpStream};
        for round in 0..200 {
            // a burst waits at the door before the server starts letting them in
            let door = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = door.local_addr().unwrap().port();
            let mut open: Vec<_> = (0..12)
                .map(|_| {
                    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
                    c.write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                        .unwrap();
                    c
                })
                .collect();
            let server = Arc::new(tiny_http::Server::from_listener(door, None).unwrap());
            let srv = server.clone();
            let answering = std::thread::spawn(move || {
                let nudge = nudger(port);
                for req in srv.incoming_requests() {
                    let _ = nudge.send(());
                    let _ = req.respond(tiny_http::Response::from_string("ok"));
                }
            });
            for (i, c) in open.iter_mut().enumerate() {
                c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                let n = c.read(&mut [0; 512]);
                assert!(
                    matches!(n, Ok(n) if n > 0),
                    "round {round}: connection {i} was never answered"
                );
            }
            drop(open);
            server.unblock();
            answering.join().unwrap();
        }
    }

    /// Builds what the UI serves for the 2264 fixture (needs the game install).
    #[test]
    fn bundle_for_fixture() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(cfg) = stellaris_core::Config::resolve(Some(&root.join("stellaris-overseer.toml")))
        else {
            return;
        };
        if !cfg
            .game_path
            .as_ref()
            .is_some_and(|g| g.join("common/technology").is_dir())
        {
            return;
        }
        let info = file_info(&root.join("tests/fixtures/mid_2264_06_07.sav")).unwrap();
        let b = build(&cfg, &info, None).unwrap();
        let v: Value =
            serde_json::from_str(&finish_state(&b.state_json, 7, Duration::from_millis(5)))
                .unwrap();
        assert_eq!(v["gen"], 7);
        assert_eq!(v["report"]["header"]["empire_name"], "Commonwealth of Man");
        assert_eq!(v["report"]["header"]["date"], "2264.06.07");
        assert_eq!(v["sections"].as_array().unwrap().len(), SECTIONS.len());
        // what the copy dialog sends for two sections
        let c = b
            .export_cfg
            .clone()
            .only_sections("economy,fleets")
            .unwrap();
        let md = stellaris_export::render(&b.snap, &b.game, &c, Format::Markdown);
        assert!(md.starts_with("# Stellaris empire status: Commonwealth of Man"));
        assert!(md.contains("## Economy") && md.contains("## Fleets"));
        assert!(!md.contains("## Planets") && !md.contains("## Research"));
        let areas = v["next"]["areas"].as_array().unwrap();
        assert_eq!(areas.len(), 3);
        assert_eq!(areas[0]["researching"]["name"], "Cold Fusion Power");
        // the tech being researched is not repeated among the options
        assert!(areas[0]["options"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["key"] != "tech_cold_fusion_power"));
        assert!(b
            .tree_html
            .contains("Commonwealth of Man (2264.06.07) - Tech tree"));

        // game art: the index only lists keys the game has art for, and the flag is drawn
        let art = &v["art"];
        let listed = |cat: &str, key: &str| {
            art["index"][cat]
                .as_array()
                .is_some_and(|a| a.iter().any(|k| k == key))
        };
        assert!(listed("resources", "energy"));
        assert!(listed("ethics", "ethic_xenophobe"));
        assert!(listed("authority", "auth_dictatorial"));
        assert!(listed("ui", "species"));
        assert_eq!(art["flag"], true);
        assert_eq!(art["flag_colors"][0], json!([158, 22, 22]));
        let flag = b.flag_png.as_deref().unwrap();
        assert_eq!(&flag[1..4], b"PNG");

        // the tree view's data: effects named as in the game, and the danger rules
        let tree: Value = serde_json::from_str(&b.tree_json).unwrap();
        let tech = |k: &str| {
            tree["techs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["key"] == k)
                .cloned()
                .unwrap()
        };
        assert_eq!(tech("tech_jump_drive_1")["is_dangerous"], true);
        assert!(tree["techs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["effects"].as_array().is_some_and(|e| !e.is_empty())));
        let rules = tree["danger_rules"].as_array().unwrap();
        assert!(rules.iter().any(
            |r| r["key"] == "research_restriction_dangerous_forbidden" && r["kind"] == "Policy"
        ));

        // single player: one player, no name; the save's own empire is shown and nothing was chosen
        assert_eq!(v["players"], json!([{ "name": null, "country": 0 }]));
        assert_eq!(v["viewing"]["country"], 0);
        assert_eq!(v["viewing"]["default"], 0);
        assert_eq!(v["viewing"]["chosen"], false);

        // another empire chosen on the page: everything is built from its side
        let other = v["report"]["empires"]["groups"][0]["empires"][0].clone();
        let id = other["id"].as_u64().unwrap();
        let b2 = build(&cfg, &info, Some(id)).unwrap();
        let v2: Value = serde_json::from_str(&b2.state_json).unwrap();
        assert_eq!(v2["viewing"]["country"], id);
        assert_eq!(v2["viewing"]["chosen"], true);
        assert_eq!(v2["report"]["header"]["empire_name"], other["name"]);
        assert_eq!(v2["report"]["empires"]["you"]["id"], id);
        // the save's player is now one of the others
        assert!(v2["report"]["empires"]["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["empires"].as_array().unwrap())
            .any(|c| c["id"] == 0));

        // a country the save doesn't have: back to the save's player, with a note
        let b3 = build(&cfg, &info, Some(987_654_321)).unwrap();
        let v3: Value = serde_json::from_str(&b3.state_json).unwrap();
        assert_eq!(v3["viewing"]["country"], 0);
        assert_eq!(v3["viewing"]["chosen"], false);
        assert!(v3["viewing"]["note"].as_str().is_some());
    }

    /// The page and all its files, as served.
    fn page() -> String {
        let mut all = INDEX.to_string();
        for (_, _, body) in ASSETS {
            all.push_str(body);
        }
        all
    }

    #[test]
    fn page_has_the_views_and_copy_dialog() {
        let all = page();
        for needle in [
            "Needs attention",
            "Copy brief",
            "COPY BRIEF",
            "/api/export?sections=",
            "/api/techtree",
            "['overview', 'OVERVIEW']",
            "['military', 'MILITARY']",
            "['techtree', 'TECH TREE']",
            "WHAT IT DOES",
            "DANGEROUS TECH",
            // wire control: the masthead table, the band, the empire question
            "id=\"ctlEar\"",
            "/api/empire",
            "WHICH EMPIRE IS YOURS?",
            "FOLD UP",
        ] {
            assert!(all.contains(needle), "missing {needle}");
        }
        // the old name is gone, and the format choice is just the format
        assert!(!all.contains("Copy for AI chat") && !all.contains("COPY FOR AI CHAT"));
        assert!(!all.contains("BEST FOR CHAT"));
        // views are drawn from the JSON report, not from rendered Markdown
        assert!(!all.contains("mdToHtml"));
    }

    /// Every rule's selectors in a stylesheet, without the ones inside `@keyframes`.
    fn selectors(css: &str) -> Vec<String> {
        let mut text = String::new();
        let mut rest = css;
        while let Some(i) = rest.find("/*") {
            text.push_str(&rest[..i]);
            rest = rest[i..].find("*/").map_or("", |j| &rest[i + j + 2..]);
        }
        text.push_str(rest);
        let (mut out, mut open, mut buf) = (Vec::new(), Vec::new(), String::new());
        for ch in text.chars() {
            match ch {
                '{' => {
                    let head = std::mem::take(&mut buf).trim().to_string();
                    let frames = open.iter().any(|h: &String| h.starts_with("@keyframes"));
                    if !head.starts_with('@') && !frames {
                        // commas inside `:is(...)` don't part selectors
                        let mut depth = 0;
                        let parts = head.split(|c| {
                            depth += i32::from(c == '(') - i32::from(c == ')');
                            c == ',' && depth == 0
                        });
                        out.extend(parts.map(|p| p.trim().to_string()));
                    }
                    open.push(head);
                }
                '}' => {
                    open.pop();
                    buf.clear();
                }
                ';' => buf.clear(),
                c => buf.push(c),
            }
        }
        out
    }

    /// All the stylesheets are loaded at once, so a bare `.row` in one page's file restyles
    /// every other page. Each page's own file may only name that page's own classes.
    #[test]
    fn page_styles_stay_on_their_page() {
        let own: [(&str, &[&str]); 4] = [
            ("map.css", &[".g-", ".map-view", ":root", "html"]),
            ("people.css", &[".pp-", ".ppl"]),
            ("pace.css", &[".pc-"]),
            ("history.css", &[".hy-", "#v-history"]),
        ];
        for (file, marks) in own {
            let css = ASSETS.iter().find(|(n, _, _)| *n == file).unwrap().2;
            let all = selectors(css);
            assert!(all.len() > 50, "{file}: only {} selectors read", all.len());
            for s in all {
                assert!(
                    marks.iter().any(|m| s.contains(m)),
                    "{file}: `{s}` would restyle other pages; give it one of {marks:?}"
                );
            }
        }
    }

    #[test]
    fn index_loads_exactly_the_served_assets() {
        for (name, _, _) in ASSETS {
            let tag = if name.ends_with(".css") {
                format!("href=\"/assets/{name}\"")
            } else {
                format!("src=\"/assets/{name}\"")
            };
            assert!(INDEX.contains(&tag), "index.html does not load {name}");
        }
        assert_eq!(INDEX.matches("/assets/").count(), ASSETS.len());
    }

    #[test]
    fn page_is_offline() {
        // the SVG namespace in inline data URLs is a name, not a download
        let all = page().replace("http://www.w3.org/2000/svg", "");
        assert!(
            !all.contains("https://") && !all.contains("http://"),
            "UI must not load anything from the network"
        );
    }
}
