//! The file a campaign's history is kept in: one JSON value per line, only ever
//! added to. A line that can't be read (a power cut in the middle of writing)
//! costs that line and nothing else.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context as _, Result};
use serde::{Deserialize, Serialize};
use stellaris_save::SaveFileInfo;

use crate::{day, Capture, Event, Point, RECORD_VERSION};

/// The layout of the file. A file with a higher number is left alone.
const FORMAT: u32 = 1;

/// A save file as it was when it was read. The game reuses autosave names, so
/// the time and size are part of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileRef {
    pub name: String,
    /// Last changed, seconds since 1970.
    pub saved: u64,
    pub size: u64,
}

impl From<&SaveFileInfo> for FileRef {
    fn from(i: &SaveFileInfo) -> Self {
        FileRef {
            name: i
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            saved: secs(i.modified),
            size: i.size,
        }
    }
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Head {
    pub format: u32,
    /// The galaxy's own id, or the save folder's name when a save has none.
    pub id: String,
    pub folder: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Out<'a> {
    Campaign(&'a Head),
    Event(&'a Event),
    Point(OutPoint<'a>),
    /// Another file with exactly the same game in it.
    Same(Same),
}

#[derive(Serialize)]
struct OutPoint<'a> {
    id: &'a str,
    version: u32,
    file: &'a FileRef,
    date: &'a str,
    log: &'a BTreeMap<u64, String>,
    /// The figures: JSON, compressed ([`pack`]).
    data: String,
}

#[derive(Serialize, Deserialize)]
struct Same {
    point: String,
    version: u32,
    file: FileRef,
}

/// A line as it is read back: of a point only what is needed to place it.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum In {
    Campaign(Head),
    Event(Event),
    Point(InPoint),
    Same(Same),
}

#[derive(Deserialize)]
struct InPoint {
    id: String,
    version: u32,
    file: FileRef,
    date: String,
    #[serde(default)]
    log: BTreeMap<u64, String>,
}

/// A recorded save, without its figures (those stay in the file).
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub id: String,
    pub version: u32,
    pub date: String,
    pub day: i64,
    /// Every file it was seen in, by when they were written.
    pub saved: u64,
    pub file: FileRef,
    pub log: BTreeMap<u64, String>,
    at: (u64, usize),
}

/// What [`Store::add`] did with a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    New,
    /// The same game was already recorded from another file.
    Same,
    /// This very file was already recorded.
    Known,
}

pub struct Store {
    path: PathBuf,
    head: Head,
    /// The file has its campaign line.
    headed: bool,
    pub(crate) entries: Vec<Entry>,
    pub(crate) events: HashMap<String, Event>,
    /// Entry before it + entry's content → id, to follow a log without rehashing it all.
    by_content: HashMap<(u64, String), Vec<String>>,
    /// Every file seen: the version that read it and the point it became.
    files: HashMap<FileRef, (u32, String)>,
    /// How much of the file has been read.
    len: u64,
    /// Lines that could not be read.
    pub damaged: usize,
}

