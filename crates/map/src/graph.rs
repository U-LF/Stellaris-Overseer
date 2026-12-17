//! The hyperlane graph: lanes, wormholes and owners by system index, routes, and the
//! fewest forts every route has to pass (a minimum vertex cut: an FTL inhibitor stops a
//! fleet in its system, so a set of forts every route crosses seals off what is behind it).

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

use stellaris_save::extract::galaxy::Galaxy;

pub const NONE: usize = usize::MAX;

pub struct Graph {
    /// System id by index.
    pub ids: Vec<u64>,
    pub idx: BTreeMap<u64, usize>,
    pub lanes: Vec<Vec<usize>>,
    /// Active wormhole pairs.
    pub worms: Vec<Vec<usize>>,
    pub owner: Vec<Option<u64>>,
    /// (owner, country): `owner` has closed its borders to `country`.
    pub closed: HashSet<(u64, u64)>,
}

impl Graph {
    pub fn new(g: &Galaxy, owner: &BTreeMap<u64, u64>) -> Self {
        let ids: Vec<u64> = g.systems.iter().map(|s| s.id).collect();
        let idx: BTreeMap<u64, usize> = ids.iter().enumerate().map(|(i, &s)| (s, i)).collect();
        let mut lanes = vec![Vec::new(); ids.len()];
        for s in &g.systems {
            let a = idx[&s.id];
            for (to, _) in &s.lanes {
                if let Some(&b) = idx.get(to) {
                    if !lanes[a].contains(&b) {
                        lanes[a].push(b);
                    }
                    if !lanes[b].contains(&a) {
                        lanes[b].push(a);
                    }
                }
            }
        }
        let mut worms = vec![Vec::new(); ids.len()];
        let by_id: BTreeMap<u64, &stellaris_save::extract::galaxy::GBypass> =
            g.bypasses.iter().map(|b| (b.id, b)).collect();
        for b in g
            .bypasses
            .iter()
            .filter(|b| b.kind == "wormhole" && b.active)
        {
            let (Some(a), Some(other)) = (b.system, b.linked_to.and_then(|l| by_id.get(&l))) else {
                continue;
            };
            let (Some(&ia), Some(&ib)) = (idx.get(&a), other.system.and_then(|s| idx.get(&s)))
            else {
                continue;
            };
            if ia != ib && !worms[ia].contains(&ib) {
                worms[ia].push(ib);
                worms[ib].push(ia);
            }
        }
        let owner = ids.iter().map(|s| owner.get(s).copied()).collect();
        Graph {
            ids,
            idx,
            lanes,
            worms,
            owner,
            closed: g.relations.closed.iter().copied().collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn neighbours(&self, i: usize, worm: bool) -> impl Iterator<Item = usize> + '_ {
        self.lanes[i]
            .iter()
            .chain(if worm {
                self.worms[i].iter()
            } else {
                [].iter()
            })
            .copied()
    }

    /// Jumps from any source; a blocker (a fort) is entered but never left.
    pub fn bfs(
        &self,
        sources: &[usize],
        ok: &dyn Fn(usize) -> bool,
        worm: bool,
        blockers: &dyn Fn(usize) -> bool,
    ) -> (Vec<u32>, Vec<usize>) {
        let mut dist = vec![u32::MAX; self.len()];
        let mut prev = vec![NONE; self.len()];
        let mut q = VecDeque::new();
        for &s in sources {
            if dist[s] == u32::MAX {
                dist[s] = 0;
                q.push_back(s);
            }
        }
        while let Some(u) = q.pop_front() {
            if dist[u] > 0 && blockers(u) {
                continue;
            }
            for v in self.neighbours(u, worm) {
                if dist[v] != u32::MAX || !ok(v) {
                    continue;
                }
                dist[v] = dist[u] + 1;
                prev[v] = u;
                q.push_back(v);
            }
        }
        (dist, prev)
    }

    /// The path from a BFS source to `to`, source first.
    pub fn path(prev: &[usize], to: usize) -> Vec<usize> {
        let mut p = vec![to];
        while prev[*p.last().unwrap()] != NONE {
            p.push(prev[*p.last().unwrap()]);
        }
        p.reverse();
        p
    }

    /// Jumps from a set of systems to every other, through lanes and active wormholes.
    pub fn distance_from(&self, from: &BTreeSet<usize>) -> Vec<u32> {
        let src: Vec<usize> = from.iter().copied().collect();
        self.bfs(&src, &|_| true, true, &|_| false).0
    }
}

/// Fewest systems to cut so no route from `sources` reaches `targets`. Each system
/// `i` that may be cut costs `cap(i)` (None: it cannot be cut); routes only pass
/// systems where `ok` is true and never leave a blocker. Returns None when the
/// targets cannot be sealed off (a source touches a target through uncuttable systems).
pub fn min_cut(
    g: &Graph,
    sources: &[usize],
    targets: &[usize],
    ok: &dyn Fn(usize) -> bool,
    worm: bool,
    blocked: &dyn Fn(usize) -> bool,
    cap: &dyn Fn(usize) -> Option<u64>,
) -> Option<Vec<usize>> {
    const INF: u64 = 1 << 50;
    let n = g.len();
    let (s, t) = (2 * n, 2 * n + 1);
    let mut f = Flow::new(2 * n + 2);
    let usable = |i: usize| !blocked(i) && ok(i);
    for i in 0..n {
        if !usable(i) {
            continue;
        }
        f.add(2 * i, 2 * i + 1, cap(i).unwrap_or(INF));
        for j in g.neighbours(i, worm) {
            if usable(j) {
                f.add(2 * i + 1, 2 * j, INF);
            }
        }
    }
    let mut any_s = false;
    for &x in sources {
        if usable(x) {
            f.add(s, 2 * x, INF);
            any_s = true;
        }
    }
    let mut any_t = false;
    for &x in targets {
        if usable(x) {
            f.add(2 * x + 1, t, INF);
            any_t = true;
        }
    }
    if !any_s || !any_t {
        return Some(Vec::new());
    }
    let v = f.max_flow(s, t);
    if v >= INF {
        return None;
    }
    let side = f.reachable(s);
    let mut cut: Vec<usize> = (0..n)
        .filter(|&i| side[2 * i] && !side[2 * i + 1])
        .collect();
    cut.sort_by_key(|&i| g.ids[i]);
    Some(cut)
}

/// Dinic's max flow.
struct Flow {
    head: Vec<usize>,
    to: Vec<usize>,
    cap: Vec<u64>,
    next: Vec<usize>,
}

impl Flow {
    fn new(n: usize) -> Self {
        Flow {
            head: vec![NONE; n],
            to: Vec::new(),
            cap: Vec::new(),
            next: Vec::new(),
        }
    }

