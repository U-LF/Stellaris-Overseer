//! The dashboard's side of new versions: a check every few hours (unless turned
//! off), the status the edition window shows, and the install, which ends by
//! starting the new version in place of this one.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use stellaris_update::{self as upd, Fresh, Mode, Release, Saved};

/// Where an install is.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Idle,
    Download,
    Verify,
    Install,
    Restart,
    Failed(String),
}

impl Phase {
    fn key(&self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Download => "download",
            Phase::Verify => "verify",
            Phase::Install => "install",
            Phase::Restart => "restart",
            Phase::Failed(_) => "failed",
        }
    }
    fn busy(&self) -> bool {
        !matches!(self, Phase::Idle | Phase::Failed(_))
    }
}

struct Inner {
    /// Bumped on every change the page should fetch again for.
    rev: u64,
    saved: Saved,
    checking: bool,
    /// The last check failed: why.
    error: Option<String>,
    /// No automatic check before this (after a failed one).
    retry_at: Option<Instant>,
    last_manual: Option<Instant>,
    phase: Phase,
    done: u64,
    total: u64,
    /// The version an automatic install failed for: not tried again by itself.
    auto_failed: Option<String>,
    /// Why the newest release can't be installed here, for that version.
    blocker: Option<(String, Option<String>)>,
}

pub(crate) struct Updates {
    inner: Mutex<Inner>,
    /// `[updates] check = false` in the config: never ask GitHub.
    off_in_config: bool,
    store: Option<PathBuf>,
    feed: upd::Feed,
    paths: Option<upd::Paths>,
    /// The version this one replaced, when it was started by an update.
    restarted_from: Option<String>,
}

