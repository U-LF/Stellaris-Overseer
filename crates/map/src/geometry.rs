//! Territory shapes. Each owned system gets its Voronoi cell clipped to a circle around
//! it (as the game draws borders), and triangles between three systems of one owner
//! fill the gaps between cells so an empire reads as one area.

use delaunator::{triangulate, Point, EMPTY};

/// Border circle radius around each owned system, in map units.
const R: f64 = 26.0;
/// Fill triangles whose longest side is longer than this are left out (open space).
const FILL_MAX_EDGE: f64 = 75.0;

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn area2(p: &[(f64, f64)]) -> f64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

fn ccw(mut p: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if area2(&p) < 0.0 {
        p.reverse();
    }
    p
}

/// Sutherland–Hodgman: `subject` clipped to the convex, counter-clockwise `clipper`.
fn clip(subject: Vec<(f64, f64)>, clipper: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let inside = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) >= 0.0
    };
    let inter = |p: (f64, f64), q: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        let den = (p.0 - q.0) * (a.1 - b.1) - (p.1 - q.1) * (a.0 - b.0);
        if den.abs() < 1e-12 {
            return q;
        }
        let t = ((p.0 - a.0) * (a.1 - b.1) - (p.1 - a.1) * (a.0 - b.0)) / den;
        (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1))
    };
    let mut out = subject;
    for i in 0..clipper.len() {
        let (a, b) = (clipper[i], clipper[(i + 1) % clipper.len()]);
        let inp = std::mem::take(&mut out);
        let Some(&last) = inp.last() else { break };
        let mut s = last;
        for &e in &inp {
            if inside(e, a, b) {
                if !inside(s, a, b) {
                    out.push(inter(s, e, a, b));
                }
                out.push(e);
            } else if inside(s, a, b) {
                out.push(inter(s, e, a, b));
            }
            s = e;
        }
    }
    out
}

fn circumcenter(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> (f64, f64) {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-12 {
        return ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0);
    }
    let (a2, b2, c2) = (
        a.0 * a.0 + a.1 * a.1,
        b.0 * b.0 + b.1 * b.1,
        c.0 * c.0 + c.1 * c.1,
    );
    (
        (a2 * (b.1 - c.1) + b2 * (c.1 - a.1) + c2 * (a.1 - b.1)) / d,
        (a2 * (c.0 - b.0) + b2 * (a.0 - c.0) + c2 * (b.0 - a.0)) / d,
    )
}

fn next_half(e: usize) -> usize {
    if e % 3 == 2 {
        e - 2
    } else {
        e + 1
    }
}

/// The border cell of every point with `owned[i]` (None for the others), from the
/// Voronoi diagram of all points; far mirror points keep every real cell closed.
pub fn cells(points: &[(f64, f64)], owned: &[bool]) -> Vec<Option<Vec<[f64; 2]>>> {
    let far = 4000.0;
    let mut pts: Vec<Point> = points.iter().map(|&(x, y)| Point { x, y }).collect();
    for (x, y) in [
        (-far, -far),
        (-far, far),
        (far, -far),
        (far, far),
        (0.0, far),
        (0.0, -far),
        (far, 0.0),
        (-far, 0.0),
    ] {
        pts.push(Point { x, y });
    }
    let t = triangulate(&pts);
    let centre: Vec<(f64, f64)> = (0..t.triangles.len() / 3)
        .map(|tri| {
            let p = |k: usize| {
                let q = &pts[t.triangles[3 * tri + k]];
                (q.x, q.y)
            };
            circumcenter(p(0), p(1), p(2))
        })
        .collect();
    // an edge pointing into each point; hull edges first so a walk around a hull point is whole
    let mut inedge = vec![EMPTY; pts.len()];
    for e in 0..t.triangles.len() {
        let p = t.triangles[next_half(e)];
        if inedge[p] == EMPTY || t.halfedges[e] == EMPTY {
            inedge[p] = e;
        }
    }
    let circle: Vec<(f64, f64)> = (0..28)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / 28.0;
            (R * a.cos(), R * a.sin())
        })
        .collect();
    (0..points.len())
        .map(|i| {
            if !owned[i] || inedge[i] == EMPTY {
                return None;
            }
            let start = inedge[i];
            let mut e = start;
            let mut poly = Vec::new();
            loop {
                poly.push(centre[e / 3]);
                let n = next_half(e);
                e = t.halfedges[n];
                if e == EMPTY {
                    // a hull point: its cell is open, which the mirror points rule out
                    return None;
                }
                if e == start || poly.len() > 64 {
                    break;
                }
            }
            let (cx, cy) = points[i];
            let ring: Vec<(f64, f64)> = circle.iter().map(|&(x, y)| (cx + x, cy + y)).collect();
            let out = clip(ccw(poly), &ccw(ring));
            (out.len() >= 3).then(|| {
                out.into_iter()
                    .map(|(x, y)| [round1(x), round1(y)])
                    .collect()
            })
        })
        .collect()
}

