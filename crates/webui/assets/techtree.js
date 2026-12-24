/* Stellaris Overseer: tech tree data and layout engine for the page's tree view.
 *
 * The layout is the one the user approved: every tech hangs off one prerequisite (its
 * highest-tier one in the same area), children sit in the next column with the first child
 * level with its parent, families are packed tightly, and connectors are orthogonal elbows
 * that run only in the gaps between columns, so they never cross a card. Prototypes restyle
 * nodes and lines freely but must keep this geometry (clean, ordered lines; no threads).
 *
 * The data comes from /api/techtree; TT.load(json) replaces it in place (the same objects stay,
 * so code that kept TT.data, TT.byKey or TT.techs sees the new save).
 *
 *   TT.load(treeJson)
 *   TT.techs, TT.byKey, TT.areas, TT.data (the whole tree JSON)
 *   TT.layout({area, hideResearched, showUnavailable, folded, nodeW, nodeH, gapX, gapY, familyGap})
 *      -> {pos: Map(key -> {x, y, d}) (y = node centre), parent, kids, loose: [tech], desc(key),
 *          width, height, colW, nodeW, nodeH, gapX}
 *   TT.elbow(from, to, L, radius) -> SVG path "d" from a parent's right edge to a child's left edge
 *   TT.STATES, TT.RANK, TT.order, TT.stateOf(key), TT.nextTier(areaSummary), TT.search(query, n)
 *   TT.ancestors(L, key), TT.extraPrereqs(L, tech), TT.progressText(tech), TT.WEIGHT_NOTE
 */
