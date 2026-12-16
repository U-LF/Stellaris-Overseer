//! New versions of Stellaris Overseer: asks GitHub whether a newer release is
//! out and, on Windows and macOS release builds, downloads and installs it.
//!
//! What goes over the network, and nothing else:
//! - a check: `GET https://api.github.com/repos/U-LF/Stellaris-Overseer/releases`
//!   with a `stellaris-overseer/<version>` user agent;
//! - when you update: the download of the release's file for this system from
//!   GitHub (`stellaris-overseer.exe` on Windows, `stellaris-overseer-macos.zip`
//!   on macOS).
//!
//! Nothing about your saves, your empire or your computer is sent.
//!
//! Installing: the download must have the size and SHA-256 that GitHub lists for
//! the file. The macOS zip is then unpacked to the program inside it, which is
//! made executable. The new program must answer `--version` with the expected
//! version. The running program is then renamed to `<name>.old` (`<name>.old.exe`
//! on Windows, which lets a running program be renamed, not overwritten), the new
//! one takes its place, and the caller starts it: on Windows as a new process, on
//! macOS in place of the running one (see [`restart`]). The next start removes the
//! `.old` file.

use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context as _, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// This program's version (release builds get the tag's version from the release workflow).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// True for builds made by the release workflow. Builds from source never update
/// themselves: their version is a placeholder, and the source is updated with git.
pub const RELEASE_BUILD: bool = option_env!("STELLARIS_OVERSEER_RELEASE").is_some();
/// Set on the new process after an update, to the version it replaced.
pub const RESTARTED_ENV: &str = "STELLARIS_OVERSEER_RESTARTED";
/// How often the dashboard asks GitHub.
pub const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);
/// The project on GitHub.
pub const REPO: &str = "U-LF/Stellaris-Overseer";

// ------------------------------------------------------------------ versions

/// A release version: `1.2.0`, `v1.2` (= 1.2.0) or `2.0.0-beta`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub nums: [u64; 3],
    pub pre: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim();
        let s = s
            .strip_prefix('v')
            .or_else(|| s.strip_prefix('V'))
            .unwrap_or(s);
        let s = s.split('+').next()?;
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p.to_string())),
            Some(_) => return None,
            None => (s, None),
        };
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() > 3 {
            return None;
        }
        let mut nums = [0u64; 3];
        for (i, p) in parts.iter().enumerate() {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            nums[i] = p.parse().ok()?;
        }
        Some(Version { nums, pre })
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        self.nums
            .cmp(&o.nums)
            .then_with(|| match (&self.pre, &o.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.nums;
        write!(f, "{a}.{b}.{c}")?;
        if let Some(p) = &self.pre {
            write!(f, "-{p}")?;
        }
        Ok(())
    }
}

/// True when `candidate` is a newer version than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (Version::parse(candidate), Version::parse(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

// ------------------------------------------------------------------ releases

/// A published release, as the dashboard shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    /// "1.2.1"
    pub version: String,
    pub tag: String,
    pub name: String,
    /// The release notes (Markdown).
    pub notes: String,
    /// The release's page on GitHub.
    pub url: String,
    /// "2026-12-20T10:00:00Z"
    pub published: String,
    /// The download for this system, if the release has one.
    pub asset: Option<Asset>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub url: String,
    /// Lower-case hex SHA-256 as GitHub lists it for the file.
    pub sha256: Option<String>,
}

/// The name of this system's download in a release, or None when releases have none.
/// The macOS download is a zip (a bare program loses its executable mark when a
/// browser downloads it); the update unpacks it.
pub fn platform_asset() -> Option<&'static str> {
    if cfg!(windows) {
        Some("stellaris-overseer.exe")
    } else if cfg!(target_os = "macos") {
        Some("stellaris-overseer-macos.zip")
    } else {
        None
    }
}

/// The program inside a zipped download, which holds nothing else.
pub const ZIPPED_PROGRAM: &str = "stellaris-overseer";

/// The largest program a zipped download may unpack to. Releases are far smaller;
/// this only stops a damaged zip from filling the disk.
const MAX_PROGRAM: u64 = 512 * 1024 * 1024;

/// This system's name, for messages.
fn system_name() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "this system"
    }
}

/// Where releases are read from. [`Feed::github`] in the program; tests use a local server.
#[derive(Clone, Debug)]
pub struct Feed {
    pub releases_url: String,
    /// Release pages and downloads must start with one of these.
    pub trusted: Vec<String>,
    pub https_only: bool,
}

impl Feed {
    pub fn github() -> Feed {
        Feed {
            releases_url: format!("https://api.github.com/repos/{REPO}/releases?per_page=20"),
            trusted: vec![format!("https://github.com/{REPO}/")],
            https_only: true,
        }
    }