/// Triangles between three systems of the same owner, no side longer than [`FILL_MAX_EDGE`],
/// as the places of their corners in `points`.
pub fn gaps(points: &[(f64, f64)], owner: &[u64]) -> Vec<[usize; 3]> {
    if points.len() < 3 {
        return Vec::new();
    }
    let pts: Vec<Point> = points.iter().map(|&(x, y)| Point { x, y }).collect();
    let t = triangulate(&pts);
    let mut out = Vec::new();
    for tri in t.triangles.chunks(3) {
        let (a, b, c) = (tri[0], tri[1], tri[2]);
        if owner[a] != owner[b] || owner[b] != owner[c] {
            continue;
        }
        let p = [points[a], points[b], points[c]];
        let long = [(0, 1), (1, 2), (0, 2)]
            .iter()
            .map(|&(i, j)| ((p[i].0 - p[j].0).powi(2) + (p[i].1 - p[j].1).powi(2)).sqrt())
            .fold(0.0, f64::max);
        if long > FILL_MAX_EDGE {
            continue;
        }
        // same winding as the cells, so the two never cancel where they overlap under the nonzero fill rule
        out.push(if area2(&p) < 0.0 {
            [c, b, a]
        } else {
            [a, b, c]
        });
    }
    out
}

/// The [`gaps`] with their owner, in map units.
pub fn fills(points: &[(f64, f64)], owner: &[u64]) -> Vec<(u64, [[f64; 2]; 3])> {
    gaps(points, owner)
        .into_iter()
        .map(|t| {
            let corner = |i: usize| [round1(points[i].0), round1(points[i].1)];
            (owner[t[0]], t.map(corner))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_system_gets_its_circle() {
        let pts = vec![(0.0, 0.0), (200.0, 0.0), (0.0, 200.0), (200.0, 200.0)];
        let c = cells(&pts, &[true, false, false, false]);
        let cell = c[0].as_ref().unwrap();
        // far from its neighbours: the clipped cell is the 28-sided circle
        assert_eq!(cell.len(), 28);
        assert!(cell
            .iter()
            .all(|p| ((p[0].powi(2) + p[1].powi(2)).sqrt() - R).abs() < 0.2));
        assert!(c[1].is_none());
    }

    #[test]
    fn close_systems_split_the_space_between_them() {
        let pts = vec![(0.0, 0.0), (20.0, 0.0), (500.0, 500.0)];
        let c = cells(&pts, &[true, true, false]);
        let a = c[0].as_ref().unwrap();
        // nothing of the first cell lies past the halfway line x = 10
        assert!(a.iter().all(|p| p[0] <= 10.05));
        let f = fills(&[(0.0, 0.0), (20.0, 0.0), (10.0, 15.0)], &[1, 1, 1]);
        assert_eq!(f.len(), 1);
        // fills wind the same way as the cells, or the browser cuts holes where they overlap
        let tri: Vec<(f64, f64)> = f[0].1.iter().map(|p| (p[0], p[1])).collect();
        let cell: Vec<(f64, f64)> = a.iter().map(|p| (p[0], p[1])).collect();
        assert!(area2(&tri) > 0.0 && area2(&cell) > 0.0);
    }
}
