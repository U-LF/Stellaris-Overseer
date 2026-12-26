//! Game art for the web UI: icons, planet pictures and the empire flag, read
//! from the game install (read-only) and served as lossless PNG.
//!
//! Where an icon lives depends on its kind: most are `gfx/interface/icons/...`
//! files named after the key, others are only reachable through a sprite
//! definition (`interface/**/*.gfx`: `spriteType = { name = "GFX_..."
//! texturefile = "..." }`). [`resolve`] tries the same places the game uses,
//! in a fixed order per kind. Only DDS textures are used.
//!
//! The game's icons are small (most 29–78 px), and the page often draws them
//! larger than that on high-DPI screens. [`render_png`] enlarges small art by
//! a whole factor with a Catmull-Rom filter, so the browser only ever scales
//! down (sharp) instead of stretching a tiny image (blurry).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stellaris_core::clausewitz::{parse_document, Block, Node};

use crate::icons::{decode_dds, Rgba};

/// Art kinds the web UI asks for.
/// Bump when the way art is rendered changes (sizes, filter), so browsers
/// fetch the new images instead of cached ones.
pub const ART_REV: u32 = 3;

pub const CATEGORIES: &[&str] = &[
    "resources",
    "jobs",
    "buildings",
    "districts",
    "zones",
    "planets",
    "planet_scenes",
    "events",
    "globes",
    "ethics",
    "civics",
    "authority",
    "origin",
    "traditions",
    "perks",
    "traits",
    "megastructures",
    "starbase_modules",
    "starbase_buildings",
    "relics",
    "astral_actions",
    "ui",
];

/// UI glyphs by name: files in `gfx/interface/icons/`.
const UI: &[(&str, &str)] = &[
    ("species", "menu_icon_species.dds"),
    ("planets", "menu_icon_planets_and_sectors.dds"),
    ("fleets", "menu_icon_fleet_manager.dds"),
    ("traditions", "menu_icon_traditions.dds"),
    ("policies", "menu_icon_policies.dds"),
    ("edicts", "menu_icon_edicts.dds"),
    ("housing", "planet_housing.dds"),
    ("amenities", "planet_amenities.dds"),
    ("crime", "crime.dds"),
    ("naval_capacity", "fleet_capacity_icon.dds"),
    ("capital", "empire_capital.dds"),
];

/// True for names that can only be a file or key name (no path parts).
pub fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

// ---------------------------------------------------------------- sprites

/// Every `.gfx` file under `dir`, recursively.
fn gfx_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            gfx_files(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gfx")) {
            out.push(p);
        }
    }
}

/// Sprite name → texture file (relative to the game folder) for every
/// single-frame `spriteType` in `interface/**/*.gfx`. The first definition of
/// a name wins (files in path order).
pub fn load_sprites(game: &Path, warnings: &mut Vec<String>) -> BTreeMap<String, String> {
    let mut files = Vec::new();
    gfx_files(&game.join("interface"), &mut files);
    files.sort();
    let mut out = BTreeMap::new();
    // sprite sheets (several frames in one texture) and sprites that name one frame of a sheet
    let mut sheets: BTreeMap<String, (String, u64)> = BTreeMap::new();
    let mut frames: Vec<(String, String, u64)> = Vec::new();
    // the game doesn't mind how `textureFile` is spelt; these only fill names nothing else has
    let mut other: Vec<(String, String)> = Vec::new();
    for f in files {
        let Ok(bytes) = std::fs::read(&f) else {
            warnings.push(format!("could not read {}", f.display()));
            continue;
        };
        let doc = match parse_document(&bytes) {
            Ok(d) => d,
            Err(e) => {
                warnings.push(format!("could not parse {}: {e}", f.display()));
                continue;
            }
        };
        for types in doc.get_all("spriteTypes").filter_map(Node::as_block) {
            for s in types.get_all("spriteType").filter_map(Node::as_block) {
                let Some(name) = s.string("name") else {
                    continue;
                };
                if let (Some(sheet), Some(frame)) =
                    (s.string("sprite_sheet_sprite_type"), s.u64("default_frame"))
                {
                    frames.push((name, sheet, frame));
                    continue;
                }
                let Some(tex) = s.string("texturefile") else {
                    let odd = s
                        .fields
                        .iter()
                        .find(|f| f.key.eq_ignore_ascii_case("texturefile"));
                    if let Some(t) = odd.and_then(|f| f.value.as_str()) {
                        if s.u64("noOfFrames").unwrap_or(1) <= 1 {
                            other.push((name, t.replace('\\', "/")));
                        }
                    }
                    continue;
                };
                let n = s.u64("noOfFrames").unwrap_or(1);
                if n > 1 {
                    sheets
                        .entry(name)
                        .or_insert_with(|| (tex.replace('\\', "/"), n));
                    continue;
                }
                out.entry(name).or_insert_with(|| tex.replace('\\', "/"));
            }
        }
    }
    // a frame is kept as "<sheet texture>#<frame, from 1>#<frames>"
    for (name, sheet, frame) in frames {
        if let Some((tex, n)) = sheets.get(&sheet) {
            out.entry(name)
                .or_insert_with(|| format!("{tex}#{frame}#{n}"));
        }
    }
    for (name, tex) in other {
        out.entry(name).or_insert(tex);
    }
    out
}

