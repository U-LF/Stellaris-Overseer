//! Local web UI: a small HTTP server on 127.0.0.1 that shows the status export
//! and the tech tree for the newest save, and reloads when a new save appears.
//! Read-only like the rest of the tool: it reads saves (through a temp copy)
//! and game files, nothing else.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{bail, Context as _, Result};
use serde_json::{json, Value};
use stellaris_core::ResolvedConfig;
use stellaris_export::{ExportConfig, Format};
use stellaris_gamedata::GameData;
use stellaris_save::{find_saves, load_save, newest_save, SaveFileInfo, Snapshot};
use stellaris_techtree::TechTree;

const INDEX: &str = include_str!("../assets/index.html");

/// Export sections the copy dialog offers.
pub const SECTIONS: [&str; 5] = ["economy", "research", "planets", "fleets", "starbases"];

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
}

#[derive(Default)]
struct Shared {
    bundle: Option<Arc<Bundle>>,
    gen: u64,
    loading: Option<String>,
    error: Option<String>,
    pinned: Option<PathBuf>,
    wake: bool,
}

struct App {
    cfg: ResolvedConfig,
    shared: Mutex<Shared>,
    cv: Condvar,
}

impl App {
    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn wake(&self) {
        self.lock().wake = true;
        self.cv.notify_all();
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
    let (server, port) = bind(opts.port)?;
    let url = format!("http://127.0.0.1:{port}/");
    let app = Arc::new(App {
        cfg,
        shared: Mutex::new(Shared {
            pinned: opts.pinned,
            ..Default::default()
        }),
        cv: Condvar::new(),
    });
    {
        let app = app.clone();
        std::thread::Builder::new()
            .name("save-loader".into())
            .spawn(move || loader(app))
            .context("starting the save loader")?;
    }
    eprintln!("Stellaris Advisor UI: {url}  (press Ctrl+C to stop)");
    if port != opts.port {
        eprintln!("note: port {} was busy, using {port}", opts.port);
    }
    if opts.open_browser {
        if let Err(e) = open::that(&url) {
            eprintln!("could not open the browser ({e}); open {url} yourself");
        }
    }
    for req in server.incoming_requests() {
        let app = app.clone();
        std::thread::spawn(move || {
            if let Err(e) = handle(&app, req, port) {
                tracing::warn!("request failed: {e:#}");
            }
        });
    }
    Ok(())
}

fn bind(port: u16) -> Result<(tiny_http::Server, u16)> {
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
    let mut last_sig: Option<(PathBuf, SystemTime, u64, Option<SystemTime>)> = None;
    loop {
        let (pinned, force) = {
            let mut s = app.lock();
            (s.pinned.clone(), std::mem::take(&mut s.wake))
        };
        let target = match &pinned {
            Some(p) => file_info(p),
            None => newest_save(&app.cfg.save_dirs).map_err(anyhow::Error::from),
        };
        match target {
            Ok(info) => {
                let sig = (
                    info.path.clone(),
                    info.modified,
                    info.size,
                    mtime(app.cfg.export_config.as_deref()),
                );
                if force || last_sig.as_ref() != Some(&sig) {
                    app.lock().loading = Some(info.display_name());
                    let started = Instant::now();
                    let result = build(&app.cfg, &info);
                    let mut s = app.lock();
                    s.loading = None;
                    match result {
                        Ok(mut b) => {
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

fn build(cfg: &ResolvedConfig, info: &SaveFileInfo) -> Result<Bundle> {
    let save = load_save(&info.path).with_context(|| format!("loading {}", info.path.display()))?;
    let snap = stellaris_save::snapshot(&save, cfg.raw.player_country)?;
    let game = stellaris_gamedata::cache::load_cached(
        cfg.require_game_path()?,
        &cfg.cache_dir,
        Some(&save.meta.version),
    )?;
    let export_cfg = ExportConfig::load_or_default(cfg.export_config.as_deref())?;

    // The views always get every section; copying follows export.toml.
    let overview = stellaris_export::build(&snap, &game, &ExportConfig::default());
    let tree = stellaris_techtree::analyse(Some(&snap), &game, &cfg.raw.dlc);
    let tree_html = stellaris_techtree::html::render(&tree);

    let state = json!({
        "save": {
            "name": info.display_name(),
            "path": info.path.display().to_string(),
            "modified": fmt_time(info.modified),
            "size": info.size,
        },
        "loaded_at": fmt_time(SystemTime::now()),
        "report": overview,
        "sections": SECTIONS,
        "next": next_summary(&tree),
        "export_toml": cfg.export_config.as_ref().map(|p| p.display().to_string()),
    });
    Ok(Bundle {
        snap,
        game,
        export_cfg,
        state_json: state.to_string(),
        tree_html,
    })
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

fn handle(app: &App, mut req: tiny_http::Request, port: u16) -> Result<()> {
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
        (Get, "/api/poll") => {
            let s = app.lock();
            let v = json!({ "gen": s.gen, "loading": s.loading, "error": s.error, "pinned": s.pinned.as_ref().map(|p| p.display().to_string()) });
            drop(s);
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
        (Post, "/api/reload") => {
            app.wake();
            send_json(req, 200, &json!({ "ok": true }))
        }
        (Get, "/favicon.ico") => send(req, 204, "image/x-icon", Vec::new()),
        _ => send(req, 404, "text/plain; charset=utf-8", "not found"),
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

    /// Builds what the UI serves for the 2264 fixture (needs the game install).
    #[test]
    fn bundle_for_fixture() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(cfg) = stellaris_core::Config::resolve(Some(&root.join("stellaris-advisor.toml")))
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
        let b = build(&cfg, &info).unwrap();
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
    }

    #[test]
    fn index_has_the_views_and_copy_dialog() {
        for needle in [
            "Needs attention",
            "Copy for AI chat",
            "/api/export?sections=",
            "'overview','Overview'",
            "'military','Military'",
            "/techtree?embed=1",
        ] {
            assert!(INDEX.contains(needle), "missing {needle}");
        }
        // views are drawn from the JSON report, not from rendered Markdown
        assert!(!INDEX.contains("mdToHtml"));
    }

    #[test]
    fn index_is_offline() {
        assert!(
            !INDEX.contains("https://") && !INDEX.contains("http://"),
            "UI must not load anything from the network"
        );
    }
}
