//! Tech icons from the game files, packed into one JPEG sprite sheet.
//!
//! The game draws a tech's icon from `gfx/interface/icons/technologies/`:
//! the file named by the tech's `icon` field (a bare name, or a full path
//! starting with `gfx/`), otherwise the file named after the tech key. The
//! icons are 52×52 DDS images (uncompressed 24/32-bit, or DXT1/3/5).
//!
//! All icons go into one sheet so the offline tech tree page can embed them
//! in a single image: JPEG keeps the painted art small, and a 2-pixel border
//! copied from each icon's edge keeps neighbours from bleeding in when the
//! browser scales a tile.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tech::Tech;

/// Icon size in the sheet (the game's native tech icon size).
pub const ICON_SIZE: u32 = 52;
/// Copied edge pixels around each icon.
pub const ICON_PAD: u32 = 2;
const COLS: u32 = 24;
const QUALITY: u8 = 86;
/// Transparent parts are filled with this colour (the page's icon tile colour).
pub const ICON_BG: [u8; 3] = [0x16, 0x21, 0x3a];

/// All tech icons in one JPEG, and where each tech's icon is.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct IconSheet {
    /// Icon size in pixels (square).
    pub size: u32,
    /// Distance between icon origins (size + 2 × padding).
    pub stride: u32,
    pub pad: u32,
    pub cols: u32,
    pub rows: u32,
    pub jpeg: Vec<u8>,
    /// tech key → tile index (row-major).
    pub index: BTreeMap<String, u32>,
}

/// The icon file the game uses for a tech, if it exists.
pub fn icon_path(game: &Path, t: &Tech) -> Option<PathBuf> {
    let dir = game
        .join("gfx")
        .join("interface")
        .join("icons")
        .join("technologies");
    let mut tried = Vec::new();
    if let Some(icon) = t.icon.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if icon.contains('/') || icon.contains('\\') {
            tried.push(game.join(icon));
        } else {
            tried.push(dir.join(format!("{icon}.dds")));
        }
    }
    tried.push(dir.join(format!("{}.dds", t.key)));
    tried.into_iter().find(|p| p.is_file())
}

/// Builds the sheet for every tech that has an icon file. Icons that cannot
/// be read are skipped and reported in `warnings`.
pub fn build_sheet(
    game: &Path,
    techs: &BTreeMap<String, Tech>,
    warnings: &mut Vec<String>,
) -> IconSheet {
    let mut by_file: BTreeMap<PathBuf, u32> = BTreeMap::new();
    let mut tiles: Vec<Vec<u8>> = Vec::new();
    let mut index = BTreeMap::new();
    let mut missing = 0usize;
    for t in techs.values() {
        let Some(path) = icon_path(game, t) else {
            missing += 1;
            continue;
        };
        if let Some(&i) = by_file.get(&path) {
            index.insert(t.key.clone(), i);
            continue;
        }
        let decoded = std::fs::read(&path).ok().and_then(|b| decode_dds(&b));
        let Some(img) = decoded else {
            warnings.push(format!("tech icon {} could not be read", path.display()));
            continue;
        };
        let i = tiles.len() as u32;
        tiles.push(to_tile(&img));
        by_file.insert(path, i);
        index.insert(t.key.clone(), i);
    }
    if missing > 0 {
        warnings.push(format!("{missing} techs have no icon file"));
    }
    if tiles.is_empty() {
        return IconSheet::default();
    }
    let stride = ICON_SIZE + 2 * ICON_PAD;
    let cols = COLS.min(tiles.len() as u32);
    let rows = (tiles.len() as u32).div_ceil(cols);
    let (w, h) = (cols * stride, rows * stride);
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    for px in rgb.chunks_exact_mut(3) {
        px.copy_from_slice(&ICON_BG);
    }
    for (i, tile) in tiles.iter().enumerate() {
        let (ox, oy) = ((i as u32 % cols) * stride, (i as u32 / cols) * stride);
        // the icon plus its edge pixels repeated ICON_PAD times on each side
        for y in 0..stride {
            let sy = y.saturating_sub(ICON_PAD).min(ICON_SIZE - 1);
            for x in 0..stride {
                let sx = x.saturating_sub(ICON_PAD).min(ICON_SIZE - 1);
                let s = ((sy * ICON_SIZE + sx) * 3) as usize;
                let d = (((oy + y) * w + ox + x) * 3) as usize;
                rgb[d..d + 3].copy_from_slice(&tile[s..s + 3]);
            }
        }
    }
    let mut jpeg = Vec::new();
    let mut enc = jpeg_encoder::Encoder::new(&mut jpeg, QUALITY);
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
    enc.set_optimized_huffman_tables(true);
    if let Err(e) = enc.encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb) {
        warnings.push(format!("tech icon sheet could not be encoded: {e}"));
        return IconSheet::default();
    }
    IconSheet {
        size: ICON_SIZE,
        stride,
        pad: ICON_PAD,
        cols,
        rows,
        jpeg,
        index,
    }
}