/// FNV-1a, 64 bit: the same in every version of the app and on every system,
/// which the standard library's hasher does not promise.
///
/// 48 bits: a long game has some thousands of entries, so two sharing an id is
/// out of the question, and every save lists some forty of them.
fn hash(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain([0xff]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{:012x}", (h ^ (h >> 48)) & 0xffff_ffff_ffff)
}

/// What an event says, without the names (those can change with the language or mods).
fn content(e: &Event) -> String {
    let mut s = format!("{}|{}|{}", e.country, e.date, e.what);
    for t in &e.about {
        s.push_str(&format!("|{}:{}", t.kind, t.id));
    }
    s
}

/// A file name that works everywhere, from the save folder's name.
fn safe(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    if t.is_empty() {
        "campaign".into()
    } else {
        t
    }
}

/// The campaign line: the first one, unless that was damaged and written again.
fn read_head(path: &Path) -> Option<Head> {
    use std::io::BufRead as _;
    let mut f = std::io::BufReader::new(File::open(path).ok()?);
    let mut line = Vec::new();
    while f.read_until(b'\n', &mut line).ok()? > 0 {
        if line.starts_with(br#"{"campaign""#) {
            if let Ok(In::Campaign(h)) = serde_json::from_slice(&line) {
                return Some(h);
            }
        }
        line.clear();
    }
    None
}

impl Store {
    /// The history of the campaign `id`, or a new, empty one. Nothing is
    /// written until the first save is added.
    pub fn open(dir: &Path, id: &str, folder: &str, name: &str) -> Result<Store> {
        let found = Self::list(dir)
            .into_iter()
            .find(|(_, h)| h.id == id)
            .map(|(p, _)| p);
        let path = found.unwrap_or_else(|| {
            let tag: String = hash(&[id]).chars().take(8).collect();
            dir.join(format!("{}_{tag}.jsonl", safe(folder)))
        });
        let mut s = Store {
            path,
            head: Head {
                format: FORMAT,
                id: id.to_string(),
                folder: folder.to_string(),
                name: name.to_string(),
            },
            headed: false,
            entries: Vec::new(),
            events: HashMap::new(),
            by_content: HashMap::new(),
            files: HashMap::new(),
            len: 0,
            damaged: 0,
        };
        s.refresh()?;
        Ok(s)
    }

    /// The histories whose saves came from the folder `folder` (one, unless
    /// saves of several campaigns were put together).
    pub fn of_folder(dir: &Path, folder: &str) -> Vec<Store> {
        Self::list(dir)
            .into_iter()
            .filter(|(_, h)| h.folder == folder)
            .filter_map(|(p, h)| {
                Self::open(dir, &h.id, &h.folder, &h.name)
                    .map_err(|e| tracing::warn!("history {}: {e:#}", p.display()))
                    .ok()
            })
            .collect()
    }

    fn list(dir: &Path) -> Vec<(PathBuf, Head)> {
        let Ok(rd) = fs::read_dir(dir) else {
            return Vec::new();
        };
        rd.flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|p| read_head(&p).map(|h| (p, h)))
            .collect()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn id(&self) -> &str {
        &self.head.id
    }
    /// How many saves are recorded.
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// How long the file is. It only ever grows, so a new size means something new.
    pub fn size(&self) -> u64 {
        self.len
    }

    /// Whether this file needs no reading: it is recorded, by this version or a newer one.
    pub fn knows(&self, f: &FileRef) -> bool {
        self.files.get(f).is_some_and(|(v, _)| *v >= RECORD_VERSION)
    }

    /// Whether this file is in the history, whichever version read it.
    pub fn has(&self, f: &FileRef) -> bool {
        self.files.contains_key(f)
    }

    /// Reads what was added to the file since the last time (another window of
    /// the app may be recording too).
    pub fn refresh(&mut self) -> Result<()> {
        let mut f = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.forget();
                return Ok(());
            }
            Err(e) => return Err(e).with_context(|| format!("opening {}", self.path.display())),
        };
        let size = f.metadata()?.len();
        if size < self.len {
            self.forget();
        }
        if size == self.len {
            return Ok(());
        }
        f.seek(SeekFrom::Start(self.len))?;
        let mut new = Vec::with_capacity((size - self.len) as usize);
        f.take(size - self.len).read_to_end(&mut new)?;
        // a last line without its end is still being written, or was cut off
        let end = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let mut at = self.len;
        for line in new[..end].split_inclusive(|b| *b == b'\n') {
            self.take(line, at)?;
            at += line.len() as u64;
        }
        self.len = at;
        Ok(())
    }

    fn forget(&mut self) {
        self.entries.clear();
        self.events.clear();
        self.by_content.clear();
        self.files.clear();
        self.len = 0;
        self.headed = false;
        self.damaged = 0;
    }

    fn take(&mut self, line: &[u8], at: u64) -> Result<()> {
        if line.iter().all(u8::is_ascii_whitespace) {
            return Ok(());
        }
        match serde_json::from_slice::<In>(line) {
            Ok(In::Campaign(h)) => {
                if h.format > FORMAT {
                    bail!(
                        "{} was written by a newer version of Stellaris Overseer",
                        self.path.display()
                    );
                }
                self.head = h;
                self.headed = true;
            }
            Ok(In::Event(e)) => self.learn(e),
            Ok(In::Point(p)) => {
                self.saw(&p.file, p.version, &p.id);
                let Some(day) = day(&p.date) else {
                    self.damaged += 1;
                    return Ok(());
                };
                let e = Entry {
                    id: p.id,
                    version: p.version,
                    date: p.date,
                    day,
                    saved: p.file.saved,
                    file: p.file,
                    log: p.log,
                    at: (at, line.len()),
                };
                // the same save read again by a newer version replaces what the older one kept
                match self
                    .entries
                    .iter_mut()
                    .find(|x| x.id == e.id || x.file == e.file)
                {
                    Some(x) if x.version <= e.version => *x = e,
                    Some(_) => {}
                    None => self.entries.push(e),
                }
            }
            Ok(In::Same(s)) => {
                self.saw(&s.file, s.version, &s.point);
                if let Some(x) = self.entries.iter_mut().find(|x| x.id == s.point) {
                    x.saved = x.saved.max(s.file.saved);
                }
            }
            // a kind of line added by a newer version is no damage
            Err(_) if serde_json::from_slice::<serde::de::IgnoredAny>(line).is_ok() => {}
            Err(_) => self.damaged += 1,
        }
        Ok(())
    }

    fn saw(&mut self, f: &FileRef, version: u32, point: &str) {
        let known = self.files.get(f).map_or(0, |(v, _)| *v);
        if version >= known {
            self.files.insert(f.clone(), (version, point.to_string()));
        }
    }

    /// The point a file became.
    pub(crate) fn point_of(&self, f: &FileRef) -> Option<&str> {
        self.files.get(f).map(|(_, p)| p.as_str())
    }

    fn learn(&mut self, e: Event) {
        if self.events.contains_key(&e.id) {
            return;
        }
        self.by_content
            .entry((e.country, content(&e)))
            .or_default()
            .push(e.id.clone());
        self.events.insert(e.id.clone(), e);
    }

    /// Gives a country's log its ids. Should the game ever drop the oldest
    /// entries of a long log, it is picked up where the recorded one has them.
    fn number(&self, log: &mut [Event]) {
        let Some(first) = log.first() else { return };
        let c = content(first);
        let mut prev: Option<String> = None;
        if !self.events.contains_key(&hash(&["", &c])) {
            let spots = self.by_content.get(&(first.country, c));
            prev = spots.and_then(|ids| {
                let follows = |id: &&String| {
                    log.get(1)
                        .is_none_or(|n| self.events.contains_key(&hash(&[id, &content(n)])))
                };
                let id = ids.iter().find(follows).or(ids.first())?;
                self.events.get(id)?.prev.clone()
            });
        }
        for e in log {
            e.id = hash(&[prev.as_deref().unwrap_or(""), &content(e)]);
            e.prev = prev;
            prev = Some(e.id.clone());
        }
    }

    /// Records a save. Everything new goes to the end of the file in one write.
    pub fn add(&mut self, file: &FileRef, mut cap: Capture) -> Result<Added> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        // one window of the app writes at a time. The lock is a file of its own:
        // Windows lets nobody read a locked file
        let lock = self.path.with_extension("lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock)
            .with_context(|| format!("opening {}", lock.display()))?;
        lock.lock().context("waiting for another window")?;
        self.refresh()?;
        if self.knows(file) {
            return Ok(Added::Known);
        }

        let mut f = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)
            .with_context(|| format!("opening {}", self.path.display()))?;
        let mut out = Vec::new();
        let size = f.metadata()?.len();
        if size > self.len {
            // the last line was cut off: end it, so the next one stands alone
            out.push(b'\n');
        }
        if !self.headed {
            line(&mut out, &Out::Campaign(&self.head))?;
        }
        let mut fresh: HashSet<String> = HashSet::new();
        for (country, log) in cap.logs.iter_mut() {
            self.number(log);
            for e in log.iter() {
                if !self.events.contains_key(&e.id) && fresh.insert(e.id.clone()) {
                    line(&mut out, &Out::Event(e))?;
                }
            }
            // a country with nothing in its log is noted as well: it was there
            let last = log.last().map(|e| e.id.clone()).unwrap_or_default();
            cap.point.log.insert(*country, last);
        }
        let data = serde_json::to_string(&cap.point)?;
        let id = {
            let mut parts = vec![cap.point.date.as_str(), data.as_str()];
            parts.extend(cap.point.log.values().map(String::as_str));
            hash(&parts)
        };
        let same = self
            .entries
            .iter()
            .any(|e| e.id == id && e.version >= RECORD_VERSION);
        if same {
            line(
                &mut out,
                &Out::Same(Same {
                    point: id,
                    version: RECORD_VERSION,
                    file: file.clone(),
                }),
            )?;
        } else {
            line(
                &mut out,
                &Out::Point(OutPoint {
                    id: &id,
                    version: RECORD_VERSION,
                    file,
                    date: &cap.point.date,
                    log: &cap.point.log,
                    data: pack(&data)?,
                }),
            )?;
        }
        f.write_all(&out)
            .and_then(|()| f.sync_data())
            .with_context(|| format!("writing {}", self.path.display()))?;
        self.refresh()?;
        Ok(if same { Added::Same } else { Added::New })
    }

    /// What a story about the save `file` is made from.
    pub fn reading(&self, file: &FileRef) -> Reading {
        let line = self.line(Some(file));
        Reading {
            path: self.path.clone(),
            entries: line
                .which
                .iter()
                .map(|&i| self.entries[i].clone())
                .collect(),
            events: self.events(&line).into_iter().cloned().collect(),
        }
    }
}