    fn trusts(&self, url: &str) -> bool {
        self.trusted.iter().any(|t| url.starts_with(t.as_str()))
    }
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// "sha256:<64 hex>" -> the hex, lower case.
fn sha256_of(digest: Option<&str>) -> Option<String> {
    let hex = digest?.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

/// Published releases (no drafts or pre-releases) from GitHub's JSON, newest first.
pub fn parse_releases(json: &str, feed: &Feed, asset_name: Option<&str>) -> Result<Vec<Release>> {
    let list: Vec<GhRelease> =
        serde_json::from_str(json).context("GitHub's answer wasn't a list of releases")?;
    let mut out: Vec<(Version, Release)> = list
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease && feed.trusts(&r.html_url))
        .filter_map(|r| {
            let v = Version::parse(&r.tag_name)?;
            let asset = asset_name.and_then(|want| {
                r.assets
                    .iter()
                    .find(|a| a.name == want && feed.trusts(&a.browser_download_url))
                    .map(|a| Asset {
                        name: a.name.clone(),
                        size: a.size,
                        url: a.browser_download_url.clone(),
                        sha256: sha256_of(a.digest.as_deref()),
                    })
            });
            let rel = Release {
                version: v.to_string(),
                name: r
                    .name
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| r.tag_name.clone()),
                tag: r.tag_name,
                notes: r.body.unwrap_or_default(),
                url: r.html_url,
                published: r.published_at.unwrap_or_default(),
                asset,
            };
            Some((v, rel))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(out.into_iter().map(|(_, r)| r).collect())
}

/// The releases newer than `current`, newest first.
pub fn newer_than(releases: &[Release], current: &str) -> Vec<Release> {
    releases
        .iter()
        .filter(|r| is_newer(&r.version, current))
        .cloned()
        .collect()
}

fn agent(feed: &Feed, timeout: Duration) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .https_only(feed.https_only)
        .timeout_global(Some(timeout))
        .timeout_connect(Some(Duration::from_secs(15)))
        .user_agent(format!("stellaris-overseer/{VERSION}"))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

/// A short, plain message for a failed request.
fn friendly(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::StatusCode(403 | 429) => {
            anyhow!(
                "GitHub is limiting requests from your network for now; the next check tries again"
            )
        }
        ureq::Error::StatusCode(c) => anyhow!("GitHub answered with error {c}"),
        ureq::Error::Timeout(_) => anyhow!("GitHub didn't answer in time"),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => {
            anyhow!("couldn't reach GitHub. Are you offline?")
        }
        other => anyhow!("couldn't talk to GitHub ({other})"),
    }
}

/// Asks the feed for its releases: published ones, newest first.
pub fn check(feed: &Feed) -> Result<Vec<Release>> {
    check_for(feed, platform_asset())
}

fn check_for(feed: &Feed, asset_name: Option<&str>) -> Result<Vec<Release>> {
    let agent = agent(feed, Duration::from_secs(20));
    let mut resp = agent
        .get(&feed.releases_url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(friendly)?;
    let text = resp
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(friendly)?;
    parse_releases(&text, feed, asset_name)
}

// ------------------------------------------------------------------ installing

/// The running program and the files an update uses next to it.
#[derive(Clone, Debug)]
pub struct Paths {
    pub exe: PathBuf,
    /// Where the new program goes: `<name>.new.exe` (`<name>.new` on macOS).
    pub new: PathBuf,
    /// Where the replaced program goes: `<name>.old.exe` (`<name>.old` on macOS).
    pub old: PathBuf,
    /// Where a zipped download goes until it's unpacked to `new`: `<name>.new.zip`.
    pub zip: PathBuf,
    stem: String,
    ext: String,
}

impl Paths {
    pub fn for_exe(exe: &Path) -> Paths {
        let dir = exe.parent().unwrap_or(Path::new("."));
        let stem = exe
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("stellaris-overseer")
            .to_string();
        let ext = exe
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        Paths {
            exe: exe.to_path_buf(),
            new: dir.join(format!("{stem}.new{ext}")),
            old: dir.join(format!("{stem}.old{ext}")),
            zip: dir.join(format!("{stem}.new.zip")),
            stem,
            ext,
        }
    }

    /// The paths for this running program.
    pub fn current() -> Result<Paths> {
        let exe = std::env::current_exe().context("finding the program's own file")?;
        // Started through a symlink (one in ~/bin, say), macOS gives the link's path:
        // an update must replace the program the link points to, not the link.
        #[cfg(unix)]
        let exe = fs::canonicalize(&exe).unwrap_or(exe);
        Ok(Paths::for_exe(&exe))
    }

    fn dir(&self) -> &Path {
        self.exe.parent().unwrap_or(Path::new("."))
    }

    /// `<name>.old.exe` and `<name>.old-<n>.exe` (on macOS `<name>.old` and
    /// `<name>.old-<n>`) left by earlier updates.
    fn leftovers(&self) -> Vec<PathBuf> {
        let Ok(rd) = fs::read_dir(self.dir()) else {
            return Vec::new();
        };
        let head = format!("{}.old", self.stem);
        rd.flatten()
            .map(|e| e.path())
            .filter(|p| {
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                    return false;
                };
                let Some(mid) = name
                    .strip_prefix(head.as_str())
                    .and_then(|r| r.strip_suffix(self.ext.as_str()))
                else {
                    return false;
                };
                mid.is_empty()
                    || mid
                        .strip_prefix('-')
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            })
            .collect()
    }
}

/// Why this copy can't install `release` itself, or None when it can.
pub fn blocker(paths: &Paths, release: &Release) -> Option<String> {
    if !RELEASE_BUILD {
        return Some(
            "This copy was built from source, so it doesn't update itself. Pull the new version and build it again."
                .into(),
        );
    }
    if platform_asset().is_none() {
        return Some(
            "There's no ready-made download for this system yet. Build the new version from source."
                .into(),
        );
    }
    let Some(asset) = &release.asset else {
        return Some(format!(
            "Release {} has no download for {}.",
            release.version,
            system_name()
        ));
    };
    if asset.sha256.is_none() {
        return Some(
            "GitHub didn't list a checksum for the download, so it can't be checked. Download it from the release page instead."
                .into(),
        );
    }
    if paths.exe.components().any(|c| c.as_os_str() == "target") {
        return Some(
            "This copy runs from a build folder (target), so it doesn't update itself.".into(),
        );
    }
    let probe = paths.dir().join(format!("{}.write-test", paths.stem));
    let writable = fs::write(&probe, b"").and_then(|_| fs::remove_file(&probe));
    if let Err(e) = writable {
        return Some(format!(
            "Can't write to the program's folder ({e}). Move {} to a folder of your own, such as Documents, or download the update from the release page.",
            paths.exe.file_name().and_then(|n| n.to_str()).unwrap_or("the program")
        ));
    }
    None
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Downloads `release`'s file and checks its size and SHA-256, then readies the
/// new program at `paths.new`: a zipped download (macOS) goes to `paths.zip` and is
/// unpacked from there. On macOS the program is made executable. `progress(done,
/// total)` is called as bytes arrive. Nothing is left behind on failure.
pub fn download(
    feed: &Feed,
    release: &Release,
    paths: &Paths,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let asset = release
        .asset
        .as_ref()
        .context("this release has no download for this system")?;
    let want = asset
        .sha256
        .as_deref()
        .context("GitHub listed no checksum to check the download against")?;
    if !feed.trusts(&asset.url) {
        bail!(
            "the download isn't on the project's GitHub page ({})",
            asset.url
        );
    }
    let zipped = asset.name.ends_with(".zip");
    let dest = if zipped { &paths.zip } else { &paths.new };
    let _ = fs::remove_file(&paths.new);
    let _ = fs::remove_file(&paths.zip);
    let res = (|| -> Result<()> {
        let agent = agent(feed, Duration::from_secs(15 * 60));
        let mut resp = agent.get(&asset.url).call().map_err(friendly)?;
        let mut body = resp.body_mut().as_reader();
        let mut file =
            fs::File::create(dest).with_context(|| format!("creating {}", dest.display()))?;
        let mut hash = Sha256::new();
        let mut done = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        progress(0, asset.size);
        loop {
            let n = body
                .read(&mut buf)
                .map_err(|e| anyhow!("the download stopped ({e})"))?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > asset.size {
                bail!(
                    "the download is bigger than GitHub said ({} bytes), so it wasn't installed",
                    asset.size
                );
            }
            hash.update(&buf[..n]);
            file.write_all(&buf[..n])
                .with_context(|| format!("writing {}", dest.display()))?;
            progress(done, asset.size);
        }
        file.sync_all().ok();
        drop(file);
        if done != asset.size {
            bail!(
                "the download stopped early ({done} of {} bytes)",
                asset.size
            );
        }
        if !hex(&hash.finalize()).eq_ignore_ascii_case(want) {
            bail!("the download doesn't match GitHub's checksum, so it wasn't installed");
        }
        if zipped {
            unzip_program(&paths.zip, &paths.new)?;
        }
        make_runnable(&paths.new)
    })();
    let _ = fs::remove_file(&paths.zip);
    if res.is_err() {
        let _ = fs::remove_file(&paths.new);
    }
    res
}

/// Unpacks [`ZIPPED_PROGRAM`] from the zip at `zip` to `out`. The zip has already
/// passed GitHub's checksum; the size and CRC checks here catch a release that
/// was zipped wrong.
fn unzip_program(zip: &Path, out: &Path) -> Result<()> {
    let file = fs::File::open(zip).with_context(|| format!("opening {}", zip.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| anyhow!("the download isn't a zip that can be read ({e})"))?;
    let mut entry = archive
        .by_name(ZIPPED_PROGRAM)
        .map_err(|_| anyhow!("the download doesn't hold {ZIPPED_PROGRAM}"))?;
    if !entry.is_file() {
        bail!("{ZIPPED_PROGRAM} in the download isn't a file");
    }
    let size = entry.size();
    if size > MAX_PROGRAM {
        bail!("{ZIPPED_PROGRAM} in the download is too big ({size} bytes)");
    }
    let mut dst = fs::File::create(out).with_context(|| format!("creating {}", out.display()))?;
    // reading to the end of the entry checks its CRC; one byte past its size
    // catches an entry that holds more than it says
    let got = std::io::copy(&mut (&mut entry).take(size + 1), &mut dst)
        .map_err(|e| anyhow!("unpacking the download failed ({e})"))?;
    if got != size {
        bail!("{ZIPPED_PROGRAM} in the download isn't the size the zip lists");
    }
    dst.sync_all().ok();
    Ok(())
}

/// Readies the new program to run. On macOS: executable, as the zip has it (files
/// are created without that mark), and without the quarantine mark. macOS doesn't
/// put that mark on a file this program downloads itself, but if it were there,
/// Gatekeeper would stop the unsigned program at the `--version` check.
fn make_runnable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .with_context(|| format!("making {} executable", path.display()))?;
    }
    #[cfg(target_os = "macos")]
    unquarantine(path);
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Removes macOS's quarantine mark from `path`, if it has one.
#[cfg(target_os = "macos")]
fn unquarantine(path: &Path) {
    use std::os::unix::ffi::OsStrExt as _;
    let Ok(p) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return;
    };
    // SAFETY: both arguments are NUL-terminated strings that outlive the call. A file
    // without the mark only makes the call fail, which is fine.
    unsafe {
        libc::removexattr(
            p.as_ptr(),
            c"com.apple.quarantine".as_ptr(),
            libc::XATTR_NOFOLLOW,
        );
    }
}

/// Runs the downloaded program with `--version` and checks it answers with `version`.
pub fn verify_runs(path: &Path, version: &str) -> Result<()> {
    let mut child = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("the new version wouldn't start")?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let mut out = String::new();
            if let Some(mut so) = child.stdout.take() {
                let _ = so.read_to_string(&mut out);
            }
            let says = out
                .split_whitespace()
                .any(|w| w.trim_start_matches('v') == version);
            if !status.success() || !says {
                bail!(
                    "the new version didn't start properly (it answered {:?})",
                    out.trim()
                );
            }
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            bail!("the new version didn't answer in time");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Puts `paths.new` in place of the running program, keeping the old one as `.old`.
pub fn swap(paths: &Paths) -> Result<()> {
    let mut old = paths.old.clone();
    if old.exists() && fs::remove_file(&old).is_err() {
        // still running from an earlier update: step around it
        old = paths
            .dir()
            .join(format!("{}.old-{}{}", paths.stem, now(), paths.ext));
    }
    fs::rename(&paths.exe, &old)
        .with_context(|| format!("moving {} aside", paths.exe.display()))?;
    if let Err(e) = fs::rename(&paths.new, &paths.exe) {
        return match fs::rename(&old, &paths.exe) {
            Ok(()) => Err(anyhow!("putting the new version in place failed ({e})")),
            Err(_) => Err(anyhow!(
                "putting the new version in place failed ({e}); the old version is now {}",
                old.display()
            )),
        };
    }
    Ok(())
}

/// Removes what earlier updates left next to the program. Returns the files it
/// couldn't remove yet (a replaced program that is still closing).
pub fn cleanup(paths: &Paths) -> Vec<PathBuf> {
    let _ = fs::remove_file(&paths.new);
    let _ = fs::remove_file(&paths.zip);
    paths
        .leftovers()
        .into_iter()
        .filter(|p| fs::remove_file(p).is_err() && p.exists())
        .collect()
}

/// Starts the program again with the same arguments, marked as restarted after an
/// update (and with `extra` environment variables for it to pick up where it was).
///
/// On Windows the new version starts as a new process that shares this one's
/// console, and this one then exits. On macOS it takes this process's place
/// (exec), so it keeps the Terminal window: Ctrl+C or closing the window still
/// stops it. A new process there would outlive the shell Terminal ran this one
/// in, and be left running with no window. There the call only returns if the
/// new version couldn't be started.
pub fn restart(paths: &Paths, from_version: &str, extra: &[(&str, String)]) -> Result<()> {
    #[cfg(windows)]
    stop_handing_down_handles();
    let mut cmd = Command::new(&paths.exe);
    cmd.args(std::env::args_os().skip(1))
        .env(RESTARTED_ENV, from_version);
    for (k, v) in extra {
        cmd.env(k, v);
    }
    #[cfg(unix)]
    {
        // Rust opens every file and socket close-on-exec, so the port and the
        // page's open connections are let go as the new version takes over.
        use std::os::unix::process::CommandExt as _;
        let e = cmd.exec();
        Err(e).with_context(|| format!("starting {}", paths.exe.display()))
    }
    #[cfg(not(unix))]
    {
        cmd.spawn()
            .with_context(|| format!("starting {}", paths.exe.display()))?;
        Ok(())
    }
}

/// Windows gives a new process every inheritable handle of the one that starts it,
/// and the web server's connections to the browser are inheritable. Without this the
/// new version would hold the page's open connections without ever answering or
/// closing them, and the page would wait on them instead of reloading into it.
/// The new process still gets the console: `Command` passes it fresh copies of the
/// standard handles.
#[cfg(windows)]
fn stop_handing_down_handles() {
    use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT};
    // Handle values are multiples of 4: this covers the first 65,536 open at once,
    // far more than the program ever has.
    for v in (4..0x4_0000usize).step_by(4) {
        // SAFETY: only clears the inherit flag; a value that isn't an open handle
        // just makes the call fail.
        unsafe {
            SetHandleInformation(v as HANDLE, HANDLE_FLAG_INHERIT, 0);
        }
    }
}

// ------------------------------------------------------------------ settings

/// What the dashboard does about new versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Check, and offer the update.
    #[default]
    Ask,
    /// Check, and install updates by itself.
    Auto,
    /// Never check.
    Off,
}