// ---------------------------------------------------------------- flag colours

/// Colour name → the RGB the flag uses (`flags/colors.txt`: `colors = { red =
/// { flag = rgb { 158 22 22 } ... } }`; `hsv { }` values are converted).
pub fn load_flag_colors(game: &Path, warnings: &mut Vec<String>) -> BTreeMap<String, [u8; 3]> {
    load_colors(game, "flag", warnings)
}

/// Colour name → the RGB the galaxy map paints an empire's space with
/// (`flags/colors.txt`: `map = rgb { ... }` of each colour).
pub fn load_map_colors(game: &Path, warnings: &mut Vec<String>) -> BTreeMap<String, [u8; 3]> {
    load_colors(game, "map", warnings)
}

fn load_colors(game: &Path, which: &str, warnings: &mut Vec<String>) -> BTreeMap<String, [u8; 3]> {
    let path = game.join("flags").join("colors.txt");
    let doc = match std::fs::read(&path).map(|b| parse_document(&b)) {
        Ok(Ok(d)) => d,
        Ok(Err(e)) => {
            warnings.push(format!("could not parse {}: {e}", path.display()));
            return BTreeMap::new();
        }
        Err(_) => {
            warnings.push(format!("file not found: {}", path.display()));
            return BTreeMap::new();
        }
    };
    let mut out = BTreeMap::new();
    let Some(colors) = doc.block("colors") else {
        return out;
    };
    for f in &colors.fields {
        let Some(c) = f.value.as_block().and_then(|b| b.block(which)) else {
            continue;
        };
        if let Some(rgb) = color_of(c) {
            out.insert(f.key.clone(), rgb);
        }
    }
    out
}

fn color_of(b: &Block) -> Option<[u8; 3]> {
    let v = b.items_f64();
    if v.len() < 3 {
        return None;
    }
    let to8 = |x: f64| x.round().clamp(0.0, 255.0) as u8;
    match b.header.as_deref() {
        Some("hsv") => {
            let (h, s, l) = (
                v[0].rem_euclid(1.0) * 6.0,
                v[1].clamp(0.0, 1.0),
                v[2].clamp(0.0, 1.0),
            );
            let c = l * s;
            let x = c * (1.0 - (h % 2.0 - 1.0).abs());
            let (r, g, bl) = match h as u32 {
                0 => (c, x, 0.0),
                1 => (x, c, 0.0),
                2 => (0.0, c, x),
                3 => (0.0, x, c),
                4 => (x, 0.0, c),
                _ => (c, 0.0, x),
            };
            let m = l - c;
            Some([
                to8((r + m) * 255.0),
                to8((g + m) * 255.0),
                to8((bl + m) * 255.0),
            ])
        }
        _ => {
            // rgb { } in 0..255; a few files write 0..1 floats
            let scale = if v.iter().take(3).all(|x| *x <= 1.0)
                && v.iter().take(3).any(|x| x.fract() != 0.0)
            {
                255.0
            } else {
                1.0
            };
            Some([to8(v[0] * scale), to8(v[1] * scale), to8(v[2] * scale)])
        }
    }
}

// ---------------------------------------------------------------- where art lives