impl Updates {
    pub(crate) fn new(off_in_config: bool) -> Updates {
        let store = Saved::path();
        let mut saved = store.as_deref().map(Saved::load_from).unwrap_or_default();
        // a mark for a version other than this one (another copy, or a downgrade) is stale
        if saved
            .fresh
            .as_ref()
            .is_some_and(|f| f.version != upd::VERSION)
        {
            saved.fresh = None;
            if let Some(p) = &store {
                let _ = saved.store_to(p);
            }
        }
        Updates {
            inner: Mutex::new(Inner {
                rev: 1,
                saved,
                checking: false,
                error: None,
                retry_at: None,
                last_manual: None,
                phase: Phase::Idle,
                done: 0,
                total: 0,
                auto_failed: None,
                blocker: None,
            }),
            off_in_config,
            store,
            feed: upd::Feed::github(),
            paths: upd::Paths::current().ok(),
            restarted_from: std::env::var(upd::RESTARTED_ENV)
                .ok()
                .filter(|v| !v.is_empty()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn persist(&self, i: &Inner) {
        if let Some(p) = &self.store {
            if let Err(e) = i.saved.store_to(p) {
                tracing::warn!("could not save the update settings: {e:#}");
            }
        }
    }

    /// Whether this copy asks GitHub at all.
    fn checks(&self, i: &Inner) -> bool {
        upd::RELEASE_BUILD && !self.off_in_config && i.saved.mode != Mode::Off
    }

    /// Releases newer than this one. Builds from source don't follow releases.
    fn newer(i: &Inner) -> Vec<Release> {
        if !upd::RELEASE_BUILD {
            return Vec::new();
        }
        upd::newer_than(&i.saved.releases, upd::VERSION)
    }

    /// This version's own release, for its notes.
    fn installed(i: &Inner) -> Option<&Release> {
        i.saved.releases.iter().find(|r| r.version == upd::VERSION)
    }

    /// The version that installed by itself and hasn't been looked at yet.
    fn fresh(i: &Inner) -> Option<&Fresh> {
        i.saved
            .fresh
            .as_ref()
            .filter(|f| upd::RELEASE_BUILD && f.version == upd::VERSION)
    }

    fn release_json(r: &Release) -> Value {
        json!({
            "version": r.version,
            "name": r.name,
            "notes": r.notes,
            "url": r.url,
            "published": r.published,
            "size": r.asset.as_ref().map(|a| a.size),
        })
    }

    /// The edition window was opened on `version`'s notes.
    pub(crate) fn mark_seen(&self, version: &str) -> Result<(), String> {
        let Some(v) = upd::Version::parse(version) else {
            return Err("not a version".into());
        };
        let v = v.to_string();
        let mut i = self.lock();
        let mut changed = false;
        if i.saved.seen.as_deref() != Some(v.as_str()) {
            i.saved.seen = Some(v.clone());
            changed = true;
        }
        if i.saved.fresh.as_ref().is_some_and(|f| f.version == v) {
            i.saved.fresh = None;
            changed = true;
        }
        if changed {
            i.rev += 1;
            self.persist(&i);
        }
        Ok(())
    }

    /// Why the newest release can't be installed here (cached per version).
    fn blocker(&self, i: &mut Inner, newest: &Release) -> Option<String> {
        if let Some((v, why)) = &i.blocker {
            if *v == newest.version {
                return why.clone();
            }
        }
        let why = match &self.paths {
            Some(p) => upd::blocker(p, newest),
            None => {
                Some("This copy couldn't find its own program file, so it can't replace it.".into())
            }
        };
        i.blocker = Some((newest.version.clone(), why.clone()));
        why
    }

    /// When the next automatic check is due (seconds since 1970), if checks are on.
    fn next_check(&self, i: &Inner) -> Option<u64> {
        if !self.checks(i) {
            return None;
        }
        let due = i
            .saved
            .checked
            .map_or(0, |c| c + upd::CHECK_EVERY.as_secs());
        let retry = i
            .retry_at
            .map(|t| upd::now() + t.saturating_duration_since(Instant::now()).as_secs());
        Some(retry.unwrap_or(due))
    }

    /// The small part of the status that rides on every /api/poll.
    pub(crate) fn poll(&self) -> Value {
        let i = self.lock();
        let newest = Self::newer(&i).into_iter().next();
        let pct = if i.total > 0 {
            (i.done as f64 / i.total as f64 * 100.0).floor().min(100.0)
        } else {
            0.0
        };
        json!({
            "rev": i.rev,
            "avail": newest.map(|r| r.version),
            "phase": i.phase.key(),
            "pct": pct,
            "mode": i.saved.mode,
            "fresh": Self::fresh(&i).map(|f| f.version.clone()),
        })
    }

    /// Everything the edition window shows.
    pub(crate) fn status(&self) -> Value {
        let mut i = self.lock();
        let newer = Self::newer(&i);
        let blocker = newer.first().and_then(|r| self.blocker(&mut i, r));
        let releases: Vec<Value> = newer.iter().map(Self::release_json).collect();
        json!({
            "rev": i.rev,
            "version": upd::VERSION,
            "release_build": upd::RELEASE_BUILD,
            "off_in_config": self.off_in_config,
            "mode": i.saved.mode,
            "checking": i.checking,
            "checked": i.saved.checked,
            "next": self.next_check(&i),
            "error": i.error,
            "newer": releases,
            "page": format!("https://github.com/{}/releases/latest", upd::REPO),
            "can_install": !newer.is_empty() && blocker.is_none(),
            "blocker": blocker,
            "phase": i.phase.key(),
            "fail": match &i.phase { Phase::Failed(m) => Some(m.clone()), _ => None },
            "done": i.done,
            "total": i.total,
            "restarted_from": self.restarted_from,
            "installed": Self::installed(&i).map(Self::release_json),
            "fresh": Self::fresh(&i),
        })
    }

    /// Ask GitHub now, in the background. Manual checks are held to one per 15 s.
    pub(crate) fn check_now(self: &Arc<Self>, manual: bool) {
        {
            let mut i = self.lock();
            if i.checking || self.off_in_config || !upd::RELEASE_BUILD {
                return;
            }
            if manual {
                if i.last_manual
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(15))
                {
                    return;
                }
                i.last_manual = Some(Instant::now());
            }
            i.checking = true;
            i.rev += 1;
        }
        let me = self.clone();
        let _ = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || me.do_check());
    }

    fn do_check(&self) {
        let res = upd::check(&self.feed);
        let mut i = self.lock();
        i.checking = false;
        i.rev += 1;
        match res {
            Ok(rs) => {
                i.saved.releases = rs;
                i.saved.checked = Some(upd::now());
                i.error = None;
                i.retry_at = None;
                i.blocker = None;
                self.persist(&i);
                if let Some(r) = Self::newer(&i).first() {
                    tracing::info!("version {} is out (this is {})", r.version, upd::VERSION);
                }
            }
            Err(e) => {
                tracing::info!("update check failed: {e:#}");
                i.error = Some(format!("{e:#}"));
                i.retry_at = Some(Instant::now() + Duration::from_secs(30 * 60));
            }
        }
    }

    pub(crate) fn set_mode(self: &Arc<Self>, mode: Mode, restart: &Arc<dyn Fn() + Send + Sync>) {
        let check = {
            let mut i = self.lock();
            let was = i.saved.mode;
            i.saved.mode = mode;
            i.rev += 1;
            self.persist(&i);
            // turning checks back on: ask now if the last answer is old
            was == Mode::Off
                && mode != Mode::Off
                && self.next_check(&i).is_some_and(|t| t <= upd::now())
        };
        if check {
            self.check_now(false);
        }
        if mode == Mode::Auto {
            let _ = self.install(restart.clone(), false);
        }
    }

    /// Download, check and put in place the newest version, then restart into it.
    /// `manual` installs also retry a version an automatic install failed for.
    pub(crate) fn install(
        self: &Arc<Self>,
        restart: Arc<dyn Fn() + Send + Sync>,
        manual: bool,
    ) -> Result<(), String> {
        let (release, paths) = {
            let mut i = self.lock();
            if i.phase.busy() {
                return Err("An update is already being installed.".into());
            }
            let Some(newest) = Self::newer(&i).into_iter().next() else {
                return Err("You already have the newest version.".into());
            };
            if !manual && i.auto_failed.as_deref() == Some(newest.version.as_str()) {
                return Err(format!(
                    "Installing {} failed before; install it from the edition window.",
                    newest.version
                ));
            }
            if let Some(why) = self.blocker(&mut i, &newest) {
                return Err(why);
            }
            let Some(paths) = self.paths.clone() else {
                return Err("This copy couldn't find its own program file.".into());
            };
            i.phase = Phase::Download;
            i.done = 0;
            i.total = newest.asset.as_ref().map_or(0, |a| a.size);
            i.rev += 1;
            (newest, paths)
        };
        let me = self.clone();
        let spawned = std::thread::Builder::new()
            .name("update-install".into())
            .spawn(move || {
                let res = me.run_install(&release, &paths);
                let mut i = me.lock();
                i.rev += 1;
                match res {
                    Ok(()) => {
                        i.phase = Phase::Restart;
                        // an update that installed by itself before anyone read its notes
                        // is marked in the new version until they are
                        let seen = i.saved.seen.as_deref() == Some(release.version.as_str());
                        i.saved.fresh = (!manual && !seen).then(|| Fresh {
                            version: release.version.clone(),
                            from: upd::VERSION.to_string(),
                        });
                        me.persist(&i);
                        drop(i);
                        tracing::info!("installed version {}; restarting", release.version);
                        restart();
                    }
                    Err(e) => {
                        tracing::warn!("installing {} failed: {e:#}", release.version);
                        if !manual {
                            i.auto_failed = Some(release.version.clone());
                        }
                        i.phase = Phase::Failed(format!("{e:#}"));
                        let _ = std::fs::remove_file(&paths.new);
                    }
                }
            });
        if let Err(e) = spawned {
            let mut i = self.lock();
            i.phase = Phase::Failed(format!("couldn't start the install ({e})"));
            i.rev += 1;
        }
        Ok(())
    }

    fn run_install(&self, release: &Release, paths: &upd::Paths) -> anyhow::Result<()> {
        upd::download(&self.feed, release, paths, &mut |done, total| {
            let mut i = self.lock();
            i.done = done;
            i.total = total;
        })?;
        self.set_phase(Phase::Verify);
        upd::verify_runs(&paths.new, &release.version)?;
        self.set_phase(Phase::Install);
        upd::swap(paths)?;
        Ok(())
    }

    fn set_phase(&self, p: Phase) {
        let mut i = self.lock();
        i.phase = p;
        i.rev += 1;
    }

    /// Starts the new version with this one's arguments plus `extra` settings. On
    /// macOS the new version takes this process's place, and the call only returns
    /// if it couldn't start.
    pub(crate) fn start_new(&self, extra: &[(&str, String)]) -> anyhow::Result<()> {
        let paths = self
            .paths
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("no program path"))?;
        upd::restart(paths, upd::VERSION, extra)
    }