/// The update settings and the last check, kept between runs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub mode: Mode,
    /// When GitHub was last asked (seconds since 1970).
    pub checked: Option<u64>,
    /// What it answered: published releases, newest first.
    pub releases: Vec<Release>,
    /// The newest version whose notes were opened in the edition window.
    pub seen: Option<String>,
    /// A version that installed by itself before its notes were opened: the
    /// dashboard marks it until they are.
    pub fresh: Option<Fresh>,
}

/// An update that installed by itself, unseen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fresh {
    pub version: String,
    /// The version it replaced.
    pub from: String,
}

impl Saved {
    /// `%LOCALAPPDATA%\stellaris-overseer\update.json` (on macOS in ~/Library/Application Support).
    pub fn path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|d| d.join("stellaris-overseer").join("update.json"))
    }

    pub fn load_from(path: &Path) -> Saved {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn store_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)
            .with_context(|| format!("writing {}", tmp.display()))?;
        fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
        Ok(())
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_order() {
        let v = |s| Version::parse(s).unwrap();
        assert_eq!(v("v1").to_string(), "1.0.0");
        assert_eq!(v("1.2").to_string(), "1.2.0");
        assert_eq!(v("V2.0.0-beta").to_string(), "2.0.0-beta");
        assert_eq!(v("1.2.3+build5").to_string(), "1.2.3");
        for bad in ["", "v", "1.2.3.4", "1..2", "1.x", "1.2-", "latest"] {
            assert!(Version::parse(bad).is_none(), "{bad:?} should not parse");
        }
        assert!(v("1.2.10") > v("1.2.9"));
        assert!(v("1.10.0") > v("1.9.9"));
        assert!(v("2.0.0") > v("2.0.0-beta"));
        assert!(v("2.0.0-rc") > v("2.0.0-beta"));
        assert!(is_newer("v1.2.1", "1.2.0"));
        assert!(!is_newer("1.2.0", "1.2.0"));
        assert!(!is_newer("1.1.9", "1.2.0"));
        assert!(!is_newer("nonsense", "1.2.0"));
    }

    fn feed() -> Feed {
        Feed {
            releases_url: String::new(),
            trusted: vec!["https://github.com/U-LF/Stellaris-Overseer/".into()],
            https_only: true,
        }
    }

    const SAMPLE: &str = r####"[
      {"tag_name":"v1.3.0-beta","name":"v1.3.0-beta","body":"","html_url":"https://github.com/U-LF/Stellaris-Overseer/releases/tag/v1.3.0-beta","published_at":"2026-12-22T00:00:00Z","draft":false,"prerelease":true,"assets":[]},
      {"tag_name":"v1.2.1","name":"","body":"### Fixes\n- One","html_url":"https://github.com/U-LF/Stellaris-Overseer/releases/tag/v1.2.1","published_at":"2026-12-20T00:00:00Z","draft":false,"prerelease":false,
       "assets":[{"name":"stellaris-overseer.exe","size":10,"browser_download_url":"https://github.com/U-LF/Stellaris-Overseer/releases/download/v1.2.1/stellaris-overseer.exe","digest":"sha256:6CF0861711AE6D02B303A49B975211ADB727F41295D67EA6C482B42DEDCBBD85"},
                 {"name":"notes.txt","size":3,"browser_download_url":"https://github.com/U-LF/Stellaris-Overseer/releases/download/v1.2.1/notes.txt","digest":null}]},
      {"tag_name":"v1.10.0","name":"Ten","body":null,"html_url":"https://github.com/U-LF/Stellaris-Overseer/releases/tag/v1.10.0","published_at":null,"draft":false,"prerelease":false,
       "assets":[{"name":"stellaris-overseer.exe","size":10,"browser_download_url":"https://evil.example/x.exe","digest":"sha256:00"}]},
      {"tag_name":"v9.0.0","name":"Draft","body":"","html_url":"https://github.com/U-LF/Stellaris-Overseer/releases/tag/v9","draft":true,"prerelease":false,"assets":[]},
      {"tag_name":"v8.0.0","name":"Elsewhere","body":"","html_url":"https://github.com/someone/else/releases/tag/v8","draft":false,"prerelease":false,"assets":[]},
      {"tag_name":"not-a-version","html_url":"https://github.com/U-LF/Stellaris-Overseer/releases/tag/x","assets":[]}
    ]"####;

    #[test]
    fn releases_are_filtered_sorted_and_checked() {
        let rs = parse_releases(SAMPLE, &feed(), Some("stellaris-overseer.exe")).unwrap();
        let vs: Vec<&str> = rs.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(
            vs,
            ["1.10.0", "1.2.1"],
            "no drafts, pre-releases, other repos or bad tags; newest first"
        );
        assert!(
            rs[0].asset.is_none(),
            "a download outside the project's GitHub page is ignored"
        );
        let a = rs[1].asset.as_ref().unwrap();
        assert_eq!(
            a.sha256.as_deref(),
            Some("6cf0861711ae6d02b303a49b975211adb727f41295d67ea6c482b42dedcbbd85")
        );
        assert_eq!(rs[1].name, "v1.2.1", "an empty name falls back to the tag");
        assert_eq!(rs[0].notes, "");
        let newer = newer_than(&rs, "1.2.1");
        assert_eq!(newer.len(), 1);
        assert_eq!(newer[0].version, "1.10.0");
        assert!(newer_than(&rs, "1.10.0").is_empty());
        assert!(parse_releases("{\"message\":\"Not Found\"}", &feed(), None).is_err());
    }

    #[test]
    fn digests_must_be_sha256() {
        assert_eq!(sha256_of(Some("sha256:00")), None);
        assert_eq!(
            sha256_of(Some(
                "md5:6cf0861711ae6d02b303a49b975211adb727f41295d67ea6c482b42dedcbbd85"
            )),
            None
        );
        assert_eq!(sha256_of(None), None);
    }

    #[test]
    fn swap_and_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("stellaris-overseer.exe");
        let p = Paths::for_exe(&exe);
        assert_eq!(p.new, dir.path().join("stellaris-overseer.new.exe"));
        assert_eq!(p.old, dir.path().join("stellaris-overseer.old.exe"));
        fs::write(&exe, "old").unwrap();
        fs::write(&p.new, "new").unwrap();
        fs::write(&p.old, "older").unwrap();
        swap(&p).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(&p.old).unwrap(), "old");
        assert!(!p.new.exists());

        // a failed swap puts the old program back
        fs::remove_file(&p.old).unwrap();
        assert!(swap(&p).is_err(), "no .new file to put in place");
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");

        // cleanup takes only what updates leave behind
        for n in [
            "stellaris-overseer.old.exe",
            "stellaris-overseer.old-17.exe",
            "stellaris-overseer.new.exe",
            "stellaris-overseer.old-x.exe",
            "stellaris-overseer.older.exe",
            "notes.old.exe",
        ] {
            fs::write(dir.path().join(n), "x").unwrap();
        }
        assert!(cleanup(&p).is_empty());
        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "notes.old.exe",
                "stellaris-overseer.exe",
                "stellaris-overseer.old-x.exe",
                "stellaris-overseer.older.exe"
            ]
        );
    }

    #[test]
    fn saved_settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("update.json");
        assert_eq!(Saved::load_from(&path), Saved::default());
        let s = Saved {
            mode: Mode::Auto,
            checked: Some(42),
            releases: parse_releases(SAMPLE, &feed(), None).unwrap(),
            seen: Some("1.3.0".into()),
            fresh: Some(Fresh {
                version: "1.3.0".into(),
                from: "1.2.0".into(),
            }),
        };
        s.store_to(&path).unwrap();
        assert_eq!(Saved::load_from(&path), s);
        fs::write(&path, r#"{"mode":"auto","checked":7}"#).unwrap();
        let old = Saved::load_from(&path);
        assert_eq!(
            (old.mode, old.checked, old.seen, old.fresh),
            (Mode::Auto, Some(7), None, None),
            "a file from before seen/fresh existed still loads"
        );
        fs::write(&path, "not json").unwrap();
        assert_eq!(
            Saved::load_from(&path),
            Saved::default(),
            "a damaged file starts over"
        );
    }

    /// A local stand-in for GitHub: `/releases` lists one release whose file is
    /// `body`, listed with `size` and `sha`; anything else answers 404.
    fn fake_github(body: Vec<u8>, size: usize, sha: String) -> Feed {
        fake_github_as("stellaris-overseer.exe", body, size, sha)
    }

    /// [`fake_github`] with the release's file named `name`.
    fn fake_github_as(name: &str, body: Vec<u8>, size: usize, sha: String) -> Feed {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let base = format!("http://127.0.0.1:{port}");
        let list = format!(
            r#"[{{"tag_name":"v9.1.0","name":"Nine","body":"notes","html_url":"{base}/releases/tag/v9.1.0","published_at":"2026-12-20T00:00:00Z","draft":false,"prerelease":false,
                "assets":[{{"name":"{name}","size":{size},"browser_download_url":"{base}/download/{name}","digest":"sha256:{sha}"}}]}}]"#
        );
        let file_url = format!("/download/{name}");
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                let r = match req.url() {
                    "/releases" => tiny_http::Response::from_data(list.clone().into_bytes()),
                    u if u == file_url => tiny_http::Response::from_data(body.clone()),
                    _ => tiny_http::Response::from_data(b"nope".to_vec()).with_status_code(404),
                };
                let _ = req.respond(r);
            }
        });
        Feed {
            releases_url: format!("{base}/releases"),
            trusted: vec![format!("{base}/")],
            https_only: false,
        }
    }

    #[test]
    fn checks_and_downloads_from_a_feed() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::for_exe(&dir.path().join("stellaris-overseer.exe"));
        let file = b"MZ pretend program".to_vec();
        let sha = hex(&Sha256::digest(&file));
        let get = |feed: &Feed| {
            check_for(feed, Some("stellaris-overseer.exe"))
                .unwrap()
                .remove(0)
        };

        // the right file: kept, with progress up to its size
        let feed = fake_github(file.clone(), file.len(), sha.clone());
        let rel = get(&feed);
        assert_eq!(rel.version, "9.1.0");
        let mut last = (0, 0);
        download(&feed, &rel, &p, &mut |d, t| last = (d, t)).unwrap();
        assert_eq!(fs::read(&p.new).unwrap(), file);
        assert_eq!(last, (file.len() as u64, file.len() as u64));

        // a wrong checksum, too many bytes, too few bytes: nothing is kept
        for (size, sha, says) in [
            (file.len(), "0".repeat(64), "checksum"),
            (file.len() - 3, sha.clone(), "bigger"),
            (file.len() + 3, sha.clone(), "early"),
        ] {
            let feed = fake_github(file.clone(), size, sha);
            let err = download(&feed, &get(&feed), &p, &mut |_, _| {})
                .unwrap_err()
                .to_string();
            assert!(err.contains(says), "{err}");
            assert!(!p.new.exists(), "a failed download is removed");
        }

        // GitHub errors come back as plain words
        let mut feed = fake_github(file.clone(), file.len(), sha);
        feed.releases_url = feed.releases_url.replace("/releases", "/missing");
        let err = check(&feed).unwrap_err().to_string();
        assert!(err.contains("error 404"), "{err}");

        // a download outside the trusted address is refused before any request
        let mut feed2 = feed.clone();
        feed2.trusted = vec!["https://github.com/U-LF/Stellaris-Overseer/".into()];
        let rel2 = Release {
            asset: rel.asset.clone(),
            ..rel
        };
        assert!(download(&feed2, &rel2, &p, &mut |_, _| {})
            .unwrap_err()
            .to_string()
            .contains("isn't on the project's GitHub page"));
    }

    #[test]
    fn blocked_without_a_download_or_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::for_exe(&dir.path().join("stellaris-overseer.exe"));
        let name = platform_asset().unwrap_or("stellaris-overseer.exe");
        let mut r = parse_releases(
            &SAMPLE.replace("stellaris-overseer.exe", name),
            &feed(),
            Some(name),
        )
        .unwrap()
        .remove(1);
        assert_eq!(r.asset.as_ref().map(|a| a.name.as_str()), Some(name));
        let why = |r: &Release| blocker(&p, r).unwrap_or_default();
        if !RELEASE_BUILD {
            assert!(why(&r).contains("built from source"));
            return;
        }
        if platform_asset().is_none() {
            assert!(why(&r).contains("no ready-made download"));
            return;
        }
        assert!(blocker(&p, &r).is_none());
        r.asset.as_mut().unwrap().sha256 = None;
        assert!(why(&r).contains("checksum"));
        r.asset = None;
        assert!(why(&r).contains(&format!("no download for {}", system_name())));
    }

    #[test]
    fn windows_and_macos_have_a_download() {
        let want = if cfg!(windows) {
            Some("stellaris-overseer.exe")
        } else if cfg!(target_os = "macos") {
            Some("stellaris-overseer-macos.zip")
        } else {
            None
        };
        assert_eq!(platform_asset(), want);
    }

    /// A zip like the release workflow's: `entries` as (name, content), deflated
    /// and marked executable as `zip -X` keeps them.
    fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
        zipped_as(zip::CompressionMethod::Deflated, entries)
    }

    fn zipped_as(method: zip::CompressionMethod, entries: &[(&str, &[u8])]) -> Vec<u8> {
        use zip::write::SimpleFileOptions;
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = SimpleFileOptions::default()
            .compression_method(method)
            .unix_permissions(0o755);
        for (name, data) in entries {
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn downloads_and_unpacks_a_zip() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::for_exe(&dir.path().join("stellaris-overseer"));
        assert_eq!(p.zip, dir.path().join("stellaris-overseer.new.zip"));
        let name = "stellaris-overseer-macos.zip";
        let program = b"\xcf\xfa\xed\xfe pretend program ".repeat(5000);
        let get = |feed: &Feed| check_for(feed, Some(name)).unwrap().remove(0);
        let serve = |zip: Vec<u8>| {
            let sha = hex(&Sha256::digest(&zip));
            fake_github_as(name, zip.clone(), zip.len(), sha)
        };

        // the program is unpacked to .new, ready to run; the zip is gone
        let zip = zipped(&[(ZIPPED_PROGRAM, &program)]);
        let feed = serve(zip.clone());
        let rel = get(&feed);
        assert_eq!(rel.asset.as_ref().unwrap().name, name);
        let mut last = (0, 0);
        download(&feed, &rel, &p, &mut |d, t| last = (d, t)).unwrap();
        assert_eq!(fs::read(&p.new).unwrap(), program);
        assert_eq!(
            last,
            (zip.len() as u64, zip.len() as u64),
            "progress counts the zip"
        );
        assert!(!p.zip.exists(), "the zip is removed once unpacked");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&p.new).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755, "the new program is executable");
        }

        // a zip that passes the checksum but isn't right: nothing is kept
        for (zip, says) in [
            (
                zipped(&[("something-else", b"x")]),
                "doesn't hold stellaris-overseer",
            ),
            (b"PK not really a zip".to_vec(), "isn't a zip"),
        ] {
            let feed = serve(zip);
            let err = download(&feed, &get(&feed), &p, &mut |_, _| {})
                .unwrap_err()
                .to_string();
            assert!(err.contains(says), "{err}");
            assert!(!p.new.exists() && !p.zip.exists(), "nothing is left behind");
        }

        // a zip that doesn't match the checksum is never unpacked
        let zip = zipped(&[(ZIPPED_PROGRAM, &program)]);
        let feed = fake_github_as(name, zip.clone(), zip.len(), "0".repeat(64));
        let err = download(&feed, &get(&feed), &p, &mut |_, _| {})
            .unwrap_err()
            .to_string();
        assert!(err.contains("checksum"), "{err}");
        assert!(!p.new.exists() && !p.zip.exists());

        // a damaged program inside the zip (stored, so the byte lands in the
        // program itself) fails its CRC
        let mut zip = zipped_as(
            zip::CompressionMethod::Stored,
            &[(ZIPPED_PROGRAM, &program)],
        );
        zip[30 + ZIPPED_PROGRAM.len() + 100] ^= 0xff;
        let feed = serve(zip);
        let err = download(&feed, &get(&feed), &p, &mut |_, _| {})
            .unwrap_err()
            .to_string();
        assert!(err.contains("unpacking the download failed"), "{err}");
        assert!(!p.new.exists() && !p.zip.exists());
    }

    #[test]
    fn swap_and_cleanup_without_an_extension() {
        // the macOS program has no extension: stellaris-overseer.new / .old
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("stellaris-overseer");
        let p = Paths::for_exe(&exe);
        assert_eq!(p.new, dir.path().join("stellaris-overseer.new"));
        assert_eq!(p.old, dir.path().join("stellaris-overseer.old"));
        fs::write(&exe, "old").unwrap();
        fs::write(&p.new, "new").unwrap();
        swap(&p).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(&p.old).unwrap(), "old");

        for n in [
            "stellaris-overseer.old-17",
            "stellaris-overseer.new.zip",
            "stellaris-overseer.new",
            "stellaris-overseer.old-x",
            "stellaris-overseer.older",
            "stellaris-overseer.old.zip",
            "stellaris-overseer-macos.zip",
        ] {
            fs::write(dir.path().join(n), "x").unwrap();
        }
        assert!(cleanup(&p).is_empty());
        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "stellaris-overseer",
                "stellaris-overseer-macos.zip",
                "stellaris-overseer.old-x",
                "stellaris-overseer.old.zip",
                "stellaris-overseer.older",
            ]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_quarantine_mark_is_removed() {
        use std::os::unix::ffi::OsStrExt as _;
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("stellaris-overseer.new");
        fs::write(&f, "program").unwrap();
        let p = std::ffi::CString::new(f.as_os_str().as_bytes()).unwrap();
        let name = c"com.apple.quarantine";
        let has_mark = || {
            // SAFETY: NUL-terminated strings; a null buffer only asks for the size.
            unsafe { libc::getxattr(p.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0, 0, 0) >= 0 }
        };
        let value = b"0083;676f1a00;Safari;";
        // SAFETY: NUL-terminated strings and a buffer of the given length.
        let set = unsafe {
            libc::setxattr(
                p.as_ptr(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
                0,
            )
        };
        assert_eq!(set, 0, "setting the mark for the test");
        assert!(has_mark());
        make_runnable(&f).unwrap();
        assert!(!has_mark(), "the mark is gone");
        make_runnable(&f).unwrap();
        assert!(!has_mark(), "a file without the mark is fine too");
    }
}