/// The DDS file the game uses for this kind of art and key, if any.
pub fn resolve(
    game: &Path,
    sprites: &BTreeMap<String, String>,
    cat: &str,
    key: &str,
) -> Option<PathBuf> {
    if !safe_name(key) {
        return None;
    }
    let file = |rel: String| -> Option<PathBuf> {
        let p = game.join(&rel);
        (rel.to_ascii_lowercase().ends_with(".dds") && p.is_file()).then_some(p)
    };
    let sprite =
        |name: String| -> Option<PathBuf> { sprites.get(&name).and_then(|t| file(t.clone())) };
    let i = |rel: String| file(format!("gfx/interface/icons/{rel}"));
    match cat {
        "resources" => i(format!("resources/{key}_large.dds"))
            .or_else(|| i(format!("resources/{key}.dds")))
            .or_else(|| sprite(format!("GFX_resource_{key}"))),
        "jobs" => i(format!("jobs/job_{key}.dds")).or_else(|| sprite(format!("GFX_job_{key}"))),
        "buildings" => i(format!("buildings/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "districts" => i(format!("districts/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "zones" => i(format!("zones/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "planets" => i(format!("planet_backgrounds/{key}.dds")).or_else(|| scene(game, key)),
        "planet_scenes" => scene(game, key),
        // the pictures of the game's event windows
        "events" => file(format!("gfx/event_pictures/{key}.dds")),
        "relics" => i(format!("relics/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        // named after the file the action's picture is in
        "astral_actions" => i(format!("astral_actions/{key}.dds")),
        "ethics" => i(format!("ethics/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "civics" => {
            i(format!("governments/civics/{key}.dds")).or_else(|| sprite(format!("GFX_{key}")))
        }
        "authority" => {
            i(format!("governments/authorities/{key}.dds")).or_else(|| sprite(format!("GFX_{key}")))
        }
        "origin" => i(format!("origins/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "traditions" => {
            // a tree is named by its category (`tradition_discovery`), a pick by
            // its own key (`tr_discovery_adopt`)
            let tree = key
                .strip_prefix("tradition_")
                .map(str::to_string)
                .or_else(|| {
                    (key.ends_with("_adopt") || key.ends_with("_finish"))
                        .then(|| {
                            key.trim_start_matches("tr_")
                                .rsplit_once('_')
                                .map(|(t, _)| t.to_string())
                        })
                        .flatten()
                });
            sprite(format!("GFX_{key}"))
                .or_else(|| i(format!("traditions/{key}.dds")))
                .or_else(|| {
                    i(format!(
                        "traditions/{}.dds",
                        key.replacen("tr_", "tradition_", 1)
                    ))
                })
                .or_else(|| {
                    tree.and_then(|t| i(format!("traditions/tree_icons/tradition_icon_{t}.dds")))
                })
        }
        "perks" => i(format!("ascension_perks/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "traits" => i(format!("traits/{key}.dds")).or_else(|| sprite(format!("GFX_{key}"))),
        "megastructures" => {
            // stages share the structure's icon: `dyson_sphere_1` → `dyson_sphere.dds`
            let base = key
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .trim_end_matches('_');
            i(format!("megastructures/{key}.dds"))
                .or_else(|| sprite(format!("GFX_{key}")))
                .or_else(|| {
                    (base != key)
                        .then(|| i(format!("megastructures/{base}.dds")))
                        .flatten()
                })
        }
        "starbase_modules" | "starbase_buildings" => sprite(format!("GFX_sm_{key}"))
            .or_else(|| sprite(format!("GFX_starbase_{key}")))
            .or_else(|| sprite(format!("GFX_spaceport_module_{key}")))
            .or_else(|| sprite(format!("GFX_{key}")))
            .or_else(|| i(format!("modules/spaceport_module_{key}.dds"))),
        "ui" => UI
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, f)| i(f.to_string())),
        _ => None,
    }
}

/// The species-screen backdrop for a planet class (`pc_arid` → `..._bg_arid`).
fn scene(game: &Path, class: &str) -> Option<PathBuf> {
    let name = class.strip_prefix("pc_").unwrap_or(class);
    let p = game
        .join("gfx/portraits/species_preview_backgrounds")
        .join(format!("species_preview_bg_{name}.dds"));
    p.is_file().then_some(p)
}

/// Where a picture comes from: a whole DDS file, or one frame of a sprite sheet
/// (frames side by side, numbered from 1).
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    File(PathBuf),
    Frame {
        file: PathBuf,
        frame: u32,
        frames: u32,
    },
}

/// [`resolve`], plus the game's globe icon for planet classes that have no
/// planet background or scene (toxic, barren, gas giant, stars...), and the
/// default background as the last resort.
pub fn source(
    game: &Path,
    sprites: &BTreeMap<String, String>,
    cat: &str,
    key: &str,
) -> Option<Source> {
    if cat != "globes" {
        if let Some(p) = resolve(game, sprites, cat, key) {
            return Some(Source::File(p));
        }
    }
    if !(cat == "planets" || cat == "globes") || !safe_name(key) {
        return None;
    }
    let name = key.strip_prefix("pc_").unwrap_or(key);
    let globe = sprites
        .get(&format!("GFX_planet_type_{name}_big"))
        .and_then(|spec| {
            let mut it = spec.split('#');
            let (tex, frame, frames) = (
                it.next()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            );
            let file = game.join(tex);
            (file.is_file() && frame >= 1 && frame <= frames).then_some(Source::Frame {
                file,
                frame,
                frames,
            })
        });
    if cat == "globes" {
        return globe;
    }
    globe.or_else(|| {
        let p = game.join("gfx/interface/icons/planet_backgrounds/default.dds");
        p.is_file().then_some(Source::File(p))
    })
}

/// [`render_png`] for a [`Source`]: a frame is cut out of its sheet first.
pub fn render_source(src: &Source, min_side: u32) -> Option<Vec<u8>> {
    match src {
        Source::File(p) => render_png(p, min_side),
        Source::Frame {
            file,
            frame,
            frames,
        } => {
            let sheet = decode_dds(&std::fs::read(file).ok()?)?;
            let w = sheet.w / frames;
            if w == 0 {
                return None;
            }
            let x0 = (frame - 1) * w;
            let mut px = Vec::with_capacity((w * sheet.h * 4) as usize);
            for y in 0..sheet.h {
                let row = ((y * sheet.w + x0) * 4) as usize;
                px.extend_from_slice(&sheet.px[row..row + (w * 4) as usize]);
            }
            encode_png(&enlarge(Rgba { w, h: sheet.h, px }, min_side))
        }
    }
}

/// The smallest long side art of this kind is served at (see [`render_png`]).
pub fn min_side(cat: &str) -> u32 {
    match cat {
        "planet_scenes" => 990,
        "events" => 900,
        "globes" => 228,
        "emblem" => 384,
        _ => 160,
    }
}

// ---------------------------------------------------------------- rendering

/// Decodes a DDS file and encodes it as PNG at its own size, or enlarged by a
/// whole factor (at most 8) until its long side is at least `min_side`.
pub fn render_png(path: &Path, min_side: u32) -> Option<Vec<u8>> {
    let img = decode_dds(&std::fs::read(path).ok()?)?;
    encode_png(&enlarge(img, min_side))
}

/// Enlarges by the smallest whole factor that reaches `min_side` (1 = as is).
pub fn enlarge(img: Rgba, min_side: u32) -> Rgba {
    let long = img.w.max(img.h).max(1);
    let k = min_side.div_ceil(long).clamp(1, 8);
    if k == 1 {
        img
    } else {
        resample(&img, img.w * k, img.h * k)
    }
}

/// PNG (8-bit RGBA) of an image.
pub fn encode_png(img: &Rgba) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.w, img.h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().ok()?;
        w.write_image_data(&img.px).ok()?;
    }
    Some(out)
}

/// Catmull-Rom kernel.
fn cubic(x: f32) -> f32 {
    let x = x.abs();
    if x < 1.0 {
        1.5 * x * x * x - 2.5 * x * x + 1.0
    } else if x < 2.0 {
        -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0
    } else {
        0.0
    }
}

/// For each output position: the source indices (edges repeated) and weights.
fn taps(src: u32, dst: u32) -> Vec<Vec<(usize, f32)>> {
    let scale = dst as f32 / src as f32;
    // when shrinking, widen the kernel so every source pixel counts
    let (support, step) = if scale < 1.0 {
        (2.0 / scale, scale)
    } else {
        (2.0, 1.0)
    };
    (0..dst)
        .map(|i| {
            let c = (i as f32 + 0.5) / scale - 0.5;
            let lo = (c - support).floor() as i64;
            let hi = (c + support).ceil() as i64;
            let mut t: Vec<(usize, f32)> = (lo..=hi)
                .map(|j| {
                    let w = cubic((j as f32 - c) * step);
                    (j.clamp(0, src as i64 - 1) as usize, w)
                })
                .filter(|(_, w)| *w != 0.0)
                .collect();
            let sum: f32 = t.iter().map(|(_, w)| w).sum();
            if sum != 0.0 {
                t.iter_mut().for_each(|(_, w)| *w /= sum);
            }
            t
        })
        .collect()
}

/// Resizes with a separable Catmull-Rom filter on premultiplied alpha, so
/// transparent edges do not pick up dark fringes.
pub fn resample(img: &Rgba, nw: u32, nh: u32) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    let (nw_, nh_) = (nw as usize, nh as usize);
    let src: Vec<[f32; 4]> = img
        .px
        .chunks_exact(4)
        .map(|p| {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
        })
        .collect();
    // rows
    let tx = taps(img.w, nw);
    let mut mid = vec![[0f32; 4]; nw_ * h];
    for y in 0..h {
        for (x, t) in tx.iter().enumerate() {
            let mut acc = [0f32; 4];
            for &(sx, wt) in t {
                let p = src[y * w + sx];
                for c in 0..4 {
                    acc[c] += p[c] * wt;
                }
            }
            mid[y * nw_ + x] = acc;
        }
    }
    // columns
    let ty = taps(img.h, nh);
    let mut px = vec![0u8; nw_ * nh_ * 4];
    for (y, t) in ty.iter().enumerate() {
        for x in 0..nw_ {
            let mut acc = [0f32; 4];
            for &(sy, wt) in t {
                let p = mid[sy * nw_ + x];
                for c in 0..4 {
                    acc[c] += p[c] * wt;
                }
            }
            let a = acc[3].clamp(0.0, 1.0);
            let d = (y * nw_ + x) * 4;
            for c in 0..3 {
                px[d + c] = if a > 0.0 {
                    (acc[c] / a).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                };
            }
            px[d + 3] = (a * 255.0).round() as u8;
        }
    }
    Rgba { w: nw, h: nh, px }
}

// ---------------------------------------------------------------- the empire flag

/// One flag layer as the save names it: `flags/<category>/<file>`.
pub fn flag_layer(game: &Path, category: &str, file: &str) -> Option<Rgba> {
    if !safe_name(category) || !safe_name(file) || !file.to_ascii_lowercase().ends_with(".dds") {
        return None;
    }
    let p = game.join("flags").join(category).join(file);
    decode_dds(&std::fs::read(p).ok()?)
}

/// Draws the flag the way the game does: the background texture's red, green
/// and blue channels pick the first, second and third flag colour, and the
/// emblem is drawn over the whole flag. `size` is the output side in pixels.
pub fn compose_flag(
    background: Option<&Rgba>,
    emblem: Option<&Rgba>,
    colors: &[Option<[u8; 3]>],
    size: u32,
) -> Option<Rgba> {
    if background.is_none() && emblem.is_none() {
        return None;
    }
    let n = (size * size) as usize;
    let mut px = vec![0u8; n * 4];
    let col = |i: usize| colors.get(i).copied().flatten();
    if let Some(bg) = background {
        let bg = resample(bg, size, size);
        let fallback = col(0).unwrap_or([40, 40, 40]);
        for i in 0..n {
            let m = &bg.px[i * 4..i * 4 + 4];
            let mut acc = [0f32; 3];
            let mut wsum = 0f32;
            for (ch, &mv) in m.iter().take(3).enumerate() {
                let w = mv as f32 / 255.0;
                let c = col(ch).unwrap_or(fallback);
                for k in 0..3 {
                    acc[k] += c[k] as f32 * w;
                }
                wsum += w;
            }
            // weights that add up to more than one are shares, not extra light
            let d = wsum.max(1.0);
            for k in 0..3 {
                px[i * 4 + k] = (acc[k] / d).round().clamp(0.0, 255.0) as u8;
            }
            px[i * 4 + 3] = m[3];
        }
    }
    if let Some(em) = emblem {
        let em = resample(em, size, size);
        for i in 0..n {
            let s = &em.px[i * 4..i * 4 + 4];
            let sa = s[3] as f32 / 255.0;
            if sa == 0.0 {
                continue;
            }
            let da = px[i * 4 + 3] as f32 / 255.0;
            let oa = sa + da * (1.0 - sa);
            for k in 0..3 {
                let v = (s[k] as f32 * sa + px[i * 4 + k] as f32 * da * (1.0 - sa)) / oa;
                px[i * 4 + k] = v.round().clamp(0.0, 255.0) as u8;
            }
            px[i * 4 + 3] = (oa * 255.0).round() as u8;
        }
    }
    Some(Rgba {
        w: size,
        h: size,
        px,
    })
}

/// Widens a square flag background to `w` x `h` the way a banner hangs it: the
/// square sits in the middle at full height and its left and right edge columns
/// run on to the sides, so stripes, circles and plain fields keep their shape.
pub fn widen(img: &Rgba, w: u32, h: u32) -> Rgba {
    let sq = resample(img, h, h);
    let off = (w.saturating_sub(h) / 2) as i64;
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let sx = (x as i64 - off).clamp(0, h as i64 - 1) as u32;
            let s = ((y * h + sx) * 4) as usize;
            let d = ((y * w + x) * 4) as usize;
            px[d..d + 4].copy_from_slice(&sq.px[s..s + 4]);
        }
    }
    Rgba { w, h, px }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widened_banners_run_the_edges_on() {
        // left half red, right half blue
        let mut sq = solid(4, 4, [255, 0, 0, 255]);
        for y in 0..4 {
            for x in 2..4 {
                sq.px[((y * 4 + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 255, 255]);
            }
        }
        let b = widen(&sq, 12, 4);
        assert_eq!((b.w, b.h), (12, 4));
        let at = |x: u32| &b.px[(x * 4) as usize..(x * 4 + 3) as usize];
        assert_eq!(at(0), &[255, 0, 0]);
        assert_eq!(at(11), &[0, 0, 255]);
    }

    fn solid(w: u32, h: u32, p: [u8; 4]) -> Rgba {
        Rgba {
            w,
            h,
            px: p.repeat((w * h) as usize),
        }
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        assert!(safe_name("tech_lasers_1"));
        assert!(safe_name("flag_human_4.dds"));
        for bad in ["", "..", "../x", "a/b", "a\\b", ".hidden", "c:x", "a b"] {
            assert!(!safe_name(bad), "{bad:?} must be refused");
        }
    }

    #[test]
    fn enlarging_keeps_flat_colour_and_alpha() {
        let img = solid(4, 3, [200, 100, 50, 255]);
        let big = enlarge(img, 16);
        assert_eq!((big.w, big.h), (16, 12));
        assert!(big.px.chunks_exact(4).all(|p| p == [200, 100, 50, 255]));
        // big enough already: untouched
        let same = enlarge(solid(200, 100, [1, 2, 3, 4]), 160);
        assert_eq!((same.w, same.h), (200, 100));
    }

    #[test]
    fn transparent_pixels_do_not_darken_edges() {
        // left half opaque white, right half fully transparent black
        let mut img = solid(4, 1, [0, 0, 0, 0]);
        for x in 0..2 {
            img.px[x * 4..x * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
        let big = resample(&img, 16, 1);
        for p in big.px.chunks_exact(4).filter(|p| p[3] > 0) {
            assert!(p[0] >= 250, "edge pixel went dark: {p:?}");
        }
    }

    #[test]
    fn png_round_trip_header() {
        let png = encode_png(&solid(3, 2, [9, 8, 7, 255])).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn flag_channels_pick_the_colours() {
        // red channel → colour 0, green → colour 1
        let mut bg = solid(2, 1, [255, 0, 0, 255]);
        bg.px[4..8].copy_from_slice(&[0, 255, 0, 255]);
        let red = Some([158, 22, 22]);
        let black = Some([27, 27, 27]);
        let f = compose_flag(Some(&bg), None, &[red, black], 2).unwrap();
        assert_eq!(&f.px[0..3], &[158, 22, 22]);
        assert_eq!(&f.px[4..7], &[27, 27, 27]);
        // an opaque emblem covers it
        let em = solid(2, 2, [240, 220, 160, 255]);
        let f = compose_flag(Some(&bg), Some(&em), &[red, black], 2).unwrap();
        assert!(f.px.chunks_exact(4).all(|p| p == [240, 220, 160, 255]));
    }

    #[test]
    fn colour_parsing() {
        let doc = parse_document(b"colors = { red = { flag = rgb { 158 22 22 } map = rgb { 1 2 3 } } white = { flag = hsv { 0 0 1 } } }").unwrap();
        let c = doc.block("colors").unwrap();
        assert_eq!(
            color_of(c.block("red").unwrap().block("flag").unwrap()),
            Some([158, 22, 22])
        );
        assert_eq!(
            color_of(c.block("white").unwrap().block("flag").unwrap()),
            Some([255, 255, 255])
        );
    }
}