    /// Background work: remove what the last update left behind, check GitHub every
    /// few hours, and in automatic mode install what it finds.
    pub(crate) fn run(self: Arc<Self>, restart: Arc<dyn Fn() + Send + Sync>) {
        if let Some(p) = self.paths.clone() {
            let _ = std::thread::Builder::new()
                .name("update-cleanup".into())
                .spawn(move || {
                    // the replaced program may still be closing: try for half a minute
                    for _ in 0..30 {
                        if upd::cleanup(&p).is_empty() {
                            return;
                        }
                        std::thread::sleep(Duration::from_secs(1));
                    }
                });
        }
        std::thread::sleep(Duration::from_secs(4));
        loop {
            let due = {
                let i = self.lock();
                !i.checking
                    && i.retry_at.is_none_or(|t| Instant::now() >= t)
                    && self.next_check(&i).is_some_and(|t| t <= upd::now())
            };
            if due {
                self.do_check_blocking();
            }
            let auto = {
                let i = self.lock();
                self.checks(&i)
                    && i.saved.mode == Mode::Auto
                    && !i.phase.busy()
                    && !Self::newer(&i).is_empty()
            };
            if auto {
                let _ = self.install(restart.clone(), false);
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    }

    fn do_check_blocking(&self) {
        {
            let mut i = self.lock();
            if i.checking {
                return;
            }
            i.checking = true;
            i.rev += 1;
        }
        self.do_check();
    }
}