/// A decoded image: width, height, RGBA pixels (top row first).
#[derive(Debug, Clone, PartialEq)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// Scales to ICON_SIZE (if needed) and fills transparency with ICON_BG.
fn to_tile(img: &Rgba) -> Vec<u8> {
    let n = ICON_SIZE;
    let mut out = vec![0u8; (n * n * 3) as usize];
    for y in 0..n {
        for x in 0..n {
            let p = sample(
                img,
                (x as f32 + 0.5) * img.w as f32 / n as f32 - 0.5,
                (y as f32 + 0.5) * img.h as f32 / n as f32 - 0.5,
            );
            let a = p[3] / 255.0;
            let d = ((y * n + x) * 3) as usize;
            for c in 0..3 {
                out[d + c] = (p[c] * a + ICON_BG[c] as f32 * (1.0 - a))
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Bilinear sample with premultiplied colour, so transparent edges stay clean.
fn sample(img: &Rgba, fx: f32, fy: f32) -> [f32; 4] {
    let (w, h) = (img.w as i64, img.h as i64);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let mut acc = [0f32; 4];
    for (dx, dy, wt) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        if wt == 0.0 {
            continue;
        }
        let x = (x0 as i64 + dx).clamp(0, w - 1);
        let y = (y0 as i64 + dy).clamp(0, h - 1);
        let i = ((y * w + x) * 4) as usize;
        let a = img.px[i + 3] as f32;
        for (v, &p) in acc.iter_mut().zip(&img.px[i..i + 3]) {
            *v += p as f32 * a / 255.0 * wt;
        }
        acc[3] += a * wt;
    }
    if acc[3] > 0.0 {
        let a = acc[3] / 255.0;
        for v in acc.iter_mut().take(3) {
            *v /= a;
        }
    }
    acc
}

// ---------------------------------------------------------------- DDS

const DDPF_ALPHAPIXELS: u32 = 0x1;
const DDPF_FOURCC: u32 = 0x4;
const DDPF_RGB: u32 = 0x40;

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Decodes the top mip level of a DDS file: uncompressed RGB(A) with any
/// channel masks, or DXT1 / DXT3 / DXT5. Other formats give `None`.
pub fn decode_dds(b: &[u8]) -> Option<Rgba> {
    if b.get(0..4)? != b"DDS " || u32_at(b, 4)? != 124 {
        return None;
    }
    let h = u32_at(b, 12)?;
    let w = u32_at(b, 16)?;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let pf_flags = u32_at(b, 80)?;
    let data = b.get(128..)?;
    if pf_flags & DDPF_FOURCC != 0 {
        let block = match b.get(84..88)? {
            b"DXT1" => 1,
            b"DXT3" => 3,
            b"DXT5" => 5,
            _ => return None,
        };
        return decode_dxt(data, w, h, block);
    }
    if pf_flags & DDPF_RGB == 0 {
        return None;
    }
    let bits = u32_at(b, 88)?;
    if !matches!(bits, 16 | 24 | 32) {
        return None;
    }
    let masks = [
        u32_at(b, 92)?,
        u32_at(b, 96)?,
        u32_at(b, 100)?,
        if pf_flags & DDPF_ALPHAPIXELS != 0 {
            u32_at(b, 104)?
        } else {
            0
        },
    ];
    let bpp = (bits / 8) as usize;
    let pitch = (w as usize * bits as usize).div_ceil(8);
    if data.len() < pitch * h as usize {
        return None;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let o = y * pitch + x * bpp;
            let mut v = 0u32;
            for k in 0..bpp {
                v |= (data[o + k] as u32) << (8 * k);
            }
            let d = (y * w as usize + x) * 4;
            for (c, &m) in masks.iter().enumerate() {
                px[d + c] = if m == 0 {
                    if c == 3 {
                        255
                    } else {
                        0
                    }
                } else {
                    channel(v, m)
                };
            }
        }
    }
    Some(Rgba { w, h, px })
}

/// The masked bits of `v`, scaled to 0..=255.
fn channel(v: u32, mask: u32) -> u8 {
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    (((v & mask) >> shift) as u64 * 255 / max as u64) as u8
}

fn rgb565(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 31) as u32;
    let g = ((c >> 5) & 63) as u32;
    let b = (c & 31) as u32;
    [
        (r * 255 / 31) as u8,
        (g * 255 / 63) as u8,
        (b * 255 / 31) as u8,
    ]
}

fn decode_dxt(data: &[u8], w: u32, h: u32, kind: u8) -> Option<Rgba> {
    let block_len = if kind == 1 { 8 } else { 16 };
    let (bw, bh) = (w.div_ceil(4) as usize, h.div_ceil(4) as usize);
    if data.len() < bw * bh * block_len {
        return None;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    for by in 0..bh {
        for bx in 0..bw {
            let blk = &data[(by * bw + bx) * block_len..][..block_len];
            let (alpha, color) = if kind == 1 {
                (None, blk)
            } else {
                (Some(&blk[..8]), &blk[8..16])
            };
            let c0 = u16::from_le_bytes([color[0], color[1]]);
            let c1 = u16::from_le_bytes([color[2], color[3]]);
            let (p0, p1) = (rgb565(c0), rgb565(c1));
            let mix = |a: u32, b: u32, d: u32| -> [u8; 4] {
                let c = |i: usize| ((p0[i] as u32 * a + p1[i] as u32 * b) / d) as u8;
                [c(0), c(1), c(2), 255]
            };
            let palette: [[u8; 4]; 4] = if kind != 1 || c0 > c1 {
                [mix(1, 0, 1), mix(0, 1, 1), mix(2, 1, 3), mix(1, 2, 3)]
            } else {
                [mix(1, 0, 1), mix(0, 1, 1), mix(1, 1, 2), [0, 0, 0, 0]]
            };
            let idx = u32::from_le_bytes([color[4], color[5], color[6], color[7]]);
            let alphas: Option<[u8; 16]> = alpha.map(|a| {
                if kind == 3 {
                    dxt3_alpha(a)
                } else {
                    dxt5_alpha(a)
                }
            });
            for j in 0..16usize {
                let (x, y) = (bx * 4 + j % 4, by * 4 + j / 4);
                if x >= w as usize || y >= h as usize {
                    continue;
                }
                let mut p = palette[((idx >> (2 * j)) & 3) as usize];
                if let Some(a) = alphas {
                    p[3] = a[j];
                }
                let d = (y * w as usize + x) * 4;
                px[d..d + 4].copy_from_slice(&p);
            }
        }
    }
    Some(Rgba { w, h, px })
}

fn dxt3_alpha(a: &[u8]) -> [u8; 16] {
    let bits = u64::from_le_bytes(a.try_into().expect("8 bytes"));
    std::array::from_fn(|j| (((bits >> (4 * j)) & 15) as u8) * 17)
}

fn dxt5_alpha(a: &[u8]) -> [u8; 16] {
    let (a0, a1) = (a[0] as u32, a[1] as u32);
    let table: [u8; 8] = if a0 > a1 {
        std::array::from_fn(|i| match i {
            0 => a0 as u8,
            1 => a1 as u8,
            _ => (((8 - i as u32) * a0 + (i as u32 - 1) * a1) / 7) as u8,
        })
    } else {
        std::array::from_fn(|i| match i {
            0 => a0 as u8,
            1 => a1 as u8,
            6 => 0,
            7 => 255,
            _ => (((6 - i as u32) * a0 + (i as u32 - 1) * a1) / 5) as u8,
        })
    };
    let mut bits = 0u64;
    for (k, &byte) in a[2..8].iter().enumerate() {
        bits |= (byte as u64) << (8 * k);
    }
    std::array::from_fn(|j| table[((bits >> (3 * j)) & 7) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(w: u32, h: u32, flags: u32, fourcc: &[u8; 4], bits: u32, masks: [u32; 4]) -> Vec<u8> {
        let mut b = vec![0u8; 128];
        b[0..4].copy_from_slice(b"DDS ");
        b[4..8].copy_from_slice(&124u32.to_le_bytes());
        b[12..16].copy_from_slice(&h.to_le_bytes());
        b[16..20].copy_from_slice(&w.to_le_bytes());
        b[76..80].copy_from_slice(&32u32.to_le_bytes());
        b[80..84].copy_from_slice(&flags.to_le_bytes());
        b[84..88].copy_from_slice(fourcc);
        b[88..92].copy_from_slice(&bits.to_le_bytes());
        for (i, m) in masks.iter().enumerate() {
            b[92 + 4 * i..96 + 4 * i].copy_from_slice(&m.to_le_bytes());
        }
        b
    }

    #[test]
    fn uncompressed_argb_and_rgb() {
        // 2×1 A8R8G8B8: opaque red, half-transparent blue
        let mut b = header(
            2,
            1,
            DDPF_RGB | DDPF_ALPHAPIXELS,
            &[0; 4],
            32,
            [0xff0000, 0xff00, 0xff, 0xff00_0000],
        );
        b.extend_from_slice(&[0, 0, 255, 255, 255, 0, 0, 128]);
        let img = decode_dds(&b).unwrap();
        assert_eq!(img.px, vec![255, 0, 0, 255, 0, 0, 255, 128]);
        // 1×1 R8G8B8 (no alpha): green
        let mut b = header(1, 1, DDPF_RGB, &[0; 4], 24, [0xff0000, 0xff00, 0xff, 0]);
        b.extend_from_slice(&[0, 255, 0]);
        assert_eq!(decode_dds(&b).unwrap().px, vec![0, 255, 0, 255]);
    }

    #[test]
    fn dxt1_block() {
        // c0 = white, c1 = black, all pixels index 2 → two thirds white
        let mut b = header(4, 4, DDPF_FOURCC, b"DXT1", 0, [0; 4]);
        b.extend_from_slice(&[0xff, 0xff, 0, 0, 0xaa, 0xaa, 0xaa, 0xaa]);
        let img = decode_dds(&b).unwrap();
        assert_eq!(&img.px[0..4], &[170, 170, 170, 255]);
        assert_eq!(img.px.len(), 4 * 4 * 4);
    }

    #[test]
    fn dxt5_alpha_table() {
        // a0=255 a1=0, all indices 1 → alpha 0; index 2 → 6/7 of 255
        let a = dxt5_alpha(&[
            255,
            0,
            0b0100_1001,
            0b1001_0010,
            0b0010_0100,
            0b0100_1001,
            0b1001_0010,
            0b0010_0100,
        ]);
        assert_eq!(a[0], 0);
        assert!(a.iter().all(|&x| x == 0));
        let a = dxt5_alpha(&[
            255,
            0,
            0b1001_0010,
            0b0010_0100,
            0b0100_1001,
            0b1001_0010,
            0b0010_0100,
            0b0100_1001,
        ]);
        assert_eq!(a[0], 218);
    }

    #[test]
    fn rejects_other_files() {
        assert!(decode_dds(b"not a dds").is_none());
        let b = header(4, 4, DDPF_FOURCC, b"BC7U", 0, [0; 4]);
        assert!(decode_dds(&b).is_none());
    }

    #[test]
    fn transparent_pixels_take_the_tile_colour() {
        let img = Rgba {
            w: 1,
            h: 1,
            px: vec![255, 255, 255, 0],
        };
        let t = to_tile(&img);
        assert_eq!(&t[0..3], &ICON_BG);
    }
}