    fn add(&mut self, a: usize, b: usize, c: u64) {
        for (x, y, cc) in [(a, b, c), (b, a, 0)] {
            self.to.push(y);
            self.cap.push(cc);
            self.next.push(self.head[x]);
            self.head[x] = self.to.len() - 1;
        }
    }

    fn levels(&self, s: usize) -> Vec<u32> {
        let mut lv = vec![u32::MAX; self.head.len()];
        lv[s] = 0;
        let mut q = VecDeque::from([s]);
        while let Some(u) = q.pop_front() {
            let mut e = self.head[u];
            while e != NONE {
                if self.cap[e] > 0 && lv[self.to[e]] == u32::MAX {
                    lv[self.to[e]] = lv[u] + 1;
                    q.push_back(self.to[e]);
                }
                e = self.next[e];
            }
        }
        lv
    }

    fn push(&mut self, u: usize, t: usize, f: u64, lv: &[u32], it: &mut [usize]) -> u64 {
        if u == t {
            return f;
        }
        while it[u] != NONE {
            let e = it[u];
            let v = self.to[e];
            if self.cap[e] > 0 && lv[v] == lv[u].wrapping_add(1) {
                let d = self.push(v, t, f.min(self.cap[e]), lv, it);
                if d > 0 {
                    self.cap[e] -= d;
                    self.cap[e ^ 1] += d;
                    return d;
                }
            }
            it[u] = self.next[e];
        }
        0
    }

    fn max_flow(&mut self, s: usize, t: usize) -> u64 {
        let mut total: u64 = 0;
        loop {
            let lv = self.levels(s);
            if lv[t] == u32::MAX {
                return total;
            }
            let mut it = self.head.clone();
            loop {
                let f = self.push(s, t, u64::MAX, &lv, &mut it);
                if f == 0 {
                    break;
                }
                total = total.saturating_add(f);
                if total >= 1 << 50 {
                    return total;
                }
            }
        }
    }

    fn reachable(&self, s: usize) -> Vec<bool> {
        let mut seen = vec![false; self.head.len()];
        seen[s] = true;
        let mut q = VecDeque::from([s]);
        while let Some(u) = q.pop_front() {
            let mut e = self.head[u];
            while e != NONE {
                if self.cap[e] > 0 && !seen[self.to[e]] {
                    seen[self.to[e]] = true;
                    q.push_back(self.to[e]);
                }
                e = self.next[e];
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> Graph {
        let ids: Vec<u64> = (0..n as u64).collect();
        let idx = ids.iter().enumerate().map(|(i, &s)| (s, i)).collect();
        let mut lanes = vec![Vec::new(); n];
        for i in 0..n - 1 {
            lanes[i].push(i + 1);
            lanes[i + 1].push(i);
        }
        Graph {
            ids,
            idx,
            lanes,
            worms: vec![Vec::new(); n],
            owner: vec![None; n],
            closed: HashSet::new(),
        }
    }

    #[test]
    fn cuts_a_line_at_the_cheapest_system() {
        let g = line(6);
        let cut = min_cut(&g, &[0], &[5], &|_| true, false, &|_| false, &|i| {
            Some(if i == 3 { 50 } else { 100 })
        });
        assert_eq!(cut, Some(vec![3]));
        // nothing may be cut: no answer
        let none = min_cut(&g, &[0], &[5], &|_| true, false, &|_| false, &|_| None);
        assert_eq!(none, None);
    }

    #[test]
    fn bfs_stops_at_blockers() {
        let g = line(5);
        let (d, prev) = g.bfs(&[0], &|_| true, false, &|i| i == 2);
        assert_eq!(d[2], 2);
        assert_eq!(d[3], u32::MAX);
        assert_eq!(Graph::path(&prev, 2), vec![0, 1, 2]);
    }
}