(function () {
  'use strict';
  const D = {}, T = [], byKey = new Map(), areas = [];
  function load(data) {
    for (const k of Object.keys(D)) delete D[k];
    Object.assign(D, data || {});
    T.length = 0;
    for (const t of D.techs || []) T.push(t);
    byKey.clear();
    for (const t of T) byKey.set(t.key, t);
    areas.length = 0;
    for (const a of ['physics', 'society', 'engineering']) if (T.some(t => t.area === a)) areas.push(a);
  }
  const AREA_NAME = {physics: 'Physics', society: 'Society', engineering: 'Engineering'};

  // States as the save records them. Pair each with its own glyph, never colour alone.
  const STATES = {
    researched: {label: 'Researched', help: 'Already researched'},
    researching: {label: 'Researching', help: 'Being researched now'},
    option: {label: 'Offered now', help: 'One of the options you can pick right now'},
    available: {label: 'Ready', help: 'Requirements met: can show up as an option'},
    locked: {label: 'Locked', help: 'Needs other techs first'},
    maybe_unavailable: {label: 'May not be available', help: 'Your empire may not meet its conditions'}
  };
  const RANK = {researching: 0, option: 1, available: 2, locked: 3, researched: 4, maybe_unavailable: 5};
  const order = (a, b) => a.tier - b.tier || RANK[a.state] - RANK[b.state] || a.name.localeCompare(b.name);
  const WEIGHT_NOTE = 'base weight from game files, actual draw chance depends on modifiers';

  function layout(o) {
    o = o || {};
    const NW = o.nodeW || 214, NH = o.nodeH || 50, GX = o.gapX || 64, VG = o.gapY == null ? 8 : o.gapY, FAM = o.familyGap == null ? 26 : o.familyGap;
    const COL = NW + GX;
    const folded = o.folded instanceof Set ? o.folded : new Set(o.folded || []);
    const visible = t => t.area === o.area
      && !(o.hideResearched && t.state === 'researched')
      && (o.showUnavailable || t.state !== 'maybe_unavailable');
    const vis = T.filter(visible), set = new Set(vis.map(t => t.key));
    const parent = new Map(), kids = new Map();
    for (const t of vis) {
      const c = t.prerequisites.filter(k => set.has(k)).map(k => byKey.get(k));
      if (!c.length) continue;
      c.sort((a, b) => b.tier - a.tier || order(a, b));
      parent.set(t.key, c[0].key);
      if (!kids.has(c[0].key)) kids.set(c[0].key, []);
      kids.get(c[0].key).push(t.key);
    }
    for (const list of kids.values()) list.sort((a, b) => order(byKey.get(a), byKey.get(b)));
    const descMemo = new Map();
    const desc = k => { if (descMemo.has(k)) return descMemo.get(k); const n = (kids.get(k) || []).reduce((s, c) => s + 1 + desc(c), 0); descMemo.set(k, n); return n; };
    const rel = new Map();
    function merge(top, bot, r, off) {
      for (let d = 0; d < r.top.length; d++) {
        if (d < top.length) { top[d] = Math.min(top[d], r.top[d] + off); bot[d] = Math.max(bot[d], r.bot[d] + off); }
        else { top.push(r.top[d] + off); bot.push(r.bot[d] + off); }
      }
    }
    // per-column top/bottom contours relative to the node's centre
    function lay(k) {
      const ch = folded.has(k) ? [] : (kids.get(k) || []);
      if (!ch.length) return {top: [-NH / 2], bot: [NH / 2]};
      let top = null, bot = null; const offs = [];
      for (const c of ch) {
        const r = lay(c);
        let off = 0;
        if (top) {
          off = -Infinity;
          for (let d = 0; d < Math.min(bot.length, r.top.length); d++) off = Math.max(off, bot[d] + VG - r.top[d]);
          merge(top, bot, r, off);
        } else { top = r.top.slice(); bot = r.bot.slice(); }
        offs.push(off);
      }
      ch.forEach((c, i) => rel.set(c, offs[i])); // first child level with the parent
      return {top: [-NH / 2, ...top], bot: [NH / 2, ...bot]};
    }
    const roots = vis.filter(t => !parent.has(t.key));
    const loose = roots.filter(t => !kids.has(t.key)).sort(order);
    const trees = roots.filter(t => kids.has(t.key)).sort(order);
    let top = null, bot = null; const rootY = new Map();
    for (const r of trees) {
      const c = lay(r.key);
      let off;
      if (top) {
        off = -Infinity;
        for (let d = 0; d < Math.min(bot.length, c.top.length); d++) off = Math.max(off, bot[d] + FAM - c.top[d]);
        merge(top, bot, c, off);
      } else { off = -c.top[0]; top = c.top.map(v => v + off); bot = c.bot.map(v => v + off); }
      rootY.set(r.key, off);
    }
    const pos = new Map();
    const place = (k, d, y) => {
      pos.set(k, {x: d * COL, y, d});
      if (!folded.has(k)) for (const c of kids.get(k) || []) place(c, d + 1, y + rel.get(c));
    };
    for (const r of trees) place(r.key, 0, rootY.get(r.key));
    const minY = top ? Math.min(...top) : 0;
    for (const p of pos.values()) p.y -= minY;
    const depth = top ? top.length : 0;
    return {pos, parent, kids, loose, desc, folded, roots: trees,
      width: Math.max(0, depth * COL - GX), height: top ? Math.max(...bot) - minY : 0,
      colW: COL, nodeW: NW, nodeH: NH, gapX: GX};
  }

  // Orthogonal connector with rounded corners; the vertical run sits in the middle of the gap.
  function elbow(a, b, L, radius) {
    const NW = L ? L.nodeW : 214, GX = L ? L.gapX : 64;
    const x0 = a.x + NW, y0 = a.y, x1 = b.x, y1 = b.y, xm = x0 + GX / 2;
    const dy = y1 - y0;
    if (Math.abs(dy) < 0.5) return `M${x0},${y0}H${x1}`;
    const r = Math.min(radius == null ? 10 : radius, Math.abs(dy) / 2), s = Math.sign(dy);
    if (r <= 0) return `M${x0},${y0}H${xm}V${y1}H${x1}`;
    return `M${x0},${y0}H${xm - r}Q${xm},${y0} ${xm},${y0 + s * r}V${y1 - s * r}Q${xm},${y1} ${xm + r},${y1}H${x1}`;
  }

  const ancestors = (L, k) => { const out = []; for (let c = k; L.parent.has(c); c = L.parent.get(c)) out.push(L.parent.get(c)); return out; };
  // Prerequisites other than the one the line comes from, not researched yet.
  const extraPrereqs = (L, t) => t.prerequisites.filter(k => k !== (L ? L.parent.get(t.key) : null) && !(D.has_save && byKey.get(k) && byKey.get(k).state === 'researched'));

  // Next tier for an area summary (D.areas[i]): {tier, need, have} or null when all are open.
  function nextTier(a) {
    for (const [t, need] of Object.entries(D.tiers).map(([t, n]) => [+t, n]).sort((x, y) => x[0] - y[0])) {
      if (need <= 0) continue;
      const have = (a.researched_by_tier || {})[t - 1] || 0;
      if (have < need) return {tier: t, need, have};
    }
    return null;
  }

  // The save records points put in, not the real cost after modifiers: never show a percentage.
  const fmt = v => v == null ? '–' : Math.round(v).toLocaleString('en-US');
  // What a tech costs this empire: base cost × the save's tech cost factor
  // (galaxy tech cost setting and empire size, as the game's tooltip shows).
  const costFor = t => t == null || t.cost == null ? null : Math.round(t.cost * (D.cost_mult || 1));
  const costWhy = t => {
    if (!D.cost_mult || t.cost == null) return 'Base cost from the game files';
    const pct = Math.round((D.cost_mult / (D.cost_setting || 1) - 1) * 100);
    const sw = speedWhy(t);
    return `Base ${fmt(t.cost)}` + (D.cost_setting && D.cost_setting !== 1 ? ` × ${D.cost_setting} galaxy tech cost` : '') +
      (D.empire_size != null ? ` · empire size ${fmt(Math.round(D.empire_size))}: +${pct}%` : '') + (sw ? `\n${sw}` : '');
  };
  // "15 months" under two years, then years and months ("3 years 10 months"), never decimal years
  const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;
  // durations: years and months, or decimal years when wire control's display says so (under two years: months either way)
  const decimal = () => !!(window.MF && window.MF.pref && window.MF.pref('time') === 'dec');
  const decYears = mo => { const y = Math.round(mo / 1.2) / 10; return `${y} ${y === 1 ? 'year' : 'years'}`; };
  const yearsMonths = mo => mo < 24 ? plural(mo, 'month') : decimal() ? decYears(mo) : plural(Math.floor(mo / 12), 'year') + (mo % 12 ? ' ' + plural(mo % 12, 'month') : '');
  // the same for a sentence the server wrote ("All stages take 13 years 7 months …")
  const durWords = text => !decimal() || text == null ? text : String(text).replace(/(?<![\d.])(\d+) years?(?: (\d+) months?)?\b/g, (_, y, m) => decYears(+y * 12 + (+m || 0)));
  const timeText = m => m == null ? null : m < 1 ? 'under a month' : yearsMonths(Math.ceil(m));
  // short form for tight columns: "7Y 2M", "9M", or "7.2Y" with decimal years
  const timeShort = m => {
    const r = Math.ceil(m), y = Math.floor(r / 12), mo = r % 12;
    if (decimal()) return r < 24 ? `${r}M` : `${Math.round(r / 1.2) / 10}Y`;
    return y ? `${y}Y${mo ? ' ' + mo + 'M' : ''}` : `${mo}M`;
  };
  // Research speed for a tech: its area's bonus plus its categories' bonuses
  // (progress a month = research a month × (1 + speed), as the game counts it).
  const speedFor = t => t == null ? 0 : ((D.speed || {})[t.area] || 0) + (t.category_keys || []).reduce((a, c) => a + ((D.category_speed || {})[c] || 0), 0);
  const speedWhy = t => {
    const parts = (D.speed_sources || []).filter(([, scope]) => scope === 'all' || scope === (t && t.area) || (t && (t.category_keys || []).includes(scope)));
    return parts.length ? `Research speed ${speedFor(t) >= 0 ? '+' : ''}${Math.round(speedFor(t) * 100)}%: ` + parts.map(([n, , v]) => `${n} ${v >= 0 ? '+' : ''}${Math.round(v * 100)}%`).join(', ') : '';
  };
  // months of research left at `perMonth` research a month, with the research speed bonus
  const monthsFor = (t, perMonth) => { const c = costFor(t); const r = perMonth * (1 + speedFor(t)); return c == null || !(r > 0) ? null : Math.max(0, c - (t.progress || 0)) / r; };
  const progressText = (t, perMonth) => {
    const c = costFor(t);
    if (t.state === 'researched') return `Researched · cost ${fmt(c)}`;
    const left = timeText(monthsFor(t, perMonth));
    return (t.progress != null ? `${fmt(Math.min(t.progress, c || t.progress))} of ${fmt(c)}` : `Cost ${fmt(c)}`) + (left ? ` · ${left} left` : '');
  };

  function search(q, n) {
    const words = String(q || '').trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    return T.filter(t => words.every(w => (t.name + ' ' + t.key).toLowerCase().includes(w)))
      .sort((a, b) => (a.name.toLowerCase().startsWith(words[0]) ? 0 : 1) - (b.name.toLowerCase().startsWith(words[0]) ? 0 : 1) || RANK[a.state] - RANK[b.state] || a.name.localeCompare(b.name))
      .slice(0, n || 8);
  }

  window.TT = {
    data: D, techs: T, byKey, areas, AREA_NAME, STATES, RANK, order, WEIGHT_NOTE,
    stateOf: k => (byKey.get(k) || {}).state,
    layout, elbow, ancestors, extraPrereqs, nextTier, progressText, costFor, costWhy, monthsFor, speedFor, speedWhy, timeText, timeShort, yearsMonths, durWords, search, load
  };
})();