/// The part of a history one story needs, taken out of the [`Store`] so that
/// nobody waits for it while the figures are read.
pub struct Reading {
    path: PathBuf,
    entries: Vec<Entry>,
    pub events: Vec<Event>,
}

impl Reading {
    /// The figures, oldest first. A point that can't be read is left out: it costs
    /// that date, not the whole history.
    pub fn points(&self) -> Vec<Point> {
        let found = figures(&self.path, self.entries.iter());
        found.into_iter().map(|(_, p)| p).collect()
    }
}

/// The figures of the given entries, with their place among them, as the file has them.
pub(crate) fn figures<'a>(
    path: &Path,
    entries: impl Iterator<Item = &'a Entry>,
) -> Vec<(usize, Point)> {
    #[derive(Deserialize)]
    struct Full {
        data: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum One {
        Point(Full),
    }
    let Ok(mut f) = File::open(path) else {
        return Vec::new();
    };
    let mut read = |e: &Entry| -> Result<Point> {
        let (at, len) = e.at;
        let mut buf = vec![0; len];
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut buf)?;
        let One::Point(p) = serde_json::from_slice(&buf)?;
        let mut point: Point = serde_json::from_str(&unpack(&p.data)?)?;
        point.date = e.date.clone();
        point.log = e.log.clone();
        Ok(point)
    };
    entries
        .enumerate()
        .filter_map(|(i, e)| {
            read(e)
                .map_err(|x| tracing::warn!("{} of {}: {x:#}", e.date, path.display()))
                .ok()
                .map(|p| (i, p))
        })
        .collect()
}

/// Text compressed to about a third, and still text: a line stays a line.
fn pack(s: &str) -> Result<String> {
    use base64::Engine as _;
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(s.as_bytes())?;
    Ok(base64::engine::general_purpose::STANDARD_NO_PAD.encode(z.finish()?))
}

fn unpack(s: &str) -> Result<String> {
    use base64::Engine as _;
    let z = base64::engine::general_purpose::STANDARD_NO_PAD.decode(s)?;
    let mut out = String::new();
    flate2::read::DeflateDecoder::new(z.as_slice()).read_to_string(&mut out)?;
    Ok(out)
}

fn line(out: &mut Vec<u8>, v: &Out) -> Result<()> {
    serde_json::to_writer(&mut *out, v)?;
    out.push(b'\n');
    Ok(())
}
