/* MAP: one galaxy map that changes what it shows by what you are using it for.
 * Layers: THREATS (who to fortify against) · DEFENCE (forts, backups, what falls between) · POLITICS (wars, plans, pacts) ·
 * RESOURCES (what each system makes) · MEGASTRUCTURES (worth it or not) · MONSTERS · GATES · ALL.
 * System names can be off (hover shows one); clicking a system opens what is in it and the best way there. */
(function () {
  'use strict';
  const MF = window.MF, A = window.Overseer, esc = A.esc, H = MF.H;
  MF.VIEWS.push(['map', 'MAP']);
  const X = window.GAL = {esc};
  X.isMe = o => o != null && String(o) === X.ME;
  X.n = (n, one, many) => `${n} ${n === 1 ? one : many || one + 's'}`;
  X.lastSys = null;   // the system open in the drawer, kept over a new save of the same campaign
  X.lastFile = null;  // or the fallen empire
  X.fileTab = 'glance';   // the part of its record on show
  X.lastSw = {names: false, blocs: false};   // the map's two switches, carried over a change of the Other empires setting
  X.k = v => v == null ? '–' : Math.abs(v) >= 1000 ? (v / 1000).toFixed(Math.abs(v) >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'k' : String(Math.round(v));
  X.sg = v => (v > 0 ? '+' : v < 0 ? '−' : '') + X.k(Math.abs(v));
  X.num = v => Math.round(v).toLocaleString('en-US');
  X.ico = (k, cls) => H.img('resources', k, cls || 'g-ri') || `<i class="g-ri none"></i>`;

  // ------------------------------------------------------------------ data
  let loading = null, loadedMode = null;
  /* wire control's "Other empires": all · intel (only what your intel shows, as in the game) · off (none met) */
  X.mode = () => (MF.pref ? MF.pref('intel') : 'all');
  let asked = 0;
  X.load = () => loading || (loading = ((m, st, n) => (loadedMode = m, fetch('/api/map' + (m === 'all' ? '' : '?view=' + m), {cache: 'no-store'})).then(r => r.json()).then(d => {
    if (n !== asked) return X.load();   // reset meanwhile, and asked for again
    if (MF.S.st !== st || X.mode() !== m) { loading = null; return X.load(); }   // another save or setting by now: this galaxy is the old one's
    if (!d || d.error) throw new Error(d && d.error || 'No map data');
    X.data = prep(d);
    return X.data;
  }))(X.mode(), MF.S.st, ++asked));
  X.loadedMode = () => loadedMode;
  /* the galaxy as another "Other empires" setting shows it, for Copy brief: the map's own data
     when that is the one asked for, else fetched and kept apart from the view's */
  let views = {};
  X.loadView = m => {
    const st = MF.S.st;   // a galaxy is only good for the save it came from
    if (m === loadedMode && X.data && X.data._for === st) return Promise.resolve(X.data);
    if (views[m] && views[m].st === st) return views[m].p;
    const v = views[m] = {st, p: fetch('/api/map' + (m === 'all' ? '' : '?view=' + m), {cache: 'no-store'}).then(r => r.json()).then(d => {
      if (!d || d.error) throw new Error(d && d.error || 'No map data');
      return Object.assign(prep(d, true), {_for: st});
    }).catch(e => { if (views[m] === v) delete views[m]; throw e; })};
    return v.p;
  };
  /* a new save: drop the old galaxy, the next visit to the map fetches the new one */
  X.reset = () => { loading = null; X.data = null; X.err = null; views = {}; };
  function prep(d, apart) {
    d._for = MF.S.st;
    X.ME = String(d.me_id != null ? d.me_id : (d.you && d.you.id) || '0');
    d.sys = new Map(d.systems.map(s => [s.id, s]));
    d.byName = new Map(d.systems.map(s => [s.n, s.id]));
    d.sxBy = new Map(Object.entries(d.sx).map(([k, v]) => [+k, v]));
    d.edges = []; d.adj = new Map();
    for (const s of d.systems) {
      d.adj.set(s.id, s.l.map((t, i) => [t, s.ll[i] || 20]));
      for (const t of s.l) if (t > s.id && d.sys.has(t)) d.edges.push([s.id, t]);
    }
    for (const w of d.links) if (d.adj.has(w.a) && d.adj.has(w.b)) { d.adj.get(w.a).push([w.b, 12, 'worm']); d.adj.get(w.b).push([w.a, 12, 'worm']); }
    d.boardBy = new Map(d.board.map(b => [b.id, b]));
    for (const b of d.board) for (const m of b.group || []) if (!d.boardBy.has(m)) d.boardBy.set(m, b);
    d.moveBy = new Map(d.moves.map(m => [m.id, m]));
    d.evBy = new Map(d.events.map(e => [e.id, e]));
    d.colSet = new Set(d.colonies.map(c => c.sys));
    d.fortSet = new Set(d.forts.map(f => f.sys));
    d.levels = {fortify: d.board.filter(b => b.level === 'fortify'), watch: d.board.filter(b => b.level === 'watch'), ignore: d.board.filter(b => b.level === 'ignore')};
    d.closedSet = new Set(d.closed.map(String));
    d.raiders = new Set((d.marauders || []).filter(c => c.hostile).map(c => String(c.id)));   // clans that attack anyone who comes in
    d.feSet = new Set(Object.keys(d.empires).filter(id => d.empires[id].kind === 'fallen_empire'));
    d.mine = d.systems.filter(s => X.isMe(s.o)).map(s => s.id);
    d.megaById = new Map(d.megas.map(m => [m.id, m]));
    d.creBy = new Map(d.creatures.map(c => [String(c.id), c]));
    d.fileBy = new Map((d.fallen || []).map(f => [String(f.id), f]));   // fallen empires you know enough about
    d.defBy = new Map(d.def.map(t => [t.id, t]));
    const holdSys = new Set((d.fortplan.hold || []).map(x => x.sys));
    const bastDef = Math.max(0, ...d.forts.map(f => { const sb = (d.sxBy.get(f.sys) || {}).sb; return sb && sb.role && sb.role.k === 'fort' ? sb.def : 0; }));
    for (const f of d.forts) {
      const sb = (d.sxBy.get(f.sys) || {}).sb || {};
      f.role = sb.role || {k: 'empty', name: 'Starbase'}; f.def = sb.def || 0;
      f.holds = holdSys.has(f.sys); f.soft = f.holds && f.role.k !== 'fort';
    }
    d.bastionDef = bastDef;
    // jumps from your space, ignoring borders
    d.jumps = new Map(d.mine.map(i => [i, 0]));
    const q = [...d.mine];
    while (q.length) { const i = q.shift(); for (const [t] of d.adj.get(i)) if (!d.jumps.has(t)) { d.jumps.set(t, d.jumps.get(i) + 1); q.push(t); } }
    // wormholes, nearest first: both ends of one wear the same number, on the map and in the Gates list
    const wd = i => d.jumps.has(i) ? d.jumps.get(i) : 99;
    d.wormPairs = d.gates.worm.filter(w => d.sys.has(w.a) && d.sys.has(w.b))
      .sort((a, b) => Math.min(wd(a.a), wd(a.b)) - Math.min(wd(b.a), wd(b.b))).map((w, i) => Object.assign({}, w, {n: i + 1}));
    // everything a system makes: colonies + stations + megastructures
    d.makes = new Map();
    for (const [i, x] of d.sxBy) { const m = Object.assign({}, x.out || {}); d.makes.set(i, m); }
    for (const mg of d.megas) {
      if (!mg.makes) continue;
      const m = d.makes.get(mg.sys) || {}; d.makes.set(mg.sys, m);
      for (const [r, v] of Object.entries(mg.makes)) m[r] = (m[r] || 0) + v;
    }
    d.resName = new Map(d.res.map(r => [r.key, r.name]));
    if (!apart) X.data = d;
    return d;
  }
  X.empName = o => o == null ? 'Unclaimed' : X.isMe(o) ? 'You' : (X.data.empires[String(o)] || {}).name || 'Unknown';
  X.rgb = o => { const e = X.data.empires[String(o)]; return e ? `rgb(${e.color.join(',')})` : 'transparent'; };
  X.level = o => o == null ? null : X.isMe(o) ? 'you' : (X.data.empires[String(o)] || {}).level || 'ignore';
  X.sname = i => (X.data.sys.get(i) || {}).n || '?';
  X.jumpsTxt = i => { const j = X.data.jumps.get(i); return j == null ? '' : j === 0 ? 'Yours' : j === 1 ? '1 jump away' : j + ' jumps away'; };

  // ------------------------------------------------------------------ words and small pieces
  X.LV = {fortify: 'FORTIFY', watch: 'WATCH', ignore: 'IGNORE', you: 'YOU', event: 'IF IT FIRES'};
  X.VD = {do: 'DO IT', consider: 'WORTH A LOOK', skip: 'SKIP'};
  X.chip = (lv, solid) => `<span class="g-chip lv-${lv}${solid ? ' solid' : ''}">${X.LV[lv] || lv}</span>`;
  X.vchip = v => `<span class="g-chip vd-${v}">${X.VD[v]}</span>`;
  X.sw = id => `<i class="g-sw" style="--ec:${X.rgb(id)}"></i>`;
  X.bars = (you, them, themLabel, cls) => {
    const m = Math.max(you, them) || 1;
    return `<div class="g-bars">
      <div class="g-bar you"><span>You</span><b style="width:${(100 * you / m).toFixed(1)}%"></b><em>${X.k(you)}</em></div>
      <div class="g-bar them ${cls || ''}"><span>${esc(themLabel || 'Them')}</span><b style="width:${Math.max(1.5, 100 * them / m).toFixed(1)}%"></b><em>${X.k(them)}</em></div></div>`;
  };
  /* a fleet you only know by the game's relative word (intel 30 to 89), or not at all */
  X.PWM = {Overwhelming: 'far stronger than yours', Superior: 'stronger than yours', Equivalent: 'about as strong as yours', Inferior: 'weaker than yours', Pathetic: 'much weaker than yours', Unknown: 'needs intel 30 to see'};
  const PWS = ['Pathetic', 'Inferior', 'Equivalent', 'Superior', 'Overwhelming'];
  X.pwMean = w => w === 'Unknown' && X.data && X.data.fog && X.data.fog.view === 'off' ? 'other empires are hidden' : X.PWM[w] || '';
  X.pwTag = w => `<em class="g-pw w-${esc(w.toLowerCase())}" title="${esc(X.pwMean(w))}">${esc(w)}</em>`;
  /* five steps, the game's words: the one their fleet sits on is filled, yours is the middle one */
  X.pwScale = (w, label) => `<div class="g-pws${w === 'Unknown' ? ' unk' : ''}"><span>${esc(label || 'Them')}</span><i>${PWS.map(x => `<b class="${x === w ? 'on' : ''}${x === 'Equivalent' ? ' mid' : ''}" title="${x}"></b>`).join('')}</i><em>${esc(w)}</em><small>${esc(X.pwMean(w))}</small></div>`;
  X.shrink = (label, a, b) => `<div class="g-shr ${b < a ? 'good' : b > a ? 'bad' : ''}"><span>${esc(label)}</span><b>${a}</b><i>→</i><b>${b}</b></div>`;
  X.facts = list => list && list.length ? `<ul class="g-facts">${list.map(f => `<li>${esc(f)}</li>`).join('')}</ul>` : '';
  X.sysBtn = (i, cls) => `<button class="g-sb ${cls || ''}" data-go="${i}">${esc(X.sname(i))}</button>`;
  X.sysChips = (ids, claimed) => `<div class="g-sysc">${ids.map(i => `<button data-go="${i}" class="${claimed && claimed.includes(X.sname(i)) ? 'cl' : ''}">${esc(X.sname(i))}</button>`).join('')}</div>`;
  X.resRow = (m, n) => {
    const e = Object.entries(m || {}).filter(([, v]) => Math.abs(v) >= .5).sort((a, b) => b[1] * (X.data.prices[b[0]] || 1) - a[1] * (X.data.prices[a[0]] || 1)).slice(0, n || 8);
    return e.length ? `<span class="g-res">${e.map(([r, v]) => `<span title="${esc(X.data.resName.get(r) || r)}">${X.ico(r)}<b>${X.k(v)}</b></span>`).join('')}</span>` : '';
  };
  X.odds = (them) => { const you = X.data.you.power, r = them / you; return r < .35 ? ['o-win', 'Easy win'] : r < .8 ? ['o-win', 'You win'] : r < 1.25 ? ['o-close', 'Close fight'] : ['o-lose', 'You lose']; };

  /* -------- one power */
  X.boardRow = (b, open) => `<li class="g-row lv-${b.level}${open ? ' open' : ''}" data-b="${b.id}">
      <button class="g-rh">${X.sw(b.id)}<span class="g-rn"><b>${esc(b.label || b.name)}</b><small>${esc(b.why)}</small></span>
        <span class="g-rp">${b.pw ? X.pwTag(b.pw) : `<em>${X.k(b.side || b.power)}</em>`}<small>${b.jumps == null ? '' : b.jumps + (b.jumps === 1 ? ' jump' : ' jumps')}</small></span></button>
      <div class="g-rb">${open ? X.boardBody(b) : ''}</div></li>`;
  X.boardBody = b => {
    const d = X.data, you = d.you.power;
    let h = '';
    if (b.kind === 'empire' && b.pw) h += X.pwScale(b.pw, b.group ? 'Their side' : 'Them');
    else if (b.kind === 'empire' && (b.side || b.power)) h += X.bars(you, b.side || b.power, b.group ? 'Their side' : 'Them', 'lv-' + b.level);
    h += X.facts(b.facts);
    if (b.act) h += `<p class="g-act"><span>Do</span>${esc(b.act)}</p>`;
    const t = d.defBy.get(b.id);
    if (t) h += `<button class="g-link" data-def="${t.id}">Where to put the forts →</button>`;
    if (b.move && d.moveBy.has(b.move)) { const m = d.moveBy.get(b.move); h += `<button class="g-link" data-move="${m.id}">${m.verdict === 'skip' ? 'Why not attack them' : 'The move'}: ${esc(m.title)} →</button>`; }
    if (b.event && d.evBy.has(b.event)) h += `<button class="g-link" data-ev="${b.event}">${esc(d.evBy.get(b.event).title)} →</button>`;
    // a marauder clan is an empire, not a monster: its fleets, what hurts them and what you can do with it live here
    const clan = b.kind === 'marauders' && (d.marauders || []).find(c => String(c.id) === String(b.id));
    if (clan) h += X.creBody(clan);
    if (d.fileBy.has(String(b.id))) h += `<button class="g-link" data-file="${b.id}">Open their record →</button>`;
    return h;
  };
  /* -------- one move: now with exact targets and the way there */
  X.moveBody = m => {
    const d = X.data;
    let h = `<p class="g-one">${esc(m.one)}</p>`;
    if (m.numbers) h += X.shrink('Colonies open to ' + esc(m.numbers.vs), m.numbers.colonies, m.numbers.colonies_after || 0) + X.shrink('Pops open to ' + esc(m.numbers.vs), X.k(m.numbers.open_before), X.k(m.numbers.open_after || 0));
    if (m.enemy) h += (m.ew ? X.pwScale(m.ew, 'Their side') : X.bars(m.you, m.enemy_power, 'Their side', 'lv-watch')) + `<p class="g-who">${m.enemy.map(e => `${esc(e.name)} ${e.w ? X.pwTag(e.w) : `<b>${X.k(e.power)}</b>`}`).join(' · ')}</p>`;
    if (m.pins) h += `<div class="g-sub">Exactly where</div><div class="g-pins">${m.pins.map(p => `<button data-go="${p.sys}"><b>${esc(X.sname(p.sys))}</b><span>${esc(p.label)}</span></button>`).join('')}</div>`;
    if (m.take_ids) h += `<div class="g-sub">Take ${m.take_ids.length} system${m.take_ids.length > 1 ? 's' : ''}${m.claimed && m.claimed.length ? ` · <span class="g-clk">✓ already claimed</span>` : ''}</div>` + X.sysChips(m.take_ids, m.claimed);
    if (m.gain) h += `<div class="g-gain">${m.gain.map(g => `<div class="${g.extra ? 'x' : ''}"><span>${esc(g.name)}</span><b>${g.value != null ? '+' + g.value + ' a month' : ''}</b></div>`).join('')}</div>`;
    if (m.lanes) h += X.shrink('Lanes into your space', m.lanes[0], m.lanes[1]);
    if (m.claim_cost != null) h += `<div class="g-cost"><span>Claims to make</span><b>${m.claim_cost} influence</b><small>you have ${d.you.influence}</small></div>`;
    if (m.route && m.route.to.length) h += `<div class="g-sub">The way there</div><div class="g-routebox" data-routefor="${m.id}"></div>`;
    if (m.rows) h += `<ul class="g-skip">${m.rows.map(r => `<li><b>${esc(r.name)}</b><span>${esc(r.owner)} · ${X.n(r.jumps, 'jump')}</span><em>${esc(r.why)}</em></li>`).join('')}</ul>`;
    h += X.facts(m.facts);
    return h;
  };
  X.evBody = e => `<p class="g-one">${esc(e.when)}</p>${e.odds ? `<div class="g-odds">${esc(e.odds)}</div>` : ''}${X.facts(e.facts)}${(e.do || []).map(t => `<p class="g-act"><span>Do</span>${esc(t)}</p>`).join('')}`;

  /* -------- what each pick shows */
  /* who is on which side. A planned war: the planner and its federation; against it, the target, its federation,
     its defence pacts and its overlord (overlords defend their subjects). */
  X.polSides = () => {
    const d = X.data, P = d.pol;
    const fedOf = id => P.feds.find(f => f.members.includes(String(id)));
    const pactsOf = id => P.pacts.filter(p => p.map(String).includes(String(id))).map(p => String(p[0]) === String(id) ? String(p[1]) : String(p[0]));
    const ovOf = id => P.subjects.filter(([, sb]) => String(sb) === String(id)).map(([ov]) => String(ov));
    const plans = P.plans.map(p => {
      const fa = fedOf(p.a), fd = fedOf(p.b);
      const a = [String(p.a), ...(fa ? fa.members.filter(m => m !== String(p.a)) : [])];
      const dd = [String(p.b), ...(fd ? fd.members.filter(m => m !== String(p.b)) : []), ...pactsOf(p.b), ...ovOf(p.b)].filter((x, i, A) => A.indexOf(x) === i && !a.includes(x));
      return Object.assign({}, p, {sa: a, sd: dd});
    });
    return {wars: P.wars, plans, pacts: P.pacts.map(([a, b]) => ({a: String(a), b: String(b)})), subjects: P.subjects.map(([ov, sb]) => ({ov: String(ov), sb: String(sb)}))};
  };
  X.sel = {
    board(b) {
      const d = X.data, ids = b.group || [b.id], m = b.map || {};
      const own = d.systems.filter(s => ids.includes(String(s.o))).map(s => s.id);
      const ev = b.event && d.evBy.get(b.event);
      return {tint: ids, focus: m.door ? m.door.flat() : own.length < 40 ? own : own.filter(i => (d.jumps.get(i) || 99) <= 6), door: m.door, plan: m.plan, nogo: m.nogo, forts: m.forts, spots: ev ? ev.spots : null};
    },
    move(m) {
      const mm = m.map || {}, s = {tint: mm.tint || [], focus: mm.focus, take: mm.take, plan: mm.plan, door: mm.door, mega: m.kind === 'skip' ? mm.focus : null, pins: m.pins};
      if (m.pins) s.focus = m.pins.map(p => p.sys).concat(m.route ? [] : mm.focus || []);
      if (m.route && m.route.to.length) s.route = X.routeMany(m.route.to, m.route.war);
      if (s.route) s.focus = (s.focus || []).concat(s.route.path);
      return s;
    },
    ev(e) {
      const s = e.spots || [], d = X.data;
      const focus = s.filter(x => !['lgate', 'khan_far', 'rim'].includes(x.kind)).map(x => x.sys);
      const fe = [...d.feSet];
      if (e.id === 'fe_wake') return {tint: fe, focus: d.systems.filter(x => fe.includes(String(x.o))).map(x => x.id), focusMine: true};
      const links = e.links && e.links.length ? e.links : null;
      return {spots: s, links, focus: focus.length ? focus : s.map(x => x.sys), focusMine: e.id === 'lgates' || e.id === 'endgame', tint: e.tint || []};
    },
    news() { const d = X.data, ids = [...new Set(d.pol.plans.flatMap(p => [String(p.a), String(p.b)]))]; return {tint: ids, focus: d.systems.filter(x => ids.includes(String(x.o))).map(x => x.id)}; },
    /* a fallen empire: its space, what never to settle around it, its Holy Worlds or what you broke its rule with */
    file(f) {
      const own = X.data.systems.filter(s => String(s.o) === String(f.id)).map(s => s.id);
      return {tint: [String(f.id)], nogo: f.nogo, pins: f.pins.map(p => ({sys: p.sys, label: p.name})), focus: own.concat(f.nogo, f.pins.map(p => p.sys))};
    },
    /* one threat's defence: front line, backup line, what falls between, the ways in */
    def(t, opt) {
      opt = opt || 'layered';
      const front = opt === 'deep' ? [] : t.line1, back = opt === 'front' ? [] : t.backup;
      const zone = opt === 'front' ? [] : t.between.filter(i => !t.backup.includes(i) && !(opt === 'layered' && t.line1.includes(i)) && !t.stoppers.includes(i));
      const bc = X.data.boardBy.get(t.id), ev = X.data.evBy.get(t.id === 'worms' ? 'voidworms' : t.id);
      return {tint: bc && bc.group ? bc.group : /^\d+$/.test(t.id) ? [t.id] : ev ? ev.tint || [] : [], plan: front, backup: back, forts: t.stoppers,
        zone, zoneKind: opt === 'deep' ? 'lost' : 'risk', paths: t.paths, focus: front.concat(back, t.stoppers, zone, t.doors.flat()), heavy: t.heavy};
    },
    fortplan() {
      const d = X.data, fp = d.fortplan;
      return {fp: true, forts: fp.hold.map(h => h.sys), focus: fp.sites.filter(x => x.when === 'now').map(x => x.sys).concat(fp.hold.map(h => h.sys))};
    },
    war(w) {
      const ids = w.a.concat(w.d).map(x => x.id), d = X.data;
      return {tint: ids, warIdx: d.pol.wars.indexOf(w), focus: d.systems.filter(s => ids.includes(String(s.o))).map(s => s.id), warSides: {a: w.a.map(x => x.id), d: w.d.map(x => x.id)}};
    },
    plan(n) {
      const p = X.pol.plans[n], ids = p.sa.concat(p.sd), d = X.data;
      return {tint: ids, planIdx: n, focus: d.systems.filter(s => ids.includes(String(s.o))).map(s => s.id), warSides: {a: p.sa, d: p.sd}};
    },
    group(ids) {
      ids = ids.map(String); const d = X.data;
      return {tint: ids, focus: d.systems.filter(s => ids.includes(String(s.o))).map(s => s.id)};
    },
    pair(a, b, kind, n) {
      const ids = [String(a), String(b)], d = X.data;
      return {tint: ids, pactIdx: kind === 'pact' ? n : null, focus: d.systems.filter(s => ids.includes(String(s.o))).map(s => s.id), pairKind: kind};
    },
    sys(i) { return {pin: i, focus: [i]}; }
  };

  // ------------------------------------------------------------------ routes: shortest, least resistance, fewest losses
  /* Entering a system costs 1 plus its lane length; any fight there costs more the closer it is to your fleet's strength.
     Closed borders and fallen empires block the way unless you are at war with the owner; fights you would lose block it too. */
  X.resist = (i, war) => {
    const x = X.data.sxBy.get(i) || {}, out = [], foe = o => war.has(String(o)) || X.data.raiders.has(String(o));
    if (x.sb && foe(x.sb.o) && x.sb.unseen) out.push({what: `${x.sb.lvl}`, who: x.sb.o, power: X.data.you.power * .5, unknown: true});
    else if (x.sb && foe(x.sb.o) && x.sb.def > 0) out.push({what: `${x.sb.lvl}`, who: x.sb.o, power: x.sb.def});
    for (const f of x.fl || []) if (foe(f[0]) && f[1] > 0) out.push({what: f[3], who: f[0], power: f[1]});
    for (const m of x.mon || []) if (m[3] && m[2] > 0) out.push({what: m[1], who: 'm' + m[0], power: m[2], monster: true});
    return out;
  };
  X.passable = (i, war) => {
    const s = X.data.sys.get(i), o = s.o == null ? null : String(s.o);
    if (o == null || X.isMe(o) || war.has(o)) return true;
    if (X.data.feSet.has(o)) return false;
    return !X.data.closedSet.has(o);
  };
  X.route = (to, war) => {
    const d = X.data, W0 = new Set((war || []).map(String)), you = d.you.power;
    const T = d.sys.get(to); if (!T) return null;
    if (T.o != null && !X.isMe(T.o) && !X.passable(to, W0)) W0.add(String(T.o));       // to get in at all you need a war with the owner
    // pass 1: only the wars given. pass 2 (if that fails): closed borders become wars too, at a price, so we can say which ones
    const run = open => {
      const dist = new Map(), prev = new Map(), pq = [];
      for (const i of d.mine) { dist.set(i, 0); pq.push([0, i]); }
      const pop = () => { let bi = 0; for (let j = 1; j < pq.length; j++) if (pq[j][0] < pq[bi][0]) bi = j; return pq.splice(bi, 1)[0]; };
      while (pq.length) {
        const [c, i] = pop(); if (c > dist.get(i)) continue; if (i === to) break;
        for (const [t, len] of d.adj.get(i)) {
          const o = d.sys.get(t).o == null ? null : String(d.sys.get(t).o);
          let W = W0, extra = 0;
          if (!X.passable(t, W0)) {
            if (!open || !o || d.feSet.has(o)) continue;
            W = new Set(W0); W.add(o); extra = 6;                         // a new war: worth about six jumps of detour
          }
          const R = X.resist(t, W).reduce((a, f) => a + f.power, 0);
          if (R > 1.4 * you && t !== to) continue;
          const nc = c + 1 + len / 40 + 8 * R / you + extra;
          if (nc < (dist.has(t) ? dist.get(t) : Infinity)) { dist.set(t, nc); prev.set(t, i); pq.push([nc, t]); }
        }
      }
      if (!dist.has(to)) return null;
      const path = [to]; while (prev.has(path[0])) path.unshift(prev.get(path[0]));
      return path;
    };
    let path = run(false), extra = [];
    if (!path) {
      path = run(true);
      if (!path) return {to, path: [], blocked: true, war: [...W0]};
      extra = [...new Set(path.map(i => d.sys.get(i).o).filter(o => o != null).map(String))].filter(o => d.closedSet.has(o) && !W0.has(o));
    }
    const W = new Set([...W0, ...extra]);
    const fights = path.slice(1).flatMap(i => X.resist(i, W).map(f => Object.assign({sys: i}, f)));
    const owners = [...new Set(path.map(i => d.sys.get(i).o).filter(o => o != null && !X.isMe(o)).map(String))];
    const worms = path.slice(1).filter((i, k) => d.adj.get(path[k]).some(([t, , w]) => t === i && w));
    return {to, path, from: path[0], jumps: path.length - 1, fights, owners, war: [...W].filter(o => owners.includes(o) || o === String(T.o)), extra, worms};
  };
  X.routeMany = (tos, war) => {
    const rs = tos.map(t => X.route(t, war)).filter(Boolean);
    const path = [...new Set(rs.flatMap(r => r.path))];
    return {multi: rs, path, fights: rs.flatMap(r => r.fights || []).filter(Boolean).filter((f, i, a) => a.findIndex(g => g.sys === f.sys && g.what === f.what) === i)};
  };
  X.routeHtml = r => {
    if (!r) return '';
    if (r.multi) {
      const ex = [...new Set(r.multi.flatMap(x => x.extra || []))];
      return r.multi.map(x => `<div class="g-rt1"><b>${esc(X.sname(x.to))}</b>${x.blocked ? ' <span class="g-bad">no way in</span>' : ` <span>${x.jumps} jump${x.jumps === 1 ? '' : 's'} from ${esc(X.sname(x.from))}${(x.extra || []).length ? ' · through ' + x.extra.map(o => esc(X.empName(o))).join(', ') : ''}</span>`}</div>`).join('')
        + (ex.length ? extraHtml(ex) : '') + fightsHtml(r.fights);
    }
    if (r.blocked) return `<p class="g-one g-bad">No way in: every route runs through closed borders or a fight you would lose.</p>`;
    if (!r.jumps) return `<p class="g-one">It is yours.</p>`;
    const d = X.data;
    let h = `<div class="g-rt"><b>${r.jumps}</b><span>jump${r.jumps === 1 ? '' : 's'} from ${esc(X.sname(r.from))}${r.worms.length ? ' · uses a wormhole' : ''}</span></div>`;
    const needs = r.war.filter(o => !(r.extra || []).includes(o)).filter(o => d.closedSet.has(o) || d.sxBy.get(r.to).sb && String(d.sxBy.get(r.to).sb.o) === o);
    if (needs.length) h += `<p class="g-needs">Needs a war with ${needs.map(o => `${X.sw(o)}<b>${esc(X.empName(o))}</b>`).join(', ')}: ${needs.length > 1 ? 'their' : 'its'} borders are closed to you.</p>`;
    if ((r.extra || []).length) h += extraHtml(r.extra);
    return h + fightsHtml(r.fights);
  };
  function extraHtml(ex) {
    return `<p class="g-needs g-ex">No open way in: the shortest road crosses ${ex.map(o => `${X.sw(o)}<b>${esc(X.empName(o))}</b>`).join(', ')}, whose borders are closed to you. That is one more war, or a deal that opens their borders.</p>`;
  }
  function fightsHtml(fs) {
    if (!fs.length) return `<p class="g-clear">No fights on the way.</p>`;
    return `<ul class="g-fights">${fs.map(f => { const [c, w] = f.unknown ? ['o-close', 'Defences unknown'] : X.odds(f.power); if (f.unknown) return `<li class="${c}"><button data-go="${f.sys}">${esc(X.sname(f.sys))}</button><span>${esc(f.what)} · ${esc(X.empName(f.who))}</span><em>?</em><i>${w}</i></li>`; return `<li class="${c}"><button data-go="${f.sys}">${esc(X.sname(f.sys))}</button><span>${esc(f.what)}${f.monster ? '' : ` · ${esc(X.empName(f.who))}`}</span><em>${X.k(f.power)}</em><i>${w}</i></li>`; }).join('')}</ul>`;
  }

  // ------------------------------------------------------------------ system card: everything in one system
  const STN = {mining: 'Mining station', research: 'Research station', observation: 'Observation post'};
  X.sysCard = (i, opts) => {
    const d = X.data, s = d.sys.get(i), x = d.sxBy.get(i) || {}, own = s.o == null ? null : String(s.o), lv = X.level(own);
    const make = d.makes.get(i) || {}, cols = (x.pl || []).filter(p => p.pop);
    const megas = (x.mg || []).map(id => d.megaById.get(id)).filter(Boolean);
    const P = {};
    P.head = `<header class="g-ch"><div><b>${esc(s.n)}</b><small>${esc(x.star || '')}${x.home ? ' · capital system' : ''}</small></div>
      <div class="g-own">${own != null ? X.sw(own) : ''}<span>${esc(X.empName(own))}</span>${d.fileBy.has(own) ? `<button class="g-ofile" data-file="${own}">Their record →</button>` : ''}${lv && lv !== 'you' ? X.chip(lv) : ''}${X.isMe(own) ? '' : `<em>${esc(X.jumpsTxt(i))}</em>`}</div>
      ${opts && opts.close ? '<button class="g-x" data-close aria-label="Close" title="Close (Esc)"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg></button>' : ''}</header>`;
    let h = '';
    // the headline numbers
    const fl = (x.fl || []).reduce((a, f) => a + f[1], 0), mon = (x.mon || []).filter(m => m[3]).reduce((a, m) => a + m[2], 0);
    P.kpi = `<div class="g-kpi">
      <span><b>${(x.pl || []).length + (x.rest || 0)}</b>bodies</span>
      <span><b>${cols.length}</b>colon${cols.length === 1 ? 'y' : 'ies'}</span>
      <span><b>${X.k(cols.reduce((a, p) => a + p.pop, 0))}</b>pops</span>
      <span class="${x.sb ? '' : 'na'}"><b>${x.sb ? (x.sb.unseen ? '?' : X.k(x.sb.def)) : '–'}</b>${x.sb ? esc(x.sb.lvl) : 'no starbase'}</span>
      ${fl ? `<span><b>${X.k(fl)}</b>fleets</span>` : ''}${mon ? `<span class="bad"><b>${X.k(mon)}</b>monsters</span>` : ''}</div>`;
    const mk = Object.entries(make).filter(([, v]) => v >= .5);
    P.makes = mk.length ? `<div class="g-sub">Makes a month</div>${X.resRow(make, 9)}` : '';
    const untapped = Object.entries(x.dep || {}).map(([r, [a, b]]) => [r, a - b]).filter(([, v]) => v >= 1);
    P.unt = !untapped.length ? '' : `<div class="g-sub">Not mined yet</div><span class="g-res un">${untapped.map(([r, v]) => `<span title="${esc(d.resName.get(r) || r)}">${X.ico(r)}<b>${X.k(v)}</b></span>`).join('')}</span>`;
    P.megas = megas.length ? `<div class="g-sub">Megastructures</div>${megas.map(m => X.megaRow(m)).join('')}` : '';
    if ((x.pl || []).length) {
      h += `<div class="g-sub">Planets and stations${x.rest ? ` <small>· ${x.rest} more with nothing on them</small>` : ''}</div><ul class="g-pl">`;
      for (const p of x.pl) {
        const ic = H.img('globes', p.k, 'g-gb') || H.img('planets', p.k, 'g-gb') || '<i class="g-gb none"></i>';
        const tags = [];
        if (p.pop) tags.push(`<em class="pop">${X.k(p.pop)} pops</em>`);
        if (p.hab != null && !p.pop) tags.push(`<em class="hab ${p.hab >= 60 ? 'g' : p.hab >= 30 ? 'm' : 'b'}">${p.hab}% for you</em>`);
        if (p.st) tags.push(`<em>${esc(STN[p.st] || p.st)}</em>`);
        if (p.an) tags.push(`<em class="an">anomaly</em>`);
        h += `<li>${ic}<span class="n"><b>${esc(p.n)}</b><small>${esc(p.c)} · size ${p.s}${p.o != null && String(p.o) !== own ? ` · ${esc(X.empName(p.o))}` : ''}</small></span><span class="t">${tags.join('')}</span>${p.made ? X.resRow(p.made, 4) : ''}</li>`;
      }
      h += '</ul>';
    }
    if (x.low) h += `<div class="g-sub">Planets</div><p class="g-note g-fogn">${x.rest ? `${x.rest} bodies. ` : ''}Planet types and deposits need medium intel on this system: a survey, or sensors nearby.</p>`;
    P.planets = h; h = '';
    if (x.sb) {
      const mods = x.sb.mods.concat(x.sb.blds);
      const grp = {}; for (const [k, n] of mods) { grp[k] = grp[k] || {n, c: 0}; grp[k].c++; }
      const role = x.sb.role || {name: x.sb.lvl};
      h += `<div class="g-sub">Starbase</div><div class="g-sbx">${X.roleIcon(role, X.isMe(x.sb.o) ? 'mine' : '')}<b>${esc(role.name)}</b><span>${esc(x.sb.lvl)} · ${esc(X.empName(x.sb.o))} · ${x.sb.unseen ? 'defence unknown' : `defence ${X.k(x.sb.def)}`}${x.sb.plat ? ` · ${x.sb.plat} platforms` : ''}</span></div>`;
      if (x.sb.unseen) h += `<p class="g-note g-fogn">Out of your sensors, and ${(d.empires[x.sb.o] || {}).met === false ? (d.fog.view === 'off' ? 'its owner is hidden' : "you haven't met its owner") : `your military intel on ${esc(X.empName(x.sb.o))} is under 30`}: what it is built for and its guns are unknown.</p>`;
      if (role.n) h += `<p class="g-note">${X.roleLine(role, true)}</p>`;
      if (role.k && role.k !== 'outpost' && !x.sb.unseen) h += `<p class="g-note">${role.k === 'fort' ? 'Built to fight: guns, hangars and platforms.' : role.k === 'empty' ? 'Nothing built in it yet. Like every starbase from Starport up it still stops enemy fleets passing.' : 'Like every starbase from Starport up it stops enemy fleets passing, but it is built as ' + esc(X.anA(role.name)) + ', not for fighting.'}</p>`;
      if (mods.length) h += `<div class="g-mods">${Object.entries(grp).map(([k, g]) => `<span>${H.img('starbase_modules', k, 'g-mi') || H.img('starbase_buildings', k, 'g-mi') || ''}${esc(g.n)}${g.c > 1 ? ' ×' + g.c : ''}</span>`).join('')}</div>`;
    }
    P.sb = h; h = '';
    if ((x.fl || []).length || (x.mon || []).length) {
      h += `<div class="g-sub">Ships here</div><ul class="g-fl">`;
      for (const f of x.fl || []) { const od = d.raiders.has(String(f[0])) ? X.odds(f[1]) : null; h += `<li${od ? ` class="mon ${od[0]}"` : ''}>${X.sw(f[0])}<span>${esc(f[3])}<small>${esc(X.empName(f[0]))} · ${f[2]} ship${f[2] === 1 ? '' : 's'}${od ? ' · ' + od[1] : ''}</small></span><em>${X.k(f[1])}</em></li>`; }
      for (const m of x.mon || []) { const [c, w] = X.odds(m[2]); h += `<li class="mon ${m[3] ? c : 'o-calm'}"><i class="g-mo"></i><span>${esc(m[1])}<small>${m[3] ? w : 'Leaves you alone'}</small></span><em>${X.k(m[2])}</em></li>`; }
      h += '</ul>';
    }
    P.ships = h; h = '';
    const gate = [];
    for (const w of d.links) if (w.a === i || w.b === i) gate.push(`Wormhole to <button data-go="${w.a === i ? w.b : w.a}">${esc(X.sname(w.a === i ? w.b : w.a))}</button>`);
    if (d.gates.lgate.some(g => g.sys === i)) gate.push('L-Gate');
    if (d.gates.gateway.some(g => g.sys === i)) gate.push(d.gates.gateway.find(g => g.sys === i).ruined ? 'Gateway (ruined)' : 'Gateway');
    if (x.relay) gate.push('Hyper Relay');
    if ((x.site || []).length) gate.push(...x.site.map(n => 'Dig site: ' + esc(n)));
    if (gate.length) h += `<div class="g-sub">Also here</div><p class="g-also">${gate.join(' · ')}</p>`;
    P.also = h;
    P.route = !X.isMe(own) ? `<div class="g-sub">Best way there</div><div class="g-routebox" data-routeto="${i}"></div>` : '';
    if (opts && opts.wide) { const cols = [P.kpi + P.makes + P.unt + P.megas + P.sb, P.planets, P.ships + P.also + P.route].filter(Boolean); return P.head + `<div class="g-cw n${cols.length}">${cols.map(c => `<div>${c}</div>`).join('')}</div>`; }
    return P.head + P.kpi + P.makes + P.unt + P.megas + P.planets + P.sb + P.ships + P.also + P.route;
  };
  X.megaRow = (m, wide) => {
    const d = X.data, mv = d.moves.find(v => v.gain && v.pins && v.pins.some(p => p.sys === m.sys) && m.fam === 'orbital_arc_furnace');
    const g = mv && mv.gain.find(x => x.name.startsWith(X.sname(m.sys)));
    const lab = {good: 'WORTH IT', ok: 'PAYS ITS WAY', waste: 'COSTS MORE THAN IT MAKES', utility: 'NO OUTPUT', ruined: 'RUINED'}[m.verdict];
    return `<div class="g-mg v-${m.verdict}${m.building ? ' bld' : ''}" data-megaid="${m.id}">
      <i class="g-dia"></i><span class="n"><b>${esc(m.name)}</b><small>${wide ? `${esc(X.sname(m.sys))} · ` : ''}${esc(X.empName(m.o))}${m.stage != null && !m.building ? ` · stage ${m.stage}` : m.building ? ' · being built' : ''}${m.bodies != null ? ` · ${m.bodies} bodies` : ''}</small></span>
      <span class="v">${m.net != null ? `<b class="${m.net >= 0 ? 'p' : 'q'}">${X.sg(m.net)}</b><small>a month</small>` : `<small>${lab}</small>`}</span>
      ${m.makes && Object.keys(m.makes).length ? `<span class="mk">${X.resRow(m.makes, 3)}<i>−</i>${X.resRow(m.upkeep, 2)}${m.exact ? '' : '<small title="Modelled from the game rules: the save keeps no output for megastructures that are not yours">est.</small>'}</span>` : ''}
      ${m.next && (m.next.gain_net != null) ? `<span class="nx">Next stage: <b class="${m.next.gain_net >= 0 ? 'p' : 'q'}">${X.sg(m.next.gain_net)}</b> a month</span>` : m.next && m.next.gain ? `<span class="nx">Next stage adds ${X.resRow(m.next.gain, 3)}</span>${m.next.payback ? `<span class="nx pb">Upgrade pays for itself in ${Math.round(m.next.payback / 12)} year${Math.round(m.next.payback / 12) === 1 ? '' : 's'}</span>` : ''}` : ''}
      ${g ? `<span class="nx you">Worth <b class="p">+${g.value}</b> a month to you if you take it</span>` : ''}</div>`;
  };

  // ------------------------------------------------------------------ the galaxy map
  const SHIELD = 'M0-9L8-6V0c0 5.4-3.6 8.4-8 10C-4.4 8.4-8 5.4-8 0V-6z';
  const GL = {
    khan: '<path d="M-7 4h14l1.6-9-4.8 3.6L0-6.5-3.2-1.4-8-5z"/>', khan_far: '<path d="M-7 4h14l1.6-9-4.8 3.6L0-6.5-3.2-1.4-8-5z"/>',
    worm: '<path d="M-8 2c2-5 4-5 6 0s4 5 6 0 3-4 4-2" fill="none" stroke-width="2.6" stroke-linecap="round"/>',
    worm_door: '<circle r="6.5" fill="none" stroke-width="2.4" stroke-dasharray="3 2"/>',
    nogo: '<circle r="7" fill="none" stroke-width="2.6"/><path d="M-5-5L5 5" stroke-width="2.6"/>',
    hub: '<rect x="-5.5" y="-5.5" width="11" height="11" fill="none" stroke-width="2.4"/><rect x="-2" y="-2" width="4" height="4"/>',
    cetana: '<circle r="3"/><path d="M0-8v3M0 5v3M-8 0h3M5 0h3M-5.7-5.7l2 2M3.7 3.7l2 2M-5.7 5.7l2-2M3.7-3.7l2-2" stroke-width="2"/>',
    rim: '<path d="M0 6L-6-4H6z" fill="none" stroke-width="2.2"/>', lgate: '<circle r="5.5" fill="none" stroke-width="2.4"/><circle r="1.8"/>',
    gateway: '<rect x="-5" y="-5" width="10" height="10" rx="1" fill="none" stroke-width="2.4"/><circle r="1.8"/>',
    relay: '<path d="M0-6L5.5 4H-5.5z" fill="none" stroke-width="2.2"/>',
    paw: '<circle cx="0" cy="2.4" r="3.2"/><circle cx="-4.6" cy="-2" r="1.7"/><circle cx="-1.6" cy="-5" r="1.7"/><circle cx="1.6" cy="-5" r="1.7"/><circle cx="4.6" cy="-2" r="1.7"/>'
  };
  const SPOT_NAME = {khan: 'The Great Khan could rise here', khan_far: 'Another marauder clan', worm: 'Voidworm home', worm_door: 'Your end of the wormhole', nogo: 'Never claim: touches a fallen empire',
    hub: 'Contingency hub', cetana: 'Cetana would strike here', rim: 'Rim system: the Prethoryn can land here', lgate: 'L-Gate'};
  /* starbase jobs, each its own silhouette: shield = Bastion, cog = Shipyard, anchor = Anchorage, coin = Trade Hub, dish = Detection Array, gem = Mining Hub */
  const SBG = {
    fort: `<path class="fg fill" d="M0-6.3L5.6-4.2V0c0 3.8-2.5 5.9-5.6 7C-3.1 5.9-5.6 3.8-5.6 0V-4.2z"/>`,
    yard: `<circle class="fg cog" r="4.6"/><circle class="fg fill" r="1.7"/>`,
    anchor: `<path class="fg" d="M0-4.6V5.8M-3.2-2.2H3.2M-5.6 1.4C-5.2 4.8-2.8 5.8 0 5.8S5.2 4.8 5.6 1.4"/><circle class="fg" cy="-5.6" r="1.3"/>`,
    trade: `<circle class="fg" r="5.2"/><path class="fg" d="M0-3.2V3.2M-2.2-1.2C-2.2-2.6 2.2-2.6 2.2-1.2S-2.2 0.6-2.2 1.8 2.2 2.8 2.2 1.4"/>`,
    scan: `<path class="fg" d="M-5 3.6A6.4 6.4 0 0 1 5 3.6M-2.8 3.6A3.6 3.6 0 0 1 2.8 3.6"/><circle class="fg fill" cy="3.6" r="1.1"/>`,
    mine: `<path class="fg fill" d="M0-5.6L5 0 0 5.6-5 0z"/>`,
    empty: `<path class="fg" stroke-dasharray="2 1.6" d="M0-6.3L5.6-4.2V0c0 3.8-2.5 5.9-5.6 7C-3.1 5.9-5.6 3.8-5.6 0V-4.2z"/>`,
  };
  X.sbGlyph = (role, mini) => {
    const k = SBG[role.k] ? role.k : 'empty';
    return SBG[k] + (role.mix && SBG[role.mix] && !mini ? `<g class="fmix" transform="translate(6.4 -6.4) scale(.55)"><circle class="fmb" r="7"/>${SBG[role.mix]}</g>` : '');
  };
  X.roleIcon = (role, cls) => `<svg class="g-sbi ${cls || ''}" viewBox="-10 -10 20 20" aria-hidden="true"><rect class="fb" x="-8.5" y="-8.5" width="17" height="17" rx="3"/>${X.sbGlyph(role)}</svg>`;
  X.anA = name => (/^[aeiou]/i.test(name) ? 'an ' : 'a ') + name.toLowerCase();
  X.roleLine = (role, noName) => {
    if (!role || !role.n) return noName ? '' : esc(role ? role.name : 'Starbase');
    const n = role.n, bits = [];
    if (n.guns) bits.push(`${n.guns} gun${n.guns > 1 ? 's' : ''}`); if (n.plat) bits.push(`${n.plat} platform${n.plat > 1 ? 's' : ''}`);
    if (n.yard) bits.push(`${n.yard} shipyard${n.yard > 1 ? 's' : ''}`); if (n.anchor) bits.push(`${n.anchor} anchorage${n.anchor > 1 ? 's' : ''}`);
    if (n.trade) bits.push(`${n.trade} trade hub${n.trade > 1 ? 's' : ''}`);
    const lean = role.mix ? `leans ${esc((role.name.split('–')[0] || '').toLowerCase())} (${role.lean}%)` : '';
    if (noName) return [lean, bits.join(', ')].filter(Boolean).join(' · ');
    return `${esc(role.name)}${lean ? ` <small>${lean}</small>` : ''}${bits.length ? ` · <small>${bits.join(', ')}</small>` : ''}`;
  };
  X.glyph = (kind, cls) => `<svg class="g-gl ${cls || ''} sp-${kind}" viewBox="-10 -10 20 20" aria-hidden="true">${GL[kind] || ''}</svg>`;
  X.shieldIcon = cls => `<svg class="shd ${cls || ''}" viewBox="-10 -11 20 22" aria-hidden="true"><path d="${SHIELD}"/></svg>`;
  X.LAYERS = [['all', 'All'], ['threats', 'Threats'], ['defence', 'Defence'], ['politics', 'Politics'], ['resources', 'Resources'], ['megas', 'Megastructures'], ['monsters', 'Monsters'], ['science', 'Science'], ['gates', 'Gates']];
  const BASE = {all: 'threat', threats: 'threat', defence: 'threat', politics: 'politics', resources: 'plain', megas: 'plain', monsters: 'plain', science: 'plain', gates: 'plain'};

  /* X.map(host) -> ctl: show(sel) · layer(name) · res(key) · names(on) · blocs(on) · fit(ids) · home() · on('pick'|'hover', fn) */
  X.map = function (host, opts) {
    opts = opts || {};
    const d = X.data;
    const fogPts = (d.fog && d.fog.unknown) || [];
    const xs = d.systems.map(s => s.x).concat(fogPts.map(p => p[0])), ys = d.systems.map(s => s.y).concat(fogPts.map(p => p[1]));
    const VB = [Math.min(...xs) - 20, Math.min(...ys) - 20, Math.max(...xs) - Math.min(...xs) + 40, Math.max(...ys) - Math.min(...ys) + 40];
    host.classList.add('gmap');
    host.innerHTML = `<svg class="g-svg" viewBox="${VB.join(' ')}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="Galaxy map">
      <defs><pattern id="lv-fort" class="cpat" data-rot="45" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V6" stroke="var(--ink)" stroke-width="1.5" stroke-opacity=".42"/></pattern>
        <pattern id="lv-watch" class="cpat" data-rot="0" width="6" height="6" patternUnits="userSpaceOnUse"><circle cx="3" cy="3" r="1.05" fill="var(--ink)" fill-opacity=".42"/></pattern>
        <pattern id="hatch-risk" class="cpat" data-rot="45" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="var(--bone2)" fill-opacity=".0"/><path d="M0 0V6" stroke="var(--gold-ink)" stroke-width="2.2"/></pattern>
        <pattern id="hatch-lost" class="cpat" data-rot="-45" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)"><path d="M0 0V6" stroke="var(--red)" stroke-width="2.2"/></pattern></defs>
      <g class="root"><g class="l-neb"></g><g class="l-terr"></g><g class="l-bloc"></g><g class="l-zone"></g><g class="l-fog"></g><g class="l-lanes"></g><g class="l-pol"></g><g class="l-route"></g><g class="l-stars"></g><g class="l-plate"></g><g class="l-over"></g><g class="l-elabel"></g><g class="l-blab"></g>
      <g class="l-sel"></g><g class="l-forts"></g><g class="l-names"></g><g class="l-labels"></g><g class="l-pin"></g><g class="l-pips"></g><g class="l-hov"></g><g class="l-whot"></g><g class="l-fan"></g><g class="l-meas"></g></g></svg>
      <div class="g-tip" role="tooltip"></div>
      <div class="g-zoom"><button data-z="in" aria-label="Zoom in">+</button><button data-z="out" aria-label="Zoom out">−</button><button data-z="home" aria-label="Whole galaxy">⌂</button><button data-z="me" aria-label="Your space" class="me">YOU</button>
        <button data-z="names" class="nm" aria-pressed="false" title="Show every system name">ABC</button></div>
      <div class="g-key"></div>`;
    const svg = host.querySelector('svg'), root = svg.querySelector('.root'), tip = host.querySelector('.g-tip');
    const G = n => svg.querySelector('.l-' + n);
    const blCand = new Map();
    const BLTIE = {federation: 'Federation', subjects: 'Subjects', pact: 'Defence pact', guarantee: 'Guarantee'};
    /* a bloc's name: its federation's, else its overlord's ("Graparx and subjects"), else its members' */
    const blocName = b => b.fed || (b.ties.includes('subjects') && !b.ties.includes('pact') ? `${shortName(X.empName(b.lead))} and subjects`
      : b.members.length <= 2 ? b.members.map(m => shortName(X.empName(m))).join(' + ') : `${shortName(X.empName(b.lead))} + ${b.members.length - 1} more`);
    const subs = {pick: [], hover: [], names: []};
    let k = 1, tx = 0, ty = 0, sel = null, layer = opts.layer || 'threats', resKey = 'energy', namesOn = false, blocsOn = false;

    G('neb').innerHTML = (d.nebulae || []).map(n => `<circle class="neb" cx="${n.x}" cy="${n.y}" r="${n.r}"/>`).join('');
    // federation colours for the politics layer
    const FEDC = ['#2f6f9f', '#8a4fa8', '#2f8f6f', '#b0702a', '#4f6aa8', '#7a7a2a'];
    const fedOf = new Map(); d.pol.feds.forEach((f, n) => f.members.concat(f.assoc).forEach(m => fedOf.set(m, {n, assoc: f.assoc.includes(m)})));
    const subOf = new Map(d.pol.subjects.map(([ov, sb]) => [String(sb), String(ov)]));
    /* blocs: empires that would fight on one side, each in its leader's colour (the save keeps no federation colour) */
    const BL = (d.pol.blocs || []).map((b, n) => Object.assign({}, b, {n, set: new Set(b.members), color: X.rgb(b.lead)}));
    const blOf = new Map(); BL.forEach(b => b.members.forEach(m => blOf.set(m, b)));
    const empCells = new Map(), empFills = new Map();
    const byEmp = new Map();
    /* The outer edge of cells that touch, as closed lines: an edge two of them share is inside and drops out. Borders are drawn
       along this and clipped to the outside. Stroking every cell and masking the inside away looks the same, but took the
       graphics card about 25 ms every time the map moved. */
    const outline = polys => {
      const E = new Map(), at = new Map();
      for (const poly of polys) {
        const v = poly.map(q => q.join(' '));
        v.forEach((a, i) => { const b = v[(i + 1) % v.length]; if (a === b) return; const kk = a < b ? a + '|' + b : b + '|' + a; if (!E.delete(kk)) E.set(kk, [a, b]); });
      }
      for (const [kk, ends] of E) for (const q of ends) { const l = at.get(q); if (l) l.push(kk); else at.set(q, [kk]); }
      let out = '';
      for (const [k0, [a0]] of E) {
        const pts = [a0];
        for (let kk = k0, q = a0; kk; kk = at.get(q).find(x => E.has(x))) {
          const [a, b] = E.get(kk); E.delete(kk); q = a === q ? b : a;
          if (q === a0) break;
          pts.push(q);
        }
        out += 'M' + pts.join('L') + 'Z';
      }
      return out;
    };
    // everything outside the cells and outside the filled pockets. Pockets lie over cells, so each has an outline and a clip of its own
    const clipOut = (id, line, then) => `<clipPath id="${id}"${then ? ` clip-path="url(#${then})"` : ''}><path clip-rule="evenodd" d="M-4000 -4000H4000V4000H-4000Z${line}"/></clipPath>`;
    const border = (id, cells, fills) => {
      const a = outline(cells), b = outline(fills);
      return {line: a + b, defs: clipOut(id, a, b && id + '-f') + (b && clipOut(id + '-f', b))};
    };
    for (const s of d.systems) if (s.cell && s.o != null) { const a = byEmp.get(s.o) || []; a.push(s); byEmp.set(s.o, a); }
    let th = '', masks = [...new Set(subOf.values())].map(ov => `<pattern id="sub-${ov}" class="cpat" data-rot="-45" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)"><path d="M0 0V7" stroke="${X.rgb(ov)}" stroke-width="2.8"/></pattern>`).join('');
    const labels = [];
    for (const [e, list] of byEmp) {
      const em = d.empires[String(e)] || {level: 'ignore'}, fd = fedOf.get(String(e));
      const cells = list.map(s => s.cell), fills = d.fills.filter(f => f.o === e).map(f => f.p), {line, defs} = border('em-' + e, cells, fills);
      const path = cells.concat(fills).map(c => 'M' + c.map(p => p.join(' ')).join('L') + 'Z').join('');
      // the border follows the outer edge, clipped to the outside of the territory
      masks += defs;
      const bl = blOf.get(String(e)); empCells.set(String(e), cells); empFills.set(String(e), fills);
      th += `<g class="emp lv-${em.level}${em.kind === 'fallen_empire' ? ' fe' : ''}${fd ? ' fed' + (fd.assoc ? ' assoc' : '') : ''}${subOf.has(String(e)) ? ' subj' : ''}${bl ? ' inbl' : ''}" data-e="${e}" style="--ec:${X.rgb(e)}${fd ? ';--fc:' + FEDC[fd.n % FEDC.length] : ''}${bl ? ';--bc:' + bl.color : ''}"><path class="ef" d="${path}"/>${subOf.has(String(e)) ? `<path class="sbj" d="${path}" fill="url(#sub-${subOf.get(String(e))})"/>` : ''}${em.level === 'fortify' || em.level === 'watch' ? `<path class="lvp" d="${path}"/>` : ''}<path class="eb" d="${line}" clip-path="url(#em-${e})"/><path class="fb" d="${line}" clip-path="url(#em-${e})"/></g>`;
      const own = new Set(list.map(s => s.id)), seen = new Set();
      let best = [];
      for (const id of own) {
        if (seen.has(id)) continue;
        const grp = [], q = [id]; seen.add(id);
        while (q.length) { const i = q.pop(); grp.push(d.sys.get(i)); for (const t of d.sys.get(i).l) if (own.has(t) && !seen.has(t)) { seen.add(t); q.push(t); } }
        if (grp.length > best.length) best = grp;
      }
      if (best.length < 2 || em.met === false) continue;   // an empire you haven't met (or hid) goes unnamed on the map
      labels.push({e, lv: em.level, c: X.rgb(e), x: best.reduce((a, s) => a + s.x, 0) / best.length, y: best.reduce((a, s) => a + s.y, 0) / best.length, n: best.length, name: em.name});
    }
    G('terr').innerHTML = `<defs>${masks}</defs>` + th;
    G('elabel').innerHTML = labels.sort((a, b) => b.n - a.n).map(L => `<g class="mk el lv-${L.lv}" data-n="${L.n}" data-le="${L.e}" style="--ec:${L.c}" transform="translate(${L.x.toFixed(1)} ${L.y.toFixed(1)})"><g class="sc"><text class="elb">${esc(shortName(L.name))}</text>${L.lv === 'fortify' || L.lv === 'watch' ? `<text class="elt" y="12">${L.lv === 'fortify' ? 'FORTIFY AGAINST' : 'WATCH'}</text>` : ''}${subOf.has(String(L.e)) ? `<text class="els" y="12">SUBJECT OF ${esc(shortName(X.empName(subOf.get(String(L.e)))).toUpperCase())}</text>` : ''}</g></g>`).join('');
    /* each bloc: one heavy line round all its members' space (along their outer edge, clipped to the outside), and a
       name plate at the member system nearest the bloc's middle. Both only show with the Blocs switch on. */
    {
      let defs = '', h = '', pl = '';
      blCand.clear();
      for (const b of BL) {
        const all = m => b.members.flatMap(i => m.get(i) || []), {line: dd, defs: clip} = border('blo-' + b.n, all(empCells), all(empFills));
        const ss = d.systems.filter(s => s.cell && b.set.has(String(s.o)));
        if (!dd || !ss.length) continue;
        defs += clip;
        h += `<g class="blg" data-b="${b.n}" style="--bc:${b.color}"><path class="bline" d="${dd}" clip-path="url(#blo-${b.n})"/></g>`;
        const cx = ss.reduce((a, s) => a + s.x, 0) / ss.length, cy = ss.reduce((a, s) => a + s.y, 0) / ss.length;
        const near = ss.map(s => [s.x, s.y, Math.hypot(s.x - cx, s.y - cy)]).sort((a, b) => a[2] - b[2]), at0 = {x: near[0][0], y: near[0][1]};
        blCand.set(b.n, near);
        const sub = [b.ties.map(t => BLTIE[t] || t).join(' + '), b.members.length + ' empires', b.w ? b.w : X.k(b.power)].join(' · ').toUpperCase();
        pl += `<g class="mk blp" data-b="${b.n}" style="--bc:${b.color}" transform="translate(${at0.x} ${at0.y})"><g class="sc"><path class="bll"/><circle class="bld" r="2.6"/><rect class="bpf"/><rect class="bpc"/><text class="bpn">${esc(blocName(b))}</text><text class="bps">${esc(sub)}</text></g></g>`;
      }
      G('bloc').innerHTML = `<defs>${defs}</defs>${h}`;
      G('blab').innerHTML = pl; G('blab')._sized = false;
    }
    const arc = (a, b, bend) => { const P = d.sys.get(a), Q = d.sys.get(b), f = bend == null ? .2 : bend; return `M${P.x} ${P.y}Q${(P.x + Q.x) / 2 - (Q.y - P.y) * f} ${(P.y + Q.y) / 2 + (Q.x - P.x) * f} ${Q.x} ${Q.y}`; };
    /* a wormhole's arc, bowed away from the galaxy's middle so it stays clear of the busy centre */
    const GCX = d.systems.reduce((a, s) => a + s.x, 0) / d.systems.length, GCY = d.systems.reduce((a, s) => a + s.y, 0) / d.systems.length;
    const bow = (a, b) => {
      const P = d.sys.get(a), Q = d.sys.get(b); if (!P || !Q) return '';
      const mx = (P.x + Q.x) / 2, my = (P.y + Q.y) / 2; let nx = -(Q.y - P.y) * .22, ny = (Q.x - P.x) * .22;
      if (Math.hypot(mx + nx - GCX, my + ny - GCY) < Math.hypot(mx - nx - GCX, my - ny - GCY)) { nx = -nx; ny = -ny; }
      return `M${P.x} ${P.y}Q${(mx + nx).toFixed(1)} ${(my + ny).toFixed(1)} ${Q.x} ${Q.y}`;
    };
    /* hyperlanes the way the game draws them: a soft glow under a thin line, stopping short of the stars. Your own lanes are
       stronger and lanes into borders closed to you are red and broken. In the Gates and All layers a lane between two Hyper
       Relays is a thick teal relay lane (broken where it runs into closed borders), so those relays need no triangle. */
    let lanesFor = null, relayLaned = new Set();
    function lanes(strong) {
      if (lanesFor === strong) return;
      lanesFor = strong;
      const relay = strong ? new Set(d.gates.relay || []) : new Set();
      relayLaned = new Set();
      const seg = (P, Q) => {
        const dx = Q.x - P.x, dy = Q.y - P.y, L = Math.hypot(dx, dy) || 1, gap = Math.min(2.6, L * .3), ux = dx / L * gap, uy = dy / L * gap;
        return `M${(P.x + ux).toFixed(1)} ${(P.y + uy).toFixed(1)}L${(Q.x - ux).toFixed(1)} ${(Q.y - uy).toFixed(1)}`;
      };
      // each kind of lane in tiles, so the browser skips the ones off screen: one long broken line across the whole galaxy cost
      // about 25 ms every time the map moved
      const tile = () => { const m = new Map(); return {add(P, s) { const kk = Math.floor(P.x / 120) + ',' + Math.floor(P.y / 120); m.set(kk, (m.get(kk) || '') + s); }, draw: cls => [...m.values()].map(pd => `<path class="${cls}" d="${pd}"/>`).join('')}; };
      const base = tile(), own = tile(), rl = tile(), rlc = tile(), cl = tile();
      for (const [a, b] of d.edges) {
        const P = d.sys.get(a), Q = d.sys.get(b), s = seg(P, Q);
        const shut = [P.o, Q.o].some(o => o != null && !X.isMe(o) && d.closedSet.has(String(o)));
        if (relay.has(a) && relay.has(b)) { (shut ? rlc : rl).add(P, s); relayLaned.add(a); relayLaned.add(b); }
        else (shut ? cl : X.isMe(P.o) && X.isMe(Q.o) ? own : base).add(P, s);
      }
      const two = (cls, l) => l.draw(cls + ' pl-under') + l.draw(cls + ' pl-over');
      G('lanes').innerHTML = two('pl-base', base) + two('pl-mine', own) + two('pl-relay', rl) + rlc.draw('pl-relayc') + cl.draw('pl-closed');
    }
    /* unexplored: the game shows the stars but not their lanes. A lane out of a system you know fades out halfway */
    if (d.fog) G('fog').innerHTML = `<path class="stub" d="${d.fog.stubs.map(([i, x, y]) => { const P = d.sys.get(i); if (!P) return ''; return `M${P.x} ${P.y}L${(P.x + (x - P.x) * .45).toFixed(1)} ${(P.y + (y - P.y) * .45).toFixed(1)}`; }).join('')}"/>`
      + fogPts.map(p => `<circle class="uk" cx="${p[0]}" cy="${p[1]}" r="1"/>`).join('');
    G('stars').innerHTML = d.systems.map(s => `<circle class="st${X.isMe(s.o) ? ' mine' : ''}" cx="${s.x}" cy="${s.y}" r="${X.isMe(s.o) ? 1.5 : 1.1}"/>`).join('');
    function shortName(n) { return n.replace(/^(Great|United|Galactic|Democratic|Federated|Cybernetic|Immutable|Timeless|Forgotten)\s+/, '').replace(/\s+(Coalition|Consciousness|Foundation|State|Accord|Suzerainty|Concord|Autocracy|Hegemony|Alliance|Consumer Products|Confederation|Bloodletters|Conglomerate|Preservers|Kingdom|Sovereign Nations|Citizen Union|Company|Nation|Corporation|Primal Stalkers|Chroniclers|Guardians|Continuum|Progenitors|Braves|Freebooters|Vestige)$/, ''); }
    X.shortName = shortName;

    /* every edge where two different empires meet: [p, q, owner1, centre1, owner2, centre2] */
    const EDGE = [];
    {
      const ek = new Map(), kp = p => p[0].toFixed(2) + ',' + p[1].toFixed(2);
      const add = (poly, o, c) => { for (let i = 0; i < poly.length; i++) { const P = poly[i], Q = poly[(i + 1) % poly.length], a = kp(P), b = kp(Q); if (a === b) continue; const kk = a < b ? a + '|' + b : b + '|' + a, v = ek.get(kk); if (v) v.push(o, c); else ek.set(kk, [P, Q, o, c]); } };
      for (const s of d.systems) if (s.cell) add(s.cell, s.o == null ? null : String(s.o), [s.x, s.y]);
      for (const f of d.fills) add(f.p, f.o == null ? null : String(f.o), f.p.reduce((a, q) => [a[0] + q[0] / f.p.length, a[1] + q[1] / f.p.length], [0, 0]));
      for (const v of ek.values()) if (v.length === 6 && v[2] != null && v[4] != null && v[2] !== v[4]) EDGE.push(v);
    }
    /* where side A meets side D: the shared border as lines, a spot in its middle and which way A faces D there.
       When they share no border, the shortest gap between their systems stands in for it. */
    function meet(A, D) {
      A = new Set([...A].map(String)); D = new Set([...D].map(String));
      const segs = [];
      for (const [P, Q, o1, c1, o2, c2] of EDGE) {
        if (A.has(o1) && D.has(o2)) segs.push({P, Q, ca: c1, cd: c2});
        else if (A.has(o2) && D.has(o1)) segs.push({P, Q, ca: c2, cd: c1});
      }
      if (segs.length) {
        const kp = p => p[0].toFixed(2) + ',' + p[1].toFixed(2), ends = new Map();
        segs.forEach((g, i) => [g.P, g.Q].forEach(p => { const kk = kp(p); (ends.get(kk) || ends.set(kk, []).get(kk)).push(i); }));
        const used = new Set(), lines = [];
        const order = [...ends.keys()].sort((a, b) => ends.get(a).length - ends.get(b).length);
        for (const k0 of order) for (const i0 of ends.get(k0)) {
          if (used.has(i0)) continue;
          let kk = k0, i = i0; const pts = [k0 === kp(segs[i0].P) ? segs[i0].P : segs[i0].Q], ids = [];
          while (i != null) { used.add(i); ids.push(i); const g = segs[i], nx = kp(g.P) === kk ? g.Q : g.P; pts.push(nx); kk = kp(nx); i = (ends.get(kk) || []).find(j => !used.has(j)); }
          const len = pts.reduce((a, p, n) => n ? a + Math.hypot(p[0] - pts[n - 1][0], p[1] - pts[n - 1][1]) : 0, 0);
          lines.push({pts, ids, len});
        }
        const L = lines.sort((a, b) => b.len - a.len)[0];
        let half = L.len / 2, m = L.pts[0], gi = L.ids[0];
        for (let n = 1; n < L.pts.length; n++) { const a = L.pts[n - 1], b = L.pts[n], l = Math.hypot(b[0] - a[0], b[1] - a[1]); if (half <= l) { const f = l ? half / l : 0; m = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]; gi = L.ids[n - 1]; break; } half -= l; }
        const g = segs[gi], dx = g.cd[0] - g.ca[0], dy = g.cd[1] - g.ca[1];
        return {d: lines.map(l => 'M' + l.pts.map(p => p[0].toFixed(1) + ' ' + p[1].toFixed(1)).join('L')).join(''), at: m, ang: Math.atan2(dy, dx) * 180 / Math.PI, touch: true};
      }
      let best = null, bd = 1e9;
      const sa = d.systems.filter(s => s.o != null && A.has(String(s.o))), sd = d.systems.filter(s => s.o != null && D.has(String(s.o)));
      for (const a of sa) for (const b of sd) { const dd = Math.hypot(a.x - b.x, a.y - b.y); if (dd < bd) { bd = dd; best = [a, b]; } }
      if (!best) return null;
      const [a, b] = best;
      return {d: `M${a.x} ${a.y}L${b.x} ${b.y}`, at: [(a.x + b.x) / 2, (a.y + b.y) / 2], ang: Math.atan2(b.y - a.y, b.x - a.x) * 180 / Math.PI, touch: false};
    }
    X.meet = meet;
    if (!X.pol) {
      X.pol = X.polSides();
      X.pol.wars = X.pol.wars.map(w => Object.assign({}, w, {meet: meet(w.a.map(x => x.id), w.d.map(x => x.id))}));
      X.pol.plans.forEach(p => { p.meet = meet([p.a], [p.b]); });
      X.pol.pacts.forEach(p => { p.meet = meet([p.a], [p.b]); });
    }

    const at = (id, inner, cls, data) => { const s = d.sys.get(id); return s ? `<g class="mk ${cls || ''}" ${data || ''} transform="translate(${s.x} ${s.y})"><g class="sc">${inner}</g></g>` : ''; };
    const nameAt = (id, cls, txt) => { const s = d.sys.get(id); return s ? at(id, `<text class="lb ${cls || ''}" y="17">${esc(txt || s.n)}</text>`) : ''; };
    const cellPath = ids => ids.map(i => d.sys.get(i)).filter(s => s && s.cell).map(s => 'M' + s.cell.map(p => p.join(' ')).join('L') + 'Z').join('');
    const line = (a, b, cls, bend) => (d.sys.has(a) && d.sys.has(b)) ? `<path class="${cls}" d="${bend ? arc(a, b, bend) : `M${d.sys.get(a).x} ${d.sys.get(a).y}L${d.sys.get(b).x} ${d.sys.get(b).y}`}"/>` : '';
    const arrowHead = (a, b, cls, back) => {
      const P = d.sys.get(a), Q = d.sys.get(b); if (!P || !Q) return '';
      const dx = Q.x - P.x, dy = Q.y - P.y, L = Math.hypot(dx, dy) || 1, ux = dx / L, uy = dy / L, ex = Q.x - ux * (back || 9), ey = Q.y - uy * (back || 9);
      return `<path class="${cls}" d="M${ex.toFixed(1)} ${ey.toFixed(1)}l${(-ux * 7 - uy * 4).toFixed(1)} ${(-uy * 7 + ux * 4).toFixed(1)}l${(uy * 8).toFixed(1)} ${(-ux * 8).toFixed(1)}z"/>`;
    };

    // ---------------------------------------------------------------- what each layer draws on its own
    function overlay() {
      const lay = layer, on = n => lay === n || lay === 'all';
      lanes(lay === 'gates' || lay === 'all');
      svg.setAttribute('class', `g-svg m-${BASE[lay]} lay-${lay}${sel ? ' has-sel' : ''}${namesOn ? ' names' : ''}${blocsOn ? ' bl-on' : ''}`);
      let o = '', pol = '', zone = '';
      const lab = new Set();
      // DEFENCE: the whole fort plan (new forts by priority, backups, event-only lines)
      if (on('defence') && !(sel && sel.plan)) {
        for (const f of d.fortplan.sites) {
          if (lay === 'all' && f.when !== 'now') continue;
          const cls = f.when === 'now' ? (f.slot === 'free' ? 'fp now' : 'fp over') : 'fp ev';
          const roleB = f.roles.every(r => r.role === 'backup');
          o += at(f.sys, `<path class="sh" d="${SHIELD}" transform="translate(0 -13) scale(1.05)"/><text y="-11.5">${roleB ? '2' : '+'}</text>${f.heavy ? '<path class="hv" d="M-9-24h18" />' : ''}`, cls, `data-fp="${f.sys}"`);
          if (f.when === 'now') lab.add(f.sys);
        }
      }
      // POLITICS: each war is drawn where its two sides meet: a front line on their shared border and a numbered
      // badge whose pointer shows who is pushing into whom. Plans the same in gold, pacts in blue; subjects wear stripes.
      if (on('politics')) {
        const badge = (m, cls, inner, data) => `<g class="mk ${cls}" ${data} transform="translate(${m.at[0].toFixed(1)} ${m.at[1].toFixed(1)})"><g class="sc">${inner}</g></g>`;
        const ptr = ang => `<path class="bp" d="M11.5-5L19 0 11.5 5z" transform="rotate(${ang.toFixed(1)})"/>`;
        // capitals first, so the badges always sit on top of them
        if (lay === 'politics') for (const id of Object.keys(d.capital)) if (d.empires[id] && d.empires[id].kind === 'default') o += at(d.capital[id], `<circle class="cap" r="3.4"/>`, 'capm', `data-sys="${d.capital[id]}"`);
        X.pol.wars.forEach((w, n) => {
          const m = w.meet; if (!m) return;
          pol += `<g class="war" data-war="${n}"><path class="wf${m.touch ? '' : ' gap'}" d="${m.d}"/><path class="wf2${m.touch ? '' : ' gap'}" d="${m.d}"/></g>`;
          o += badge(m, 'war wb', `${ptr(m.ang)}<circle class="bc" r="10"/><text class="bn" y="0.5">${n + 1}</text>`, `data-war="${n}"`);
        });
        X.pol.plans.forEach((p, n) => {
          const m = p.meet; if (!m) return;
          pol += `<g class="wplan" data-plan="${n}"><path class="pf${m.touch ? '' : ' gap'}" d="${m.d}"/></g>`;
          o += badge(m, 'wplan pb', `${ptr(m.ang)}<circle class="bc" r="10"/><path class="bi" d="M-4.5-5.5h9M-4.5 5.5h9M-3.5-5.5c0 4 7 4 7 11M3.5-5.5c0 4-7 4-7 11"/><text class="bd" y="21">${esc(p.date.replace(/^\d+\s+/, '').toUpperCase())}</text>`, `data-plan="${n}"`);
        });
        if (lay === 'politics') {
          X.pol.pacts.forEach((p, n) => {
            const m = p.meet; if (!m) return;
            pol += `<g class="kpact" data-pact="${n}"><path class="kf${m.touch ? '' : ' gap'}" d="${m.d}"/></g>`;
            o += badge(m, 'kpact kb', `<circle class="bc" r="8"/><path class="bi" d="M-4-2h8l-2.5-2.5M4 2h-8l2.5 2.5"/>`, `data-pact="${n}"`);
          });
        }
      }
      // RESOURCES: one bubble per system, size = how much it makes of the chosen resource
      if (lay === 'resources') {
        const vals = [];
        for (const [i, m] of d.makes) if (m[resKey] >= .5) vals.push([i, m[resKey]]);
        const mx = Math.max(1, ...vals.map(v => v[1]));
        const top = new Set(vals.slice().sort((a, b) => b[1] - a[1]).slice(0, 10).map(v => v[0]));
        for (const [i, v] of vals.sort((a, b) => a[1] - b[1])) {
          const r = 2.2 + 10 * Math.sqrt(v / mx), mine = X.isMe(d.sys.get(i).o);
          o += at(i, `<circle class="rb" r="${r.toFixed(1)}"/>`, 'resb' + (mine ? ' mine' : '') + (top.has(i) ? ' top' : ''), `data-sys="${i}"`);
        }
        for (const [i, x] of d.sxBy) { const dp = x.dep && x.dep[resKey]; if (dp && dp[0] - dp[1] >= 2 && !(d.makes.get(i) || {})[resKey]) o += at(i, `<circle class="ru" r="${(2 + 1.6 * Math.sqrt(dp[0] - dp[1])).toFixed(1)}"/>`, 'resu', `data-sys="${i}"`); }
        [...top].forEach(i => lab.add(i));
      }
      // MEGASTRUCTURES
      if (on('megas')) {
        for (const m of d.megas) {
          if (lay === 'all' && (m.verdict === 'utility' || m.verdict === 'ruined') && !X.isMe(m.o)) continue;
          o += at(m.sys, `<rect class="dg" x="-4.6" y="-4.6" width="9.2" height="9.2" transform="translate(7 -7) rotate(45)"/>`, `mgm v-${m.verdict}${X.isMe(m.o) ? ' mine' : ''}${m.building ? ' bld' : ''}`, `data-mega="${m.id}" data-sys="${m.sys}"`);
        }
      }
      // MONSTERS
      if (on('monsters')) {
        const you = d.you.power, seen = new Set();
        for (const c of d.creatures) {
          const per = new Map();
          for (const f of c.fleets) per.set(f.sys, (per.get(f.sys) || 0) + f.power);
          for (const [s, p] of per) {
            if (!d.sys.has(s) || seen.has(s + ':' + c.id)) continue; seen.add(s + ':' + c.id);
            if (lay === 'all' && !c.hostile) continue;
            const [cls] = c.hostile ? X.odds(p) : ['o-calm'];
            const r = 7 + 4 * Math.min(1, Math.sqrt(p / you));
            o += at(s, `<circle class="mb" r="${r.toFixed(1)}"/><g class="mg2" transform="scale(${(r / 9).toFixed(2)})">${GL.paw}</g>`, `mon ${cls}`, `data-cre="${c.id}" data-sys="${s}"`);
          }
        }
      }
      // GATES
      if (on('gates')) {
        for (const g of d.gates.lgate) o += at(g.sys, `<circle class="gb" r="8"/><g class="gi">${GL.lgate}</g>`, 'gate lg', `data-gate="lgate" data-sys="${g.sys}"`);
        for (const g of d.gates.gateway) o += at(g.sys, `<circle class="gb" r="8"/><g class="gi">${GL.gateway}</g>`, 'gate gw' + (g.ruined ? ' ruined' : ''), `data-gate="gateway" data-sys="${g.sys}"`);
        // a relay already shown by its relay lane needs no triangle: only a lone one keeps it
        if (lay === 'gates') for (const i of d.gates.relay) if (!relayLaned.has(i)) o += at(i, `<g class="gi">${GL.relay}</g>`, 'gate rl', `data-gate="relay" data-sys="${i}"`);
        // both ends of a wormhole wear its number; pointing at one draws the way through
        d.wormPairs.forEach((w, n) => { for (const i of [w.a, w.b]) o += at(i, `<circle class="we" r="7"/><text class="pnum" y="3.3">${w.n}</text>`, 'gate wend', `data-gate="worm" data-sys="${i}" data-pair="${n}"`); });
      }
      // SCIENCE: digs, anomalies, rifts and projects (science.js); on All only what can be done now
      if (on('science')) o += X.sci.marks(at, d, lab, lay);
      // the pick: zones that fall between the lines
      if (sel && sel.zone && sel.zone.length) zone += `<path class="zn ${sel.zoneKind}" d="${cellPath(sel.zone)}"/>`;
      G('zone').innerHTML = zone;
      G('pol').innerHTML = pol;
      G('over').innerHTML = o;
      return lab;
    }

    let drawSig = '';
    function draw() {
      const S = sel || {};
      const lab = overlay();
      const tint = new Set((S.tint || []).map(String));
      svg.querySelectorAll('.emp').forEach(g => g.classList.toggle('hot', tint.has(g.dataset.e)));
      svg.querySelectorAll('.el').forEach(g => g.classList.toggle('hot', tint.has(g.dataset.le)));
      const sa = new Set((S.warSides || {}).a || []), sdd = new Set((S.warSides || {}).d || []);
      svg.querySelectorAll('.emp').forEach(g => { g.classList.toggle('side-a', sa.has(g.dataset.e)); g.classList.toggle('side-d', sdd.has(g.dataset.e)); });
      svg.querySelectorAll('.el').forEach(g => { g.classList.toggle('side-a', sa.has(g.dataset.le)); g.classList.toggle('side-d', sdd.has(g.dataset.le)); });
      svg.querySelectorAll('.war').forEach(g => g.classList.toggle('hot', S.warIdx != null && +g.dataset.war === S.warIdx));
      svg.querySelectorAll('.wplan[data-plan]').forEach(g => g.classList.toggle('hot', S.planIdx != null && +g.dataset.plan === S.planIdx));
      svg.querySelectorAll('.kpact[data-pact]').forEach(g => g.classList.toggle('hot', S.pactIdx != null && +g.dataset.pact === S.pactIdx));
      // forts: in the layers about defence, or when the pick is about them
      const fh = new Set(S.forts || []);
      G('forts').innerHTML = !(['all', 'threats', 'defence'].includes(layer) || fh.size) ? '' : d.forts.map(f => at(f.sys, `<g transform="translate(0 -12)"><rect class="fb" x="-7.5" y="-7.5" width="15" height="15" rx="3"/><g transform="scale(.92)">${X.sbGlyph(f.role)}</g></g>`,
        `fort r-${f.role.k}` + (f.role.mix ? ' mixed' : '') + (f.soft ? ' soft' : '') + (fh.has(f.sys) ? ' hot' : '') + (S.heavy && S.heavy.includes(f.sys) ? ' heavy' : ''), `data-fort="${f.sys}"`)).join('');
      let h = '';
      for (const p of S.paths || []) { if (p.length > 1) h += `<path class="inpath" d="${p.map((i, n) => (n ? 'L' : 'M') + d.sys.get(i).x + ' ' + d.sys.get(i).y).join('')}"/>`; }
      for (const [a, b] of S.door || []) {
        const P = d.sys.get(a), Q = d.sys.get(b), dx = Q.x - P.x, dy = Q.y - P.y, L = Math.hypot(dx, dy) || 1, ux = dx / L, uy = dy / L, ex = Q.x - ux * 8, ey = Q.y - uy * 8;
        h += `<g class="door"><path class="dl" d="M${P.x} ${P.y}L${ex.toFixed(1)} ${ey.toFixed(1)}"/><path class="ah" d="M${ex.toFixed(1)} ${ey.toFixed(1)}l${(-ux * 6 - uy * 3.6).toFixed(1)} ${(-uy * 6 + ux * 3.6).toFixed(1)}l${(uy * 7.2).toFixed(1)} ${(-ux * 7.2).toFixed(1)}z"/></g>`;
        lab.add(a); lab.add(b);
      }
      for (const i of S.take || []) { h += at(i, `<circle class="ring" r="8"/><path class="tick" d="M-3.4 0l2.4 2.6 4.6-5"/>`, 'take', `data-sys="${i}"`); lab.add(i); }
      for (const i of S.mega || []) { h += at(i, `<rect class="mg" x="-5.5" y="-5.5" width="11" height="11" transform="rotate(45)"/>`, 'mega', `data-sys="${i}"`); lab.add(i); }
      for (const i of S.plan || []) { h += at(i, `<path class="sh" d="${SHIELD}" transform="translate(0 -13) scale(1.1)"/><text y="-11.2">+</text>${S.heavy && S.heavy.includes(i) ? '<path class="hv" d="M-9-25h18"/>' : ''}`, 'plan', `data-sys="${i}"`); lab.add(i); }
      for (const i of S.backup || []) { h += at(i, `<path class="sh" d="${SHIELD}" transform="translate(0 -13) scale(1.1)"/><text y="-11.2">2</text>`, 'plan bk', `data-sys="${i}"`); lab.add(i); }
      for (const i of S.nogo || []) { h += at(i, `<g class="gi">${GL.nogo}</g>`, 'spot sp-nogo', `data-spot="nogo" data-sys="${i}"`); lab.add(i); }
      for (const p of S.spots || []) { h += at(p.sys, `<circle class="sb" r="10"/><g class="gi">${GL[p.kind] || ''}</g>`, 'spot sp-' + p.kind, `data-spot="${p.kind}" data-sys="${p.sys}"${p.label ? ` data-label="${esc(p.label)}"` : ''}`); if (!['lgate', 'rim'].includes(p.kind)) lab.add(p.sys); }
      for (const [a, b] of S.links || []) h = `<path class="wh hot" d="${bow(a, b)}"/>` + h;
      for (const i of S.forts || []) lab.add(i);
      G('sel').innerHTML = h;
      // the way there
      let r = '';
      const routes = S.route ? (S.route.multi || [S.route]) : [];
      for (const R of routes) if (R.path && R.path.length > 1) {
        r += `<path class="rt-c" d="${R.path.map((i, n) => (n ? 'L' : 'M') + d.sys.get(i).x + ' ' + d.sys.get(i).y).join('')}"/><path class="rt" d="${R.path.map((i, n) => (n ? 'L' : 'M') + d.sys.get(i).x + ' ' + d.sys.get(i).y).join('')}"/>`;
        lab.add(R.path[0]); lab.add(R.to);
      }
      G('route').innerHTML = r;
      const fights = S.route ? S.route.fights : [];
      let pins = '';
      for (const f of fights || []) { const [c] = X.odds(f.power); pins += at(f.sys, `<circle class="fx" r="5.5"/><path class="fxx" d="M-2.6-2.6L2.6 2.6M2.6-2.6L-2.6 2.6"/>`, 'fight ' + c, `data-sys="${f.sys}"`); }
      for (const p of S.pins || []) { pins += at(p.sys, `<circle class="pr" r="12"/><circle class="pr2" r="16"/>`, 'pinm', `data-sys="${p.sys}"`); lab.add(p.sys); }
      if (S.pin != null) { pins += at(S.pin, `<circle class="pr" r="10"/>`, 'pinm one', `data-sys="${S.pin}"`); lab.add(S.pin); }
      G('pin').innerHTML = pins;
      const pinLab = new Map((S.pins || []).map(p => [p.sys, p.label]));
      G('labels').innerHTML = [...lab].map(i => nameAt(i, (X.isMe(d.sys.get(i).o) ? 'mine' : '') + (pinLab.has(i) ? ' pinl' : ''), pinLab.get(i) ? `${d.sys.get(i).n} · ${pinLab.get(i)}` : null)).join('');
      // what was drawn, noted before the marks are stacked: stacking changes with the zoom, what the key lists doesn't
      drawSig = ['sel', 'over', 'pol', 'route', 'forts', 'zone'].map(g => G(g).innerHTML.length).join();
      relayout(true);
    }

    // ---------------------------------------------------------------- the key: only what is on screen right now
    const keyHost = opts.keyHost || host.querySelector('.g-key');
    if (opts.keyHost) { host.querySelector('.g-key').remove(); host.querySelector('[data-z="names"]').remove(); }
    const KEYNAME = {khan: 'Khan could rise', khan_far: 'Other clans', worm: 'Voidworms', worm_door: 'Wormhole end', nogo: 'Never claim', hub: 'Contingency', cetana: 'Cetana', rim: 'Prethoryn landing', lgate: 'L-Gate'};
    const sw = c => `<i class="k-sw ${c}"></i>`;
    /* a short line drawn with the map's own classes, so it looks exactly like the line on the map */
    const ln = (paths, wrap, head) => ({line: true, html: `<g class="${wrap || ''}">${paths.map(c => `<path class="${c}" d="M2 7H${head ? 20 : 26}"/>`).join('')}${head ? `<path class="${head}" d="M20 7l-6-3.6v7.2z"/>` : ''}</g>`});
    /* [what it is, how to tell it is drawn, icon, words]. An icon left null is copied from the first mark the test found. */
    const KEYS = [
      ['fog', () => !!svg.querySelector('.l-fog .uk'), {line: true, html: '<g class="fogk"><path class="stub" d="M2 7H13"/><circle class="uk" cx="17" cy="7" r="1.7"/><circle class="uk" cx="23" cy="4" r="1.7"/><circle class="uk" cx="24" cy="11" r="1.7"/></g>'}, 'Unexplored'],
      ['bloc', () => blocsOn && terrIn('.emp.inbl'), sw('ks-bloc'), 'Bloc: fights together'],
      ['alone', () => blocsOn && terrIn('.emp:not(.inbl):not(.lv-you)'), sw('ks-alone'), 'Stands alone'],
      ['you', () => terrIn('.emp.lv-you'), sw('ks-terr you" style="--ec:' + X.rgb(0)), 'Your space'],
      ['fortify', () => base() === 'threat' && terrIn('.emp.lv-fortify'), sw('ks-terr fort'), 'Fortify against'],
      ['watch', () => base() === 'threat' && terrIn('.emp.lv-watch'), sw('ks-terr watch'), 'Watch'],
      ['sidea', () => base() === 'politics' && terrIn('.emp.side-a'), sw('ks-side a'), 'Attacking side'],
      ['sided', () => base() === 'politics' && terrIn('.emp.side-d'), sw('ks-side d'), 'Defending side'],
      ['war', () => lineIn('.l-pol .wf'), ln(['wf', 'wf2'], 'war'), 'War front'],
      ['wb', () => mkIn('.l-over .wb'), null, 'War no., points at the attacked'],
      ['plan', () => lineIn('.l-pol .pf'), ln(['pf'], 'wplan'), 'War being planned'],
      ['pb', () => mkIn('.l-over .pb'), null, 'Planned war and month'],
      ['pact', () => lineIn('.l-pol .kf'), ln(['kf'], 'kpact'), 'Defence pact'],
      ['subj', () => !blocsOn && base() === 'politics' && terrIn('.emp.subj'), sw('ks-subj'), "Subject (overlord's stripes)"],
      ['fed', () => !blocsOn && base() === 'politics' && terrIn('.emp.fed'), sw('ks-fed'), 'Federation'],
      ['cap', () => mkIn('.capm'), null, 'Capital'],
      ['fort', () => mkIn('.l-forts .fort.r-fort:not(.mixed):not(.soft)'), null, 'Your bastion'],
      ['fyard', () => mkIn('.l-forts .fort.r-yard:not(.mixed)'), null, 'Your shipyard'],
      ['fanchor', () => mkIn('.l-forts .fort.r-anchor:not(.mixed):not(.soft)'), null, 'Your anchorage'],
      ['ftrade', () => mkIn('.l-forts .fort.r-trade:not(.mixed)'), null, 'Your trade hub'],
      ['fother', () => mkIn('.l-forts .fort.r-scan:not(.mixed), .l-forts .fort.r-mine:not(.mixed), .l-forts .fort.r-empty'), null, 'Your other starbase'],
      ['fmix', () => mkIn('.l-forts .fort.mixed:not(.soft)'), null, 'Two jobs (hybrid)'],
      ['fsoft', () => mkIn('.l-forts .fort.soft'), null, 'Holds a choke, not a bastion'],
      ['fpnow', () => mkIn('.fp.now'), null, 'Build now'],
      ['fpover', () => mkIn('.fp.over'), null, 'Next (over limit)'],
      ['fpev', () => mkIn('.fp.ev'), null, 'If an event fires'],
      ['front', () => mkIn('.l-sel .plan:not(.bk)'), null, 'Front-line fort'],
      ['backup', () => mkIn('.l-sel .plan.bk'), null, 'Backup fort'],
      ['risk', () => lineIn('.zn.risk'), sw('ks-zn risk'), 'Falls if the front breaks'],
      ['lost', () => lineIn('.zn.lost'), sw('ks-zn lost'), 'Given up'],
      ['inpath', () => lineIn('.inpath'), ln(['inpath']), 'Their way in'],
      ['door', () => lineIn('.door .dl'), ln(['dl'], 'door', 'ah'), 'Way in'],
      ['take', () => mkIn('.l-sel .take'), null, 'Take'],
      ['msel', () => mkIn('.l-sel .mega'), null, 'Megastructure'],
      ['route', () => lineIn('.l-route .rt'), ln(['rt-c', 'rt']), 'Best way there'],
      ['fwin', () => mkIn('.fight.o-win'), null, 'Fight you win'],
      ['fclose', () => mkIn('.fight.o-close'), null, 'Close fight'],
      ['flose', () => mkIn('.fight.o-lose'), null, 'Fight you lose'],
      ['rbo', () => mkIn('.resb:not(.mine)'), null, 'Others make'],
      ['rbm', () => mkIn('.resb.mine'), null, 'You make'],
      ['ru', () => mkIn('.resu'), null, 'Not mined yet'],
      ['mgood', () => mkIn('.mgm.v-good:not(.bld)'), null, 'Worth it'],
      ['mok', () => mkIn('.mgm.v-ok:not(.bld)'), null, 'Pays its way'],
      ['mwaste', () => mkIn('.mgm.v-waste:not(.bld)'), null, 'Costs more than it makes'],
      ['mbld', () => mkIn('.mgm.bld'), null, 'Being built'],
      ['mutil', () => mkIn('.mgm.v-utility:not(.bld)'), null, 'No output'],
      ['mruin', () => mkIn('.mgm.v-ruined'), null, 'Ruined'],
      ['mlose', () => mkIn('.mon.o-lose'), null, 'Beats you'],
      ['mclose', () => mkIn('.mon.o-close'), null, 'Close fight'],
      ['mwin', () => mkIn('.mon.o-win'), null, 'You can clear'],
      ['mcalm', () => mkIn('.mon.o-calm'), null, 'Leaves you alone'],
      ...X.sci.keys(s => mkIn(s)),
      ['lgate', () => mkIn('.gate.lg'), null, 'L-Gate'],
      ['gw', () => mkIn('.gate.gw:not(.ruined)'), null, 'Gateway'],
      ['gwr', () => mkIn('.gate.gw.ruined'), null, 'Ruined gateway'],
      ['rlane', () => lineIn('.l-lanes .pl-relay'), ln(['pl-relay pl-under', 'pl-relay pl-over']), 'Relay lane'],
      ['rlanec', () => lineIn('.l-lanes .pl-relayc'), ln(['pl-relayc']), 'Relay lane, closed to you'],
      ['relay', () => mkIn('.gate.rl'), null, 'Lone Hyper Relay'],
      ['worm', () => lineIn('.wh.hot'), ln(['wh hot']), 'Wormhole'],
      ['wend', () => mkIn('.gate.wend'), null, 'Wormhole end (both ends share a number)'],
      ['closed', () => lineIn('.l-lanes .pl-closed'), ln(['pl-closed']), 'Closed to you'],
      ...Object.keys(KEYNAME).map(kk => ['sp-' + kk, () => mkIn('.spot.sp-' + kk), null, KEYNAME[kk]])
    ];
    const base = () => BASE[layer];
    /* drawn = in the picture somewhere (any zoom), not hidden by this layer's styles. Marks hidden only to avoid
       overlaps at this zoom still count: they come back as you zoom in. */
    let shows = null;   // while the key is worked out: what each group's style says, so hundreds of marks don't ask again
    const drawn = el => {
      const r = el.getBoundingClientRect(); if (r.width + r.height <= 0) return false;
      const gone = !!el.closest('.sk-gone');
      for (let n = el; n && n !== svg; n = n.parentNode) {
        let v = shows && shows.get(n);
        if (v == null) { const cs = getComputedStyle(n); v = cs.display === 'none' || +cs.opacity < .05 ? 0 : cs.visibility === 'hidden' ? 1 : 2; if (shows) shows.set(n, v); }
        if (!v || (!gone && v === 1)) return false;
      }
      return true;
    };
    const first = sel => { for (const el of svg.querySelectorAll(sel)) if (drawn(el)) return el; return null; };
    const mkIn = sel => {
      let best = null, ba = -1, n = 0;
      for (const el of svg.querySelectorAll(sel)) { if (!drawn(el)) continue; const sc = el.querySelector(':scope > .sc'), b = sc && sc.getBBox(), a = b ? b.width * b.height : 0; if (a > ba) { ba = a; best = el; } if (++n >= 400) break; }
      return best;
    };
    const lineIn = sel => !!first(sel);
    const terrIn = sel => !!first('.l-terr ' + sel + ' .ef');
    /* a mark's icon: the mark itself, copied out of the map without its zoom scaling or overlap shifts */
    function markIcon(el) {
      const sc = el.querySelector(':scope > .sc'); if (!sc) return '';
      const cls = el.getAttribute('class').replace(/\b(sk-lead|sk-dot|sk-gone|sk|hot|mk)\b/g, ' ').replace(/\s+/g, ' ').trim();
      // a wormhole end, and a numbered find, show # in the key, not one of their numbers
      const inner = sc.innerHTML.replace(/<text class="(bd|lb)[^"]*"[^>]*>[^<]*<\/text>/g, '').replace(/(<text class="(?:pnum|nu)"[^>]*>)[^<]*/g, '$1#');
      return `<svg class="k-ic" data-fit><g class="${cls}" style="${(el.getAttribute('style') || '').replace(/--(o[xy]|ms):[^;]*;?/g, '')}">${inner}</g></svg>`;
    }
    /* The key's groups, in the order they stand. A layer's own groups come first and never move. Ties and Blocs trade
       places at the end when the Blocs switch flips, and what you pick goes last, so neither moves anything before it. */
    const KGROUPS = [
      ['emp', 'Empires', ['fog', 'you', 'fortify', 'watch', 'cap']],
      ['wars', 'Wars', ['war', 'wb', 'plan', 'pb', 'pact']],
      ['forts', 'Forts', ['fort', 'fyard', 'fanchor', 'ftrade', 'fother', 'fmix', 'fsoft', 'fpnow', 'fpover', 'fpev']],
      ['res', 'Resources', ['rbo', 'rbm', 'ru']],
      ['megas', 'Megas', ['mgood', 'mok', 'mwaste', 'mbld', 'mutil', 'mruin']],
      ['mons', 'Monsters', ['mlose', 'mclose', 'mwin', 'mcalm']],
      ['sci', 'Finds', X.sci.keyIds],
      ['gates', 'Gates', ['lgate', 'gw', 'gwr', 'relay', 'wend']],
      ['lanes', 'Lanes', ['rlane', 'rlanec', 'closed']],
      ['ties', 'Ties', ['subj', 'fed']],
      ['blocs', 'Blocs', ['bloc', 'alone']],
      ['pick', 'Your pick', ['sidea', 'sided', 'front', 'backup', 'risk', 'lost', 'inpath', 'door', 'take', 'msel', 'worm', 'route', 'fwin', 'fclose', 'flose', ...Object.keys(KEYNAME).map(kk => 'sp-' + kk)]]
    ];
    /* when the key runs past two rows, groups fold to their icons, the far end first. A layer's own subject folds last.
       Ties and Blocs, which the switch trades, and a pick, only ever fold themselves */
    const KFOLD = ['lanes', 'sci', 'gates', 'mons', 'megas', 'res', 'forts', 'wars', 'emp'], KSW = ['ties', 'blocs'];
    const KMAIN = {threats: ['emp'], defence: ['forts'], politics: ['wars', 'ties'], resources: ['res'], megas: ['megas'], monsters: ['mons'], science: ['sci'], gates: ['gates', 'lanes']};
    /* every entry each layer's key has shown: a pick can hide some of the layer's own marks for a while (a threat's
       forts replace the fort plan), and the key keeps listing them, so it never shrinks or shifts under a pick */
    const kSeen = new Map(), kAside = new Set(['subj', 'fed', 'bloc', 'alone', ...KGROUPS.find(g => g[0] === 'pick')[2]]);
    let kt = 0, keySig = '';
    const keyList = () => opts.keyHost ? keyHost.querySelector('.g-kl') : keyHost;
    function key() {
      clearTimeout(kt);
      kt = setTimeout(() => {
        // a hover spotlight changes nothing in the key, so it doesn't rebuild it
        // (nor does a zoom step: the spaces those classes leave behind must not count as a change)
        const cls = svg.getAttribute('class').replace(/\b(z2|z4|pt|bl-spot)\b/g, '').replace(/\s+/g, ' ').trim();
        const sig = [layer, resKey, namesOn, cls, drawSig, JSON.stringify((sel && sel.warSides) || '')].join('|');
        if (sig === keySig) return;
        keySig = sig;
        const entry = (K, h) => {
          const ic = K[2] == null ? (h instanceof Element ? markIcon(h) : '') : K[2].line ? `<svg class="k-ic kln" width="28" height="14" viewBox="0 0 28 14">${K[2].html}</svg>` : K[2];
          return `<span class="ke" data-k="${K[0]}">${ic}<em>${esc(K[3])}</em></span>`;
        };
        const test = K => { try { return K[1](); } catch (e) { return false; } };
        const hit = new Map();
        shows = new Map();
        for (const K of KEYS) { const h = test(K); if (h) hit.set(K[0], entry(K, h)); }
        shows = null;
        const lk = layer + '|' + (layer === 'resources' ? resKey : '');
        const seen = kSeen.get(lk) || new Map();
        for (const [kk, h] of hit) if (!kAside.has(kk) && !seen.has(kk)) seen.set(kk, h);
        kSeen.set(lk, seen);
        for (const [kk, h] of seen) if (!hit.has(kk)) hit.set(kk, h);
        /* the group the other side of the Blocs switch would show: laid out too while the fit is worked out, so flipping
           the switch never folds anything else */
        const altG = BL.length ? (blocsOn ? 'ties' : 'blocs') : null, alt = new Map();
        if (altG) {
          const was = blocsOn; blocsOn = !was;
          try { for (const K of KEYS) if (KGROUPS.find(g => g[0] === altG)[2].includes(K[0])) { const h = test(K); if (h) alt.set(K[0], entry(K, h)); } } finally { blocsOn = was; }
        }
        let html = layer === 'resources' ? `<span class="k-res">${X.ico(resKey, 'g-ri s')}${esc(d.resName.get(resKey))}</span>` : '', shown = 0;
        for (const [g, name, ks] of KGROUPS) {
          const from = g === altG ? alt : hit, items = ks.filter(kk => from.has(kk));
          if (!items.length) continue;
          const a = g === altG ? ' alt' : '';
          if (!a) shown++;
          html += `${html ? `<i class="ksep${a}" aria-hidden="true"></i>` : ''}<span class="kg${a}" data-g="${g}"><b class="kgl">${esc(name)}</b>${items.map(kk => from.get(kk)).join('')}</span>`;
        }
        if (!shown && !html.includes('k-res')) html = '<span class="k-none">Nothing marked here</span>' + (html ? '<i class="ksep alt" aria-hidden="true"></i>' + html : '');
        const kl = keyList();
        // every icon svg wears the map's classes (so layer styles apply) and is framed to what it holds, at map size
        const mc = cls.replace(/\bg-svg\b/, 'g-svk').replace(/\b(has-sel)\b/g, '').replace(/\s+/g, ' ').trim();
        if (kl._html === html + mc) return;
        popClose();
        kl.innerHTML = html; kl._html = html + mc;
        kl.querySelectorAll('svg.k-ic').forEach(k => {
          k.setAttribute('class', 'k-ic ' + (k.classList.contains('kln') ? 'kln ' : '') + mc);
          if (!k.hasAttribute('data-fit')) return;
          const b = k.firstElementChild.getBBox(), pad = 2, w = b.width + pad * 2, h = b.height + pad * 2, f = Math.min(1, 20 / Math.max(w, h, 1));
          k.setAttribute('viewBox', `${(b.x - pad).toFixed(1)} ${(b.y - pad).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)}`);
          k.setAttribute('width', (w * f).toFixed(1)); k.setAttribute('height', (h * f).toFixed(1));
        });
        keyFit();
      }, 120);
    }
    const kOff = el => el.classList.contains('gone') || el.classList.contains('ph');
    const kWorded = el => el.classList.contains('kg') && !el.classList.contains('k-fold');
    /* how many rows the key takes now: items sit on rows of one height, so their tops give the rows */
    function keyRows(kl) {
      const tops = [];
      for (const el of kl.children) {
        if (kOff(el) || el.classList.contains('ksep')) continue;
        for (const it of kWorded(el) ? el.querySelectorAll('.ke') : [el]) {
          const t = it.getBoundingClientRect().top;
          if (!tops.some(x => Math.abs(x - t) < 8)) tops.push(t);
        }
      }
      return tops.length;
    }
    /* a rule between groups, but never at the start or end of a row. Taken in order, so each one is judged on the
       layout the ones before it left */
    function keySeps(kl) {
      const first = el => kWorded(el) ? el.querySelector('.ke') : el;
      const last = el => { if (!kWorded(el)) return el; const ks = el.querySelectorAll('.ke'); return ks[ks.length - 1]; };
      const mid = el => { const r = el.getBoundingClientRect(); return r.top + r.height / 2; };
      for (const sp of kl.querySelectorAll(':scope > .ksep')) {
        sp.classList.remove('edge');
        if (kOff(sp)) continue;
        let p = sp.previousElementSibling, nx = sp.nextElementSibling;
        while (p && (kOff(p) || p.classList.contains('ksep'))) p = p.previousElementSibling;
        while (nx && kOff(nx)) nx = nx.nextElementSibling;
        const a = p && last(p), z = nx && !nx.classList.contains('ksep') && first(nx), m = mid(sp);
        if (!a || !z || Math.abs(mid(a) - m) > 6 || Math.abs(mid(z) - m) > 6) sp.classList.add('edge');
      }
    }
    /* The key keeps two rows: words while they fit, else groups fold to their icons (words in a card on hover).
       Which of the layer's groups fold is settled first, with room kept for both sides of the Blocs switch at their
       folded size and the pick set aside, so neither the switch nor a pick ever changes it. The switch's group and
       then the pick take the room that is left: words, else icons, else +N. */
    function keyFit() {
      const kl = keyList();
      if (!kl || !kl.isConnected || !kl.offsetWidth) return;
      const groupOf = id => kl.querySelector(`:scope > .kg[data-g="${id}"]`);
      const mark = (g, c, on) => { if (!g) return; g.classList.toggle(c, on); const sp = g.previousElementSibling; if (sp && sp.classList.contains('ksep')) sp.classList.toggle(c, on); };
      kl.querySelectorAll(':scope > .kg').forEach(g => { g.classList.remove('k-fold', 'gone', 'ph'); g.removeAttribute('tabindex'); g.removeAttribute('role'); g.removeAttribute('aria-label'); g.removeAttribute('aria-expanded'); });
      kl.querySelectorAll(':scope > .ksep').forEach(sp => sp.classList.remove('edge', 'gone', 'ph'));
      const more = kl.querySelector(':scope > .k-more'); if (more) more.remove();
      const fits = () => { keySeps(kl); return keyRows(kl) <= 2; };
      const fold = g => {
        if (!g || g.classList.contains('k-fold')) return;
        g.classList.add('k-fold'); g.tabIndex = 0; g.setAttribute('role', 'button'); g.setAttribute('aria-expanded', 'false');
        g.setAttribute('aria-label', `${g.querySelector('.kgl').textContent}: ${[...g.querySelectorAll('.ke em')].map(e => e.textContent).join(', ')}`);
      };
      const unfold = g => { g.classList.remove('k-fold'); g.removeAttribute('tabindex'); g.removeAttribute('role'); g.removeAttribute('aria-label'); g.removeAttribute('aria-expanded'); };
      /* words if they fit, else icons */
      const settle = g => { if (!g) return; unfold(g); if (!fits()) fold(g); };
      const main = KMAIN[layer] || [], order = [...KFOLD.filter(g => !main.includes(g)), ...KFOLD.filter(g => main.includes(g))];
      // the layer's own key, with the pick set aside and both sides of the switch in, folded
      const pick = groupOf('pick');
      mark(pick, 'ph', true);
      KSW.forEach(id => fold(groupOf(id)));
      if (!fits()) for (const id of order) { fold(groupOf(id)); if (fits()) break; }
      // now as it shows: the other side of the switch out, then the switch's group and the pick take what is left
      kl.querySelectorAll(':scope > .alt').forEach(el => el.classList.add('ph'));
      KSW.forEach(id => { const g = groupOf(id); if (g && !g.classList.contains('alt')) settle(g); });
      mark(pick, 'ph', false);
      settle(pick);
      if (fits()) return;
      // no room for the pick even as icons: it goes behind +N, and the layer's key stays as it is
      const b = document.createElement('button'); b.className = 'k-more'; b.type = 'button'; b.setAttribute('aria-expanded', 'false'); kl.appendChild(b);
      const hide = g => {
        mark(g, 'gone', true);
        const gone = [...kl.querySelectorAll(':scope > .kg.gone')], hid = gone.reduce((n, x) => n + x.querySelectorAll('.ke').length, 0);
        // only the pick hidden: say so, rather than a bare count
        b.textContent = gone.length === 1 && gone[0] === pick ? `Your pick · ${hid}` : `+${hid} more`;
        b.setAttribute('aria-label', gone.length === 1 && gone[0] === pick ? `Your pick: ${hid} more in the key` : `${hid} more in the key`);
      };
      if (pick) { hide(pick); if (fits()) return; }
      // a very narrow window: fold the rest, then groups go behind +N from the end
      for (const id of [...order, ...KSW]) { fold(groupOf(id)); if (fits()) return; }
      const gs = [...kl.querySelectorAll(':scope > .kg:not(.ph):not(.gone)')];
      for (let i = gs.length - 1; i > 0; i--) { hide(gs[i]); if (fits()) return; }
    }
    /* a folded group, or +N, shows its words in a small card under it: on hover, or pinned by a click or Enter */
    const kpop = document.createElement('div'); kpop.className = 'g-kpop'; kpop.hidden = true; kpop.setAttribute('role', 'tooltip');
    let kpFor = null, kpPin = false, kpT = 0;
    function popOpen(el, pin) {
      clearTimeout(kpT);
      if (kpFor && kpFor !== el) popClose();
      const kl = keyList(), gs = el.classList.contains('k-more') ? [...kl.querySelectorAll('.kg.gone')] : [el];
      kpop.innerHTML = gs.map(g => `<div class="kp-g"><b>${esc(g.querySelector('.kgl').textContent)}</b>${[...g.querySelectorAll('.ke')].map(e => e.outerHTML).join('')}</div>`).join('');
      kpop.hidden = false; kpFor = el; kpPin = kpPin || !!pin;
      el.classList.add('open'); el.setAttribute('aria-expanded', 'true');
      const hb = kpop.offsetParent ? kpop.offsetParent.getBoundingClientRect() : keyHost.getBoundingClientRect(), b = el.getBoundingClientRect();
      kpop.style.left = Math.max(0, Math.min(b.left - hb.left - 8, hb.width - kpop.offsetWidth)).toFixed(0) + 'px';
      kpop.style.top = (b.bottom - hb.top + 6).toFixed(0) + 'px';
    }
    function popClose() {
      clearTimeout(kpT);
      if (kpFor) { kpFor.classList.remove('open'); kpFor.setAttribute('aria-expanded', 'false'); }
      kpFor = null; kpPin = false; kpop.hidden = true;
    }
    const popLater = () => { if (!kpPin) { clearTimeout(kpT); kpT = setTimeout(popClose, 160); } };
    function keyEvents(kl) {
      const opener = e => e.target.closest && e.target.closest('.kg.k-fold, .k-more');
      kl.addEventListener('mouseover', e => { const o = opener(e); if (o) { if (!kpPin || kpFor === o) popOpen(o); } else popLater(); });
      kl.addEventListener('mouseleave', popLater);
      kl.addEventListener('click', e => { const o = opener(e); if (!o) return; if (kpPin && kpFor === o) popClose(); else { kpPin = false; popOpen(o, true); } });
      kl.addEventListener('keydown', e => { const o = opener(e); if (!o) return; if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (kpPin && kpFor === o) popClose(); else { kpPin = false; popOpen(o, true); } } else if (e.key === 'Escape') { popClose(); o.focus(); } });
      kpop.addEventListener('mouseenter', () => clearTimeout(kpT));
      kpop.addEventListener('mouseleave', popLater);
      document.addEventListener('pointerdown', e => { if (kpPin && !kpop.contains(e.target) && !(kpFor && kpFor.contains(e.target))) popClose(); }, {signal: X.life.signal});
    }
    if (opts.keyHost) {
      keyHost.classList.add('g-keyb');
      keyHost.innerHTML = `<b class="g-kt">KEY</b><div class="g-kl"></div><div class="g-ksw">${BL.length ? '<button class="g-nsw" data-z="blocs" aria-pressed="false" title="Colour the empires by who would fight together in a war">Blocs<i aria-hidden="true"></i></button>' : ''}<button class="g-nsw" data-z="names" aria-pressed="false" title="Show the name of every system">System names<i aria-hidden="true"></i></button></div>`;
      keyHost.appendChild(kpop);
      let kw = 0; new ResizeObserver(() => { if (keyHost.offsetWidth !== kw) { kw = keyHost.offsetWidth; popClose(); keyFit(); } }).observe(keyHost);
      keyHost.querySelector('[data-z="names"]').addEventListener('click', () => ctl.names(!namesOn));
      const bb = keyHost.querySelector('[data-z="blocs"]'); if (bb) bb.addEventListener('click', () => ctl.blocs(!blocsOn));
    } else host.appendChild(kpop);
    keyEvents(keyList());

    // ---------------------------------------------------------------- pan / zoom
    function px() { const r = svg.getBoundingClientRect(); return Math.min(r.width / VB[2], r.height / VB[3]) || 1; }
    let kPat = 0;
    function apply() {
      const ps = px();   // measured before anything changes, so moving the map never makes the browser lay it out twice
      root.setAttribute('transform', `translate(${tx} ${ty}) scale(${k})`);
      if (k !== kPat) { kPat = k; svg.querySelectorAll('.cpat').forEach(p => p.setAttribute('patternTransform', `scale(${(1 / k).toFixed(4)}) rotate(${p.dataset.rot})`)); }
      svg.style.setProperty('--ik', 1 / (k * ps)); svg.classList.toggle('z2', k >= 2.2); svg.classList.toggle('z4', k >= 4); atlasZoom(); relayout(false);
    }
    const PR = {you: 0, fortify: 1, watch: 2, ignore: 3};
    const hit = (a, b, m) => a.left < b.right + m && a.right > b.left - m && a.top < b.bottom + m && a.bottom > b.top - m;
    const ovl = (a, b) => Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) * Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
    const area = r => Math.max(1, (r.right - r.left) * (r.bottom - r.top));
    const sysOf = el => { const m = /translate\(([-\d.e]+) ([-\d.e]+)\)/.exec(el.getAttribute('transform') || ''); return m ? [+m[1], +m[2]] : null; };
    /* ---------- marks that share a system sit side by side on one small plate above the star, its tick pointing at the star;
       rings stay round the star. Where a plate would cover marks already placed, the most important mark stays with a
       coloured pip for each other one; where even that would cover them it shrinks to a dot, else it hides (pointing at the
       star shows them all). Worked out once for each zoom step over the whole map, most important first, so moving the map
       never changes what shows. */
    const RINGS = '.take,.mega,.pinm,.resb,.resu,.capm';
    const BADGES = '.l-over .mk, .l-forts .mk, .l-sel .mk, .l-pin .mk';
    const RANK = [['.fight', 0], ['.wb', 0], ['.pb', 1], ['.kb', 2], ['.l-sel .spot', 1], ['.l-sel .plan', 1], ['.fp.now', 2], ['.fort.hot', 2], ['.mon.o-lose', 3], ['.fort', 4],
      ['.mgm.mine.v-good', 4], ['.mgm.mine.v-ok', 4.2], ['.mgm.mine.v-waste', 4.4], ['.mgm.mine', 4.6], ['.mgm.v-good', 5], ['.mgm.v-waste', 5],
      ['.mon.o-close', 5], ['.mon.o-win', 6], ['.gate.lg', 7], ['.gate.gw', 7], ['.fp.over', 7], ['.fp.ev', 8], ['.mgm.v-ok', 8], ['.gate.wend', 9], ['.mgm', 10], ['.mon.o-calm', 11], ['.gate.rl', 12], ['.mk', 13]];
    const rank = el => (RANK.find(([q]) => el.matches(q)) || [0, 13])[1];
    const TIERS = [0.9, 1.5, 2.3, 3.5, 5.5, 8.5, 13];
    const tierOf = kk => { let t = 0; TIERS.forEach((T, i) => { if (kk >= T * .999) t = i; }); return t; };
    const kxy = (x, y) => Math.round(x * 10) + ',' + Math.round(y * 10);
    const sysAt = new Map(d.systems.map(s => [kxy(s.x, s.y), s.id]));
    const DOT = .48;
    // boxes as {l, t, r, b}, in screen px around a mark's own spot
    const bx = b => ({l: b.x, t: b.y, r: b.x + b.width, b: b.y + b.height});
    const bMove = (r, x, y) => ({l: r.l + x, r: r.r + x, t: r.t + y, b: r.b + y});
    const bArea = r => Math.max(1, (r.r - r.l) * (r.b - r.t));
    const bOvl = (a, b) => Math.max(0, Math.min(a.r, b.r) - Math.max(a.l, b.l)) * Math.max(0, Math.min(a.b, b.b) - Math.max(a.t, b.t));
    /* the colour a mark reads as: its most colourful fill or stroke, else its lightest */
    function tint(el) {
      let best = null, bs = -1;
      for (const sh of el.querySelectorAll('.sc path, .sc circle, .sc rect, .sc polygon')) {
        const cs = getComputedStyle(sh);
        for (const v of [cs.fill, cs.stroke]) {
          const m = /rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/.exec(v || ''); if (!m || m[4] === '0') continue;
          const c = [+m[1], +m[2], +m[3]], sat = Math.max(...c) - Math.min(...c), lum = (c[0] + c[1] + c[2]) / 3;
          const score = sat > 40 ? 1000 + sat : lum;
          if (score > bs) { bs = score; best = v; }
        }
      }
      return best || 'var(--ink2)';
    }
    /* one row of marks centred on (cx, cy), each in a slot as wide as the mark */
    function row(items, cx, cy) {
      const ws = items.map(o => Math.min(24, o.b.width)), tot = ws.reduce((a, w) => a + w, 0) + 3 * (items.length - 1);
      let x = cx - tot / 2;
      return items.map((o, i) => { const c = {x: x + ws[i] / 2, y: cy}; x += ws[i] + 3; return c; });
    }
    // the shift that puts a mark's middle on c, at scale sc
    const centreOn = (o, c, sc) => ({x: c.x / sc - (o.b.x + o.b.width / 2), y: c.y / sc - (o.b.y + o.b.height / 2)});
    // the plate may slide sideways by dx when something is in the way; its pointer stays on the star
    function stripGeom(g, dx = 0) {
      const h = Math.max(...g.map(o => Math.min(24, o.b.height))), pos = row(g, dx, -10 - h / 2);
      const w = g.reduce((a, o) => a + Math.min(24, o.b.width), 0) + 3 * (g.length - 1) + 8;
      return {pos, plate: {l: dx - w / 2, r: dx + w / 2, t: -14 - h, b: -6}};
    }
    const SLIDE = [0, -.5, .5, -1, 1];
    /* the most important mark where it always sits, with a pip under it for each other one */
    function leadGeom(g) {
      const lb = bx(g[0].b), n = g.length - 1;
      if (!n) return {box: lb};
      const cx = (lb.l + lb.r) / 2, y = Math.max(lb.b, 1) + 5, pips = g.slice(1).map((o, i) => ({x: cx + (i - (n - 1) / 2) * 8, y}));
      return {pips, box: {l: Math.min(lb.l, pips[0].x - 4.5), r: Math.max(lb.r, pips[n - 1].x + 4.5), t: lb.t, b: Math.max(lb.b, y + 4.5)}};
    }
    let groups = new Map(), stackTop = new Map(), stackBot = new Map(), stackSig = '';
    function clearStack() {
      for (const el of svg.querySelectorAll('.mk.sk')) { el.classList.remove('sk', 'sk-lead', 'sk-dot', 'sk-gone'); for (const v of ['--ox', '--oy', '--ms']) el.style.removeProperty(v); }
      G('plate').innerHTML = ''; G('pips').innerHTML = ''; fan(null);
      groups = new Map(); stackTop = new Map(); stackBot = new Map();
    }
    function stackMarks() {
      clearStack();
      const T = TIERS[tierOf(k)] * px(), byKey = new Map();
      for (const el of svg.querySelectorAll(BADGES)) {
        if (el.matches(RINGS)) continue;
        const p = sysOf(el), sc = el.querySelector(':scope > .sc'); if (!p || !sc) continue;
        const key = el.getAttribute('transform');
        (byKey.get(key) || byKey.set(key, []).get(key)).push({el, p, r: rank(el), hot: el.classList.contains('hot') || !!el.closest('.l-sel, .l-pin'), b: sc.getBBox()});
      }
      for (const g of byKey.values()) g.sort((a, b) => (b.hot - a.hot) || a.r - b.r);
      const order = [...byKey].sort(([, a], [, b]) => (b[0].hot - a[0].hot) || a[0].r - b[0].r || b.length - a.length || a[0].p[0] - b[0].p[0] || a[0].p[1] - b[0].p[1]);
      // with a pick, the rest keep clear of its rings and marks
      const picked = svg.classList.contains('has-sel');
      const hotRings = !picked ? [] : [...svg.querySelectorAll('.l-pin .pinm, .l-sel .mk')].map(el => {
        const p = sysOf(el), sc = el.querySelector(':scope > .sc'); return p && sc ? bMove(bx(sc.getBBox()), p[0] * T, p[1] * T) : null;
      }).filter(Boolean);
      const kept = [], dots = [], plates = [], pips = [];
      for (const [key, g] of order) {
        const [L, ...rest] = g, [x, y] = L.p, abs = r => bMove(r, x * T, y * T), faded = picked && !L.hot;
        const ok = r => { const a = abs(r); return !kept.some(K => bOvl(a, K) > .15 * Math.min(bArea(a), bArea(K))) && !(faded && hotRings.some(R => bOvl(a, R) > .15 * bArea(a))); };
        let form = null, geo = null;
        if (rest.length) {
          const P0 = stripGeom(g).plate, lim = Math.max(0, (P0.r - P0.l) / 2 - 8);
          for (const f of SLIDE) { const t = stripGeom(g, f * lim); if (ok(t.plate)) { geo = t; form = 'strip'; break; } }
        }
        if (!form) { geo = leadGeom(g); if (ok(geo.box)) form = 'lead'; }
        if (form) kept.push(abs(form === 'strip' ? geo.plate : geo.box));
        else {
          const lb = bx(L.b), c = {x: (lb.l + lb.r) / 2, y: (lb.t + lb.b) / 2}, w = (lb.r - lb.l) * DOT / 2, h = (lb.b - lb.t) * DOT / 2;
          const m = abs({l: c.x - w, r: c.x + w, t: c.y - h, b: c.y + h});
          form = dots.some(D => bOvl(m, D) > .5 * bArea(m)) || kept.some(K => bOvl(m, K) > .5 * bArea(m)) ? 'gone' : 'dot';
          if (form === 'dot') dots.push(m);
          geo = {c};
        }
        groups.set(key, {g, form});
        g.forEach(o => o.el.classList.add('sk'));
        const place = (o, c, sc) => { const m = centreOn(o, c, sc); o.el.style.setProperty('--ox', m.x.toFixed(1) + 'px'); o.el.style.setProperty('--oy', m.y.toFixed(1) + 'px'); if (sc !== 1) o.el.style.setProperty('--ms', sc); };
        const sid = sysAt.get(kxy(x, y)), tag = `data-sk="${esc(key)}"${sid != null ? ` data-sys="${sid}"` : ''} transform="translate(${x} ${y})"`, hot = L.hot ? ' hot' : '';
        if (form === 'strip') {
          g.forEach((o, i) => place(o, geo.pos[i], 1));
          const P = geo.plate, tip = 0;
          plates.push(`<g class="mk skp${hot}" ${tag}><g class="sc"><rect x="${P.l}" y="${P.t}" width="${P.r - P.l}" height="${P.b - P.t}" rx="3"/><path d="M${tip - 4} ${P.b - .5}L${tip} ${P.b + 4}L${tip + 4} ${P.b - .5}"/></g></g>`);
          stackTop.set(key, P.t);
        } else if (form === 'lead') {
          L.el.classList.add('sk-lead'); rest.forEach(o => o.el.classList.add('sk-gone'));
          if (geo.pips) {
            pips.push(`<g class="mk skd${hot}" ${tag}><g class="sc">${rest.map((o, i) => `<circle cx="${geo.pips[i].x.toFixed(1)}" cy="${geo.pips[i].y.toFixed(1)}" r="3.3" style="fill:${tint(o.el)}"/>`).join('')}</g></g>`);
            stackBot.set(key, geo.pips[0].y + 4.5);
          }
        } else {
          L.el.classList.add(form === 'dot' ? 'sk-dot' : 'sk-gone');
          if (form === 'dot') place(L, geo.c, DOT);
          rest.forEach(o => o.el.classList.add('sk-gone'));
        }
      }
      G('plate').innerHTML = plates.join(''); G('pips').innerHTML = pips.join('');
    }
    /* pointing at a system whose marks are folded away: all of them, full size, side by side on a plate above it */
    let fanAt = null;
    function fanKey(e) {
      const t = e.target; if (!t || !t.closest) return null;
      if (t.closest('.l-fan')) return fanAt;
      const tg = t.closest('[data-sk]'); if (tg) return tg.dataset.sk;
      const m = t.closest('.mk.sk'); if (m) return m.getAttribute('transform');
      const u = toRoot(e.clientX, e.clientY);
      let best = null, bd = 11 / (k * px());
      for (const [key, G0] of groups) { if (G0.g.length < 2 || G0.form === 'strip') continue; const p = G0.g[0].p, dd = Math.hypot(p[0] - u.x, p[1] - u.y); if (dd < bd) { bd = dd; best = key; } }
      return best;
    }
    function fan(key) {
      if (key === fanAt) return;
      fanAt = null; G('fan').innerHTML = '';
      const G0 = key && groups.get(key);
      if (!G0 || G0.g.length < 2 || G0.form === 'strip') return;
      fanAt = key;
      const g = G0.g, [x, y] = g[0].p, lb = bx(g[0].b), top = G0.form === 'lead' ? Math.min(lb.t, -4) : -4;
      const h = Math.max(...g.map(o => Math.min(24, o.b.height))), cy = top - 10 - h / 2, pos = row(g, 0, cy);
      const w = g.reduce((a, o) => a + Math.min(24, o.b.width), 0) + 3 * (g.length - 1) + 10;
      G('fan').innerHTML = `<g class="mk skp fan" transform="translate(${x} ${y})"><g class="sc"><rect x="${-w / 2}" y="${cy - h / 2 - 5}" width="${w}" height="${h + 10}" rx="3"/><path d="M-4 ${cy + h / 2 + 4.5}L0 ${cy + h / 2 + 9}L4 ${cy + h / 2 + 4.5}"/></g></g>`;
      g.forEach((o, i) => {
        const c = o.el.cloneNode(true), m = centreOn(o, pos[i], 1);
        c.classList.remove('sk', 'sk-lead', 'sk-dot', 'sk-gone'); c.style.removeProperty('--ms');
        c.style.setProperty('--ox', m.x.toFixed(1) + 'px'); c.style.setProperty('--oy', m.y.toFixed(1) + 'px');
        G('fan').appendChild(c);
      });
    }
    /* pointing at a wormhole end: its way through, both ends ringed */
    let hotPair = -1;
    function whot(i) {
      if (i === hotPair) return;
      hotPair = i;
      const w = d.wormPairs[i];
      G('whot').innerHTML = !w ? '' : `<path class="wh-hc" d="${bow(w.a, w.b)}"/><path class="wh-h" d="${bow(w.a, w.b)}"/>` + [w.a, w.b].map(s => at(s, '<circle class="wh-hr" r="10"/>')).join('');
    }
    function hotMarks() {
      const on = new Set([...G('pin').children, ...G('labels').children, ...G('sel').children].map(g => g.getAttribute('transform')));
      const S = sel || {};
      svg.querySelectorAll('.l-over .mk').forEach(el => el.classList.toggle('hot', on.has(el.getAttribute('transform'))
        || (S.warIdx != null && el.dataset.war === String(S.warIdx)) || (S.planIdx != null && el.dataset.plan === String(S.planIdx)) || (S.pactIdx != null && el.dataset.pact === String(S.pactIdx))));
    }
    /* where the marks are on screen right now, for the names that must keep clear of them */
    let placedMarks = [], ringBoxes = [];
    function markBoxes() {
      const V = viewRect(), inV = r => r.width && r.right > V.l - 30 && r.left < V.r + 30 && r.bottom > V.t - 30 && r.top < V.b + 30;
      placedMarks = [...svg.querySelectorAll(BADGES)].filter(el => !el.matches(RINGS) && !el.classList.contains('sk-gone')).map(el => el.querySelector(':scope > .sc').getBoundingClientRect())
        .concat([...G('plate').children, ...G('pips').children].map(g => g.getBoundingClientRect())).filter(inV);
      ringBoxes = [...svg.querySelectorAll(RINGS)].map(el => ({t: el.getAttribute('transform'), r: (el.querySelector('.sc') || el).getBoundingClientRect()})).filter(o => inV(o.r));
    }
    /* ---------- system names of the pick: below the star, else above, right or left; never over another name or a mark */
    function placeLabels() {
      const V = viewRect(), kept = [];
      const L = [...G('labels').children].map(g => {
        const t = g.querySelector('text'); t.setAttribute('x', 0); t.setAttribute('y', 17); t.removeAttribute('text-anchor'); t.style.textAnchor = ''; g.classList.remove('hid');
        const p = sysOf(g), [sx, sy] = toScreen(p[0], p[1], k, tx, ty), bb = t.getBBox();
        return {g, t, sx, sy, w: bb.width, h: bb.height, pr: t.classList.contains('pinl') ? 0 : t.classList.contains('mine') ? 1 : 2};
      }).filter(o => o.sx > V.l - 60 && o.sx < V.r + 60 && o.sy > V.t - 30 && o.sy < V.b + 30).sort((a, b) => a.pr - b.pr);
      const RR = {pinm: 16, take: 8, mega: 8, resb: 12, capm: 4};
      const ring = new Map();
      for (const el of svg.querySelectorAll(RINGS)) { const c = [...el.classList].find(x => RR[x]); if (c) { const t = el.getAttribute('transform'); ring.set(t, Math.max(ring.get(t) || 0, RR[c])); } }
      const many = L.filter(o => o.pr === 0).length > 6;
      for (const o of L) {
        const tr = o.g.getAttribute('transform'), rr = ring.get(tr) || 0;
        // clear of a strip above the star, or of the pips below it
        const top = stackTop.get(tr), bot = stackBot.get(tr);
        const hiAbove = top != null ? top - 4 : -Math.max(13, rr + 5), lo = Math.max(17, rr + 12, bot != null ? bot + 11 : 0), sd = Math.max(13, rr + 4);
        const C = [[0, lo, 'middle'], [0, hiAbove, 'middle'], [sd, 4, 'start'], [-sd, 4, 'end']].map(([x, y, a]) => {
          const l = a === 'middle' ? o.sx + x - o.w / 2 : a === 'start' ? o.sx + x : o.sx + x - o.w, top = o.sy + y - o.h * .78;
          return {x, y, a, r: {left: l, right: l + o.w, top, bottom: top + o.h}};
        });
        const inV = c => c.r.left >= V.l && c.r.right <= V.r && c.r.top >= V.t && c.r.bottom <= V.b;
        const score = c => kept.filter(K => hit(c.r, K, 2)).length * 10 + placedMarks.filter(M => ovl(c.r, M) > 4).length
          + ringBoxes.filter(R => R.t !== tr && ovl(c.r, R.r) > 12).length + (inV(c) ? 0 : 5);
        let best = C.find(c => score(c) === 0);
        if (!best && o.pr === 0 && !many) best = C.slice().sort((a, b) => score(a) - score(b))[0];
        if (!best) { o.g.classList.add('hid'); continue; }
        o.t.setAttribute('x', best.x); o.t.setAttribute('y', best.y); o.t.style.textAnchor = best.a === 'middle' ? '' : best.a;
        kept.push(best.r);
      }
    }
    let rl = 0, rlDraw = false;
    function relayout(fromDraw) {
      rlDraw = rlDraw || fromDraw;
      clearTimeout(rl);
      rl = setTimeout(() => {
        const full = rlDraw; rlDraw = false;
        if (full) hotMarks();
        // the icon layout is worked out once for each zoom step, not every time the map moves
        const sig = tierOf(k) + '|' + px().toFixed(4);
        if (full || sig !== stackSig) { stackSig = sig; stackMarks(); }
        markBoxes(); placeLabels(); names(full); declutter(); key();
      }, fromDraw ? 0 : 70);
    }
    let dc = 0;
    /* empire names, most important first: each takes the first spot near its middle that covers no other name and no mark;
       failing that, the first that covers no other name; failing that it is hidden (hovering still names it). */
    const SM = .74, shrink = (r, f) => { const cx = (r.left + r.right) / 2, cy = (r.top + r.bottom) / 2, w = (r.right - r.left) * f / 2, h = (r.bottom - r.top) * f / 2; return {left: cx - w, right: cx + w, top: cy - h, bottom: cy + h}; };
    /* ---------- bloc name plates: each takes the nearest spot to its anchor that covers no name, no other plate and no mark;
       failing that the nearest that covers no name. Moved more than a little, a thin line leads back to the anchor. */
    /* ---------- bloc name plates. First choice: over one of the bloc's own systems (nearest its middle first), covering no
       name, no other plate and no mark. Then: near the middle with a thin line back, covering no name and as few marks as
       possible. A plate that fits nowhere waits for more room. */
    const NUDGE = [[0, 0], [0, -14], [0, 14], [-24, 0], [24, 0]];
    const PLATE_OFF = [];
    for (const r of [30, 50, 74, 100, 130]) for (const [x, y] of [[0, -1], [0, 1], [-1.6, 0], [1.6, 0], [-1.3, -1], [1.3, -1], [-1.3, 1], [1.3, 1]]) PLATE_OFF.push([x * r, y * r]);
    function sizePlates() {
      for (const g of G('blab').children) {
        const n = g.querySelector('.bpn'), sb = g.querySelector('.bps');
        n.setAttribute('y', -2); sb.setAttribute('y', 10);
        const w = Math.max(n.getBBox().width, sb.getBBox().width) + 24;
        if (!w || w < 25) return false;
        n.setAttribute('x', -w / 2 + 14); sb.setAttribute('x', -w / 2 + 14);
        for (const [c, ww] of [['.bpf', w], ['.bpc', 6]]) { const r = g.querySelector(c); r.setAttribute('x', -w / 2); r.setAttribute('y', -14); r.setAttribute('width', ww); r.setAttribute('height', 29); }
        g._w = w; g._h = 29;
      }
      return true;
    }
    function placePlates(kept, marks, V) {
      const P = [...G('blab').children];
      if (!blocsOn || !P.length) return;
      if (!G('blab')._sized) G('blab')._sized = sizePlates();
      if (!G('blab')._sized) return;
      const room = r => r.left >= V.l + 4 && r.right <= V.r - 4 && r.top >= V.t + 4 && r.bottom <= V.b - 4;
      const placed = [];
      // the biggest blocs choose first
      const order = P.map(g => ({g, b: BL[+g.dataset.b]})).sort((a, c) => c.b.members.length - a.b.members.length || c.b.power - a.b.power);
      for (const {g, b} of order) {
        g.classList.remove('hid'); g.style.removeProperty('--ox'); g.style.removeProperty('--oy');
        const C = blCand.get(b.n) || [], [sx, sy] = toScreen(C[0][0], C[0][1], k, tx, ty);
        const box = ([dx, dy]) => ({left: sx + dx - g._w / 2, right: sx + dx + g._w / 2, top: sy + dy - 14, bottom: sy + dy - 14 + g._h});
        const named = r => kept.some(K => hit(r, K, 3)) || placed.some(K => hit(r, K, 4));
        const marked = r => marks.reduce((a, M) => a + ovl(r, M), 0);
        let o = null, far = false;
        // over its own systems, those in view, up to 40 of them
        let tried = 0;
        for (const [x, y] of C) {
          const [px2, py2] = toScreen(x, y, k, tx, ty);
          if (px2 < V.l || px2 > V.r || py2 < V.t || py2 > V.b) continue;
          if (++tried > 40) break;
          o = NUDGE.map(([nx, ny]) => [px2 - sx + nx, py2 - sy + ny]).find(q => { const r = box(q); return room(r) && !named(r) && !marked(r); });
          if (o) break;
        }
        if (!o) {
          far = true;
          o = PLATE_OFF.filter(q => { const r = box(q); return room(r) && !named(r); }).sort((a, c) => marked(box(a)) - marked(box(c)))[0];
        }
        if (!o) { g.classList.add('hid'); continue; }
        if (o[0]) g.style.setProperty('--ox', o[0].toFixed(1) + 'px');
        if (o[1]) g.style.setProperty('--oy', o[1].toFixed(1) + 'px');
        // the lead line: from the bloc's middle system to the plate's nearest edge, in the plate's own (moved) frame
        const ax = -o[0], ay = -o[1];
        const ex = Math.max(-g._w / 2, Math.min(g._w / 2, ax)), ey = Math.max(-14, Math.min(-14 + g._h, ay));
        g.querySelector('.bll').setAttribute('d', far ? `M${ax.toFixed(1)} ${ay.toFixed(1)}L${ex.toFixed(1)} ${ey.toFixed(1)}` : '');
        const dot = g.querySelector('.bld'); dot.setAttribute('cx', ax.toFixed(1)); dot.setAttribute('cy', ay.toFixed(1)); dot.style.display = far ? '' : 'none';
        placed.push(box(o));
      }
    }
    function declutter() {
      cancelAnimationFrame(dc);
      dc = requestAnimationFrame(() => {
        const els = [...G('elabel').children];
        // measured at full size every time: a name shrunk last time must not start out small
        els.forEach(g => { g.classList.remove('hid', 'sm'); g.style.removeProperty('--oy'); });
        const V = viewRect();
        const vis = els.filter(g => getComputedStyle(g).opacity !== '0').map(g => {
          const lv = [...g.classList].find(c => c.startsWith('lv-')).slice(3);
          return {g, pr: (g.classList.contains('hot') ? -.5 : 0) + (PR[lv] == null ? 3 : PR[lv]), n: +g.dataset.n, r: g.getBoundingClientRect()};
        }).filter(L => L.r.right > V.l && L.r.left < V.r && L.r.bottom > V.t && L.r.top < V.b).sort((a, b) => a.pr - b.pr || b.n - a.n);
        const kept = [...G('labels').querySelectorAll('.mk:not(.hid) text'), ...G('names').querySelectorAll('text')].map(g => g.getBoundingClientRect()).filter(r => r.width);
        const marks = placedMarks.filter(r => r.right > V.l && r.left < V.r);
        const rings = ringBoxes.map(o => o.r).filter(r => r.right > V.l && r.left < V.r);
        const OFF = [0, -15, 15, -28, 28, -40, 40];
        for (const L of vis) {
          const push = L.r.top < V.t + 2 ? V.t + 2 - L.r.top : L.r.bottom > V.b - 2 ? V.b - 2 - L.r.bottom : 0;
          const at = dy => ({left: L.r.left, right: L.r.right, top: L.r.top + dy + push, bottom: L.r.bottom + dy + push});
          const free = (r, withRings) => !kept.some(K => hit(r, K, 3)) && !marks.some(M => hit(r, M, -1)) && (!withRings || !rings.some(R => ovl(r, R) > .3 * area(R)));
          /* full size clear of icons and rings, then clear of icons, then smaller; only yours and the threats may sit on icons, the rest step out of the way */
          const atS = o => shrink(at(o), SM);
          let dy = OFF.find(o => free(at(o), true)), sm = false;
          if (dy == null) dy = OFF.find(o => free(at(o), false));
          if (dy == null) { dy = OFF.find(o => free(atS(o), false)); sm = dy != null; }
          if (dy == null && L.pr <= 1.5) {
            const cost = o => kept.some(K => hit(atS(o), K, 3)) ? 1e9 : marks.reduce((a, M) => a + ovl(atS(o), M), 0);
            const best = OFF.map(o => [o, cost(o)]).sort((a, b) => a[1] - b[1])[0];
            if (best[1] < 1e9) { dy = best[0]; sm = true; }
          }
          L.g.classList.toggle('sm', sm);
          if (dy == null) { L.g.classList.add('hid'); continue; }
          if (dy + push) L.g.style.setProperty('--oy', (dy + push) + 'px');
          kept.push(sm ? atS(dy) : at(dy));
        }
        placePlates(kept, marks, V);
      });
    }
    /* ---------- every system name, when the switch is on. Each name gets one fixed spot, at the zoom step where it first fits
       clear of the marks, the empire names and the names already placed: your colonies and capital first, then other
       capitals, other colonies, the rest of your space, other claimed space, unclaimed. It fades in and grows as you zoom
       towards that step, so names never jump while you move the map. Bigger names for the more important systems. */
    const NSIZE = [1.22, 1.16, 1.05, 1, .95, .9], NFROM = [0, 0, 2, 3, 3, 4];
    let nfacts = null, namesSig = '';
    const nmeasure = new Map();
    function nameFacts() {
      if (nfacts) return nfacts;
      const caps = new Set(Object.values(d.capital || {}).map(Number)), pop = new Map(), pri = new Map();
      for (const s of d.systems) { const x = d.sxBy.get(s.id), n = ((x && x.pl) || []).reduce((a, q) => a + (q.pop || 0), 0); if (n) pop.set(s.id, n); }
      for (const s of d.systems) {
        const own = X.isMe(s.o), col = pop.has(s.id) || d.colSet.has(s.id);
        pri.set(s.id, own && (col || caps.has(s.id)) ? 0 : caps.has(s.id) ? 1 : col ? 2 : own ? 3 : s.o != null ? 4 : 5);
      }
      const cmp = (a, b) => pri.get(a.id) - pri.get(b.id) || (pop.get(b.id) || 0) - (pop.get(a.id) || 0) || b.l.length - a.l.length || a.id - b.id;
      return (nfacts = {pri, cmp});
    }
    /* boxes in map units, bucketed so a thousand names place quickly */
    class Grid {
      constructor(c) { this.c = c; this.m = new Map(); }
      cells(b, f) { const c = this.c; for (let i = Math.floor(b.l / c); i <= Math.floor(b.r / c); i++) for (let j = Math.floor(b.t / c); j <= Math.floor(b.b / c); j++) f(i + ',' + j); }
      add(b) { this.cells(b, kk => { const a = this.m.get(kk); if (a) a.push(b); else this.m.set(kk, [b]); }); }
      hits(b, skip) { let h = false; this.cells(b, kk => { if (h) return; const a = this.m.get(kk); if (a) for (const o of a) if (o.id !== skip && o.l < b.r && o.r > b.l && o.t < b.b && o.b > b.t) { h = true; return; } }); return h; }
    }
    function textWidth(name, p) {
      const key = p + '|' + name;
      if (nmeasure.has(key)) return nmeasure.get(key);
      let t = G('meas').querySelector('text');
      if (!t) { G('meas').innerHTML = '<g class="mk"><g class="sc"><text></text></g></g>'; t = G('meas').querySelector('text'); }
      t.setAttribute('class', 'lb nm p' + p); t.setAttribute('style', '--z:' + NSIZE[p]); t.textContent = name;
      const w = t.getComputedTextLength(); nmeasure.set(key, w); return w;
    }
    /* what a name must keep clear of at zoom step t: marked stars, from step 2 every star, and the empire names where they start */
    function obstacles(t, marked) {
      const u = 1 / (TIERS[t] * px()), g = new Grid(12);
      for (const s of d.systems) {
        const mk = marked.has(kxy(s.x, s.y)); if (!mk && t < 2) continue;
        const r = (mk ? 10 : 2.2) * u; g.add({l: s.x - r, r: s.x + r, t: s.y - (mk ? 12 : 2.2) * u, b: s.y + r, id: s.id});
      }
      for (const el of G('elabel').children) {
        const p = sysOf(el), tx = el.querySelectorAll('text'), w = tx[0] ? tx[0].getComputedTextLength() : 0; if (!p || !w) continue;
        g.add({l: p[0] - (w / 2 + 3) * u, r: p[0] + (w / 2 + 3) * u, t: p[1] - 13 * u, b: p[1] + (tx.length > 1 ? 15 : 5) * u});
      }
      return g;
    }
    /* below the star, else above, right or left, with a little room around it */
    function tryPlace(s, p, u, obs, placed, marked) {
      const w = textWidth(s.n, p), h = 7 * NSIZE[p], mk = marked.has(kxy(s.x, s.y));
      const below = (mk ? 12 : 3.5) + h, above = mk ? -14 : -4.5, side = mk ? 11 : 5;
      for (const [dx, dy, a] of [[0, below, 'middle'], [0, above, 'middle'], [side, h * .45, 'start'], [-side, h * .45, 'end']]) {
        const left = a === 'middle' ? dx - w / 2 : a === 'start' ? dx : dx - w, gp = 3;
        const B = {l: s.x + (left - gp) * u, r: s.x + (left + w + gp) * u, t: s.y + (dy - h - gp) * u, b: s.y + (dy + gp) * u, id: s.id};
        if (obs.hits(B, s.id) || placed.hits(B, s.id)) continue;
        placed.add(B); return {dx, dy, a};
      }
      return null;
    }
    function placeNames() {
      const F = nameFacts(), marked = new Set(), obs = [];
      for (const el of svg.querySelectorAll('.l-over .mk, .l-forts .mk')) { const p = sysOf(el); if (p) marked.add(kxy(p[0], p[1])); }
      // a system the pick already names is left to the pick
      const named = new Set([...G('labels').children].map(el => { const p = sysOf(el); return p ? kxy(p[0], p[1]) : ''; }));
      const placed = new Grid(12), out = TIERS.map(() => []);
      for (const s of d.systems.filter(x => !named.has(kxy(x.x, x.y))).sort(F.cmp)) {
        const p = F.pri.get(s.id);
        for (let t = NFROM[p]; t < TIERS.length; t++) {
          const r = tryPlace(s, p, 1 / (TIERS[t] * px()), obs[t] || (obs[t] = obstacles(t, marked)), placed, marked);
          if (!r) continue;
          out[t].push(`<g class="mk pnm" data-sys="${s.id}" transform="translate(${s.x} ${s.y})"><g class="sc"><g class="ats"><text class="lb nm p${p}${X.isMe(s.o) ? ' mine' : ''}" x="${r.dx.toFixed(1)}" y="${r.dy.toFixed(1)}" style="--z:${NSIZE[p]};text-anchor:${r.a}">${esc(s.n)}</text></g></g></g>`);
          break;
        }
      }
      G('names').innerHTML = out.map((a, t) => `<g class="at" data-t="${t}">${a.join('')}</g>`).join('');
    }
    /* each zoom step's names fade in from 70% of its zoom and grow with it, up to 15% bigger */
    function atlasZoom() {
      for (const g of G('names').children) {
        const r = k / TIERS[+g.dataset.t], op = Math.max(0, Math.min(1, (r - .7) / .22));
        g.style.setProperty('--ts', Math.min(r, 1.15).toFixed(3)); g.style.opacity = op.toFixed(2); g.style.display = op ? '' : 'none';
      }
    }
    function names(force) {
      if (!namesOn) { if (G('names').childElementCount) G('names').innerHTML = ''; namesSig = ''; return; }
      const sig = layer + '|' + px().toFixed(4);
      if (force || sig !== namesSig) { namesSig = sig; placeNames(); }
      atlasZoom();
    }
    /* the name of the system you point at, when the map already shows it: darkened. Returns whether it is shown. */
    function nameOn(id) {
      G('names').querySelectorAll('.pnm.on').forEach(x => x.classList.remove('on'));
      if (id == null || !namesOn) return false;
      const el = G('names').querySelector(`.pnm[data-sys="${id}"]`), at2 = el && el.parentNode;
      if (!el || at2.style.display === 'none' || +(at2.style.opacity || 1) < .5) return false;
      el.classList.add('on'); return true;
    }
    function toUser(x, y) { const p = svg.createSVGPoint(); p.x = x; p.y = y; return p.matrixTransform(svg.getScreenCTM().inverse()); }
    function toRoot(x, y) { const p = svg.createSVGPoint(); p.x = x; p.y = y; return p.matrixTransform(root.getScreenCTM().inverse()); }
    function zoomAt(f, x, y) { const u = toUser(x, y), nk = Math.max(.9, Math.min(14, k * f)); tx = u.x - (u.x - tx) * nk / k; ty = u.y - (u.y - ty) * nk / k; k = nk; apply(); }
    let anim = 0;
    function animateTo(nk, ntx, nty) {
      cancelAnimationFrame(anim);
      const k0 = k, x0 = tx, y0 = ty, t0 = performance.now(), T = matchMedia('(prefers-reduced-motion: reduce)').matches ? 1 : 420;
      const f = t => { const p = Math.max(0, Math.min(1, (t - t0) / T)), e = 1 - Math.pow(1 - p, 3); k = k0 + (nk - k0) * e; tx = x0 + (ntx - x0) * e; ty = y0 + (nty - y0) * e; apply(); if (p < 1) anim = requestAnimationFrame(f); };
      anim = requestAnimationFrame(f);
    }
    /* the part of the map you can actually see: minus the drawer, the key and anything else laid over it */
    function viewRect() {
      const r = svg.getBoundingClientRect(), ins = Object.assign({l: 0, r: 0, t: 0, b: 0}, opts.inset ? opts.inset() : {});
      return {l: r.left + ins.l, t: r.top + ins.t, r: r.right - ins.r, b: r.bottom - ins.b, R: r};
    }
    const toScreen = (x, y, kk, ttx, tty) => { const V = svg.getBoundingClientRect(), sc = px(); return [V.left + (V.width - VB[2] * sc) / 2 + ((x * kk + ttx) - VB[0]) * sc, V.top + (V.height - VB[3] * sc) / 2 + ((y * kk + tty) - VB[1]) * sc]; };
    /* frame the systems in the visible part of the map. Padding is in screen pixels, so it does not grow as you zoom.
       One system: a close-up, but never further out than you already are when it is already in view. */
    function fit(ids, o) {
      o = o || {};
      if (!ids || !ids.length) return animateTo(1, 0, 0);
      const pts = ids.map(i => d.sys.get(i)).filter(Boolean); if (!pts.length) return;
      const x0 = Math.min(...pts.map(p => p.x)), x1 = Math.max(...pts.map(p => p.x)), y0 = Math.min(...pts.map(p => p.y)), y1 = Math.max(...pts.map(p => p.y));
      const V = viewRect(), sc = px(), P = o.pad == null ? 56 : o.pad, one = pts.length === 1 || o.single;
      const W = Math.max(120, V.r - V.l - 2 * P), Hh = Math.max(90, V.b - V.t - 2 * P);
      const MIN = one ? 0 : (o.min || 30), bw = Math.max(x1 - x0, MIN, 1), bh = Math.max(y1 - y0, MIN, 1);
      let nk = Math.max(1, Math.min(one ? (o.close || 3.4) : (o.max || 5), W / (bw * sc), Hh / (bh * sc)));
      const mx = (x0 + x1) / 2, my = (y0 + y1) / 2, cxs = (V.l + V.r) / 2, cys = (V.t + V.b) / 2;
      if (one && k >= nk) {
        // already closer than the close-up: keep the zoom, and only move if the system is near an edge or hidden
        const [sx, sy] = toScreen(mx, my, k, tx, ty), m = 70;
        if (sx > V.l + m && sx < V.r - m && sy > V.t + m && sy < V.b - m) return;
        nk = k;
      }
      const R = V.R, ox = R.left + (R.width - VB[2] * sc) / 2, oy = R.top + (R.height - VB[3] * sc) / 2;
      animateTo(nk, (cxs - ox) / sc + VB[0] - mx * nk, (cys - oy) / sc + VB[1] - my * nk);
    }
    const mine = d.mine;
    svg.addEventListener('wheel', e => { e.preventDefault(); zoomAt(Math.exp(-e.deltaY * .0016), e.clientX, e.clientY); }, {passive: false});
    let drag = null, moved = false;
    svg.addEventListener('pointerdown', e => { if (e.button !== 0) return; drag = {x: e.clientX, y: e.clientY, tx, ty}; moved = false; svg.setPointerCapture(e.pointerId); });
    svg.addEventListener('pointermove', e => {
      if (drag) { const dx = e.clientX - drag.x, dy = e.clientY - drag.y; if (Math.abs(dx) + Math.abs(dy) > 3) { if (!moved) fan(null); moved = true; } if (moved) { const s = 1 / px(); tx = drag.tx + dx * s; ty = drag.ty + dy * s; apply(); host.classList.add('panning'); } return; }
      hover(e);
    });
    svg.addEventListener('pointerup', e => { const was = drag; drag = null; host.classList.remove('panning'); if (was && !moved) click(e); });
    svg.addEventListener('pointerleave', () => { tip.classList.remove('on'); G('hov').innerHTML = ''; nameOn(null); fan(null); whot(-1); last = ''; spotBloc(null); });
    host.querySelector('.g-zoom').addEventListener('click', e => {
      const b = e.target.closest('button'); if (!b) return; const r = svg.getBoundingClientRect();
      if (b.dataset.z === 'home') return fit(null);
      if (b.dataset.z === 'me') return fit(mine, {pad: 40});
      if (b.dataset.z === 'names') return ctl.names(!namesOn);
      zoomAt(b.dataset.z === 'in' ? 1.5 : 1 / 1.5, r.left + r.width / 2, r.top + r.height / 2);
    });
    /* what is under the pointer: a marker, else the nearest star within a few pixels, else an empire */
    function nearestStar(e) {
      const u = toRoot(e.clientX, e.clientY), lim = 11 / (k * px());
      let best = null, bd = lim;
      for (const s of d.systems) { const dd = Math.hypot(s.x - u.x, s.y - u.y); if (dd < bd) { bd = dd; best = s; } }
      return best;
    }
    function target(e) {
      const t = document.elementFromPoint(e.clientX, e.clientY); if (!t || !svg.contains(t)) return null;
      const sp = t.closest('[data-spot]'); if (sp) return {kind: 'spot', spot: sp.dataset.spot, sys: +sp.dataset.sys, label: sp.dataset.label};
      const mg = t.closest('[data-mega]'); if (mg) return {kind: 'mega', id: +mg.dataset.mega, sys: +mg.dataset.sys};
      const sc = t.closest('[data-sci]'); if (sc) return {kind: 'sci', id: sc.dataset.sci, sys: +sc.dataset.sys};
      const cr = t.closest('[data-cre]'); if (cr) return {kind: 'cre', id: cr.dataset.cre, sys: +cr.dataset.sys};
      const ga = t.closest('[data-gate]'); if (ga) return Object.assign({kind: 'gate', gate: ga.dataset.gate, sys: +ga.dataset.sys}, ga.dataset.pair != null ? {pair: +ga.dataset.pair} : {});
      const fp = t.closest('[data-fp]'); if (fp) return {kind: 'fp', sys: +fp.dataset.fp};
      const f = t.closest('[data-fort]'); if (f) return {kind: 'fort', sys: +f.dataset.fort};
      const wr = t.closest('[data-war]'); if (wr) return {kind: 'war', idx: +wr.dataset.war};
      const pn = t.closest('[data-plan]'); if (pn) return {kind: 'plan', idx: +pn.dataset.plan};
      const pc = t.closest('[data-pact]'); if (pc) return {kind: 'pact', idx: +pc.dataset.pact};
      const sy = t.closest('[data-sys]'); if (sy) return {kind: 'sys', sys: +sy.dataset.sys};
      const st = nearestStar(e); if (st) return {kind: 'sys', sys: st.id};
      const em = t.closest('[data-e]'); if (em) return {kind: 'empire', id: em.dataset.e};
      return null;
    }
    let last = '';
    function hover(e) {
      const t = target(e); svg.classList.toggle('pt', !!t);
      if (blocsOn) spotBloc(empAt(t));
      fan(fanKey(e)); whot(t && t.pair != null ? t.pair : -1);
      if (!t) { tip.classList.remove('on'); G('hov').innerHTML = ''; nameOn(null); last = ''; return; }
      const kk = JSON.stringify(t);
      if (kk !== last) {
        tip.innerHTML = tipHtml(t); last = kk;
        // a name the map already shows is darkened instead of written again
        const shown = t.sys != null && nameOn(t.sys);
        G('hov').innerHTML = t.sys != null ? at(t.sys, `<circle class="hr" r="7"/>`) + (shown || G('labels').querySelector(`[transform="translate(${d.sys.get(t.sys).x} ${d.sys.get(t.sys).y})"]`) ? '' : nameAt(t.sys, 'hn' + (X.isMe(d.sys.get(t.sys).o) ? ' mine' : ''))) : '';
        subs.hover.forEach(f => f(t));
      }
      const r = host.getBoundingClientRect(); let x = e.clientX - r.left + 16, y = e.clientY - r.top + 14;
      tip.classList.add('on');
      if (x + tip.offsetWidth > r.width - 8) x = e.clientX - r.left - tip.offsetWidth - 12;
      if (y + tip.offsetHeight > r.height - 8) y = e.clientY - r.top - tip.offsetHeight - 10;
      tip.style.transform = `translate(${x}px,${y}px)`;
    }
    let blSpot = null;
    const empAt = t => !t ? null : t.kind === 'empire' ? String(t.id) : t.sys != null && d.sys.get(t.sys) && d.sys.get(t.sys).o != null ? String(d.sys.get(t.sys).o) : null;
    function spotBloc(id) {
      if (id == null || !blocsOn) {
        if (blSpot != null) { svg.classList.remove('bl-spot'); svg.querySelectorAll('.bl-hl').forEach(g => g.classList.remove('bl-hl')); }
        blSpot = null; return;
      }
      if (id === blSpot) return;
      blSpot = id;
      const D = (d.pol.defends || {})[id], lit = new Set(D ? D.side.map(j => j.id) : [id]), b = blOf.get(id);
      svg.classList.add('bl-spot');
      svg.querySelectorAll('.l-terr .emp').forEach(g => g.classList.toggle('bl-hl', lit.has(g.dataset.e)));
      svg.querySelectorAll('.blg, .blp').forEach(g => g.classList.toggle('bl-hl', !!b && +g.dataset.b === b.n));
    }
    /* with Blocs on, the tooltip ends with one line on what the lit empires are: War check in short.
       The full list, with why each joins, is War check in Empires. */
    function blocLine(id) {
      const D = id != null && (d.pol.defends || {})[id];
      if (!D) return '';
      const n = D.side.length - 1, known = X.mode() === 'intel' ? ' known' : '';
      let h;
      if (id === X.ME) h = n > 0 ? `${n}${known} bound to defend you` : 'Nobody is bound to defend you';
      else {
        const nm = esc(shortName(X.empName(id)));
        const vs = D.w ? X.pwTag(D.w) : `<em>${esc(X.k(D.power))}</em>${D.ally != null ? ` vs your <em>${esc(X.k(D.ally))}</em>` : ''}`;
        h = `${n > 0 ? `${nm} + ${n}${known} would fight` : `${nm} fights alone${known ? ' as far as you know' : ''}`} · ${vs}`;
      }
      return `<span class="g-tbl">${X.sw(id)}<span>${h}</span></span>${D.blocked.length ? `<span class="g-tbx">Can\u2019t declare now: ${esc(D.blocked.join(' · '))}</span>` : ''}`;
    }
    // the bloc line goes above the click hint, which stays the last line
    const tipHtml = t => {
      if (t.kind === 'sci') return X.sci.tip(t.id);
      const h = tipBase(t), l = blocsOn ? blocLine(empAt(t)) : '';
      if (!l) return h;
      const i = h.lastIndexOf('<small class="g-cl">');
      return i < 0 ? h + l : h.slice(0, i) + l + h.slice(i);
    };
    function tipBase(t) {
      if (t.kind === 'empire') {
        if (X.isMe(t.id)) return `<b>${esc(d.you.name)}</b><span>You · fleet ${X.k(d.you.power)}</span>`;
        const b = d.boardBy.get(t.id), em = d.empires[t.id] || {};
        const known = em.met === false ? `<span class="g-et">${d.fog && d.fog.view === 'off' ? 'Hidden by your display setting' : 'Not met'}${em.pw ? ' · fleet unknown' : ''}</span>` : em.intel != null ? `<span class="g-et">Intel ${em.intel}${em.pw ? ' · fleet ' + esc(em.pw.toLowerCase()) : ''}</span>` : '';
        return `<b>${esc(em.name || 'Unknown')}</b>${em.etype ? `<span class="g-et">${esc(em.etype)}</span>` : ''}${known}${b ? X.chip(b.level) + `<span>${esc(b.why)}</span>` : '<span>No contact</span>'}${d.fileBy.has(String(t.id)) ? '<small class="g-cl">Click to open their record</small>' : ''}`;
      }
      const side = xs => xs.map(x => `<span class="g-ts">${X.sw(x.id || x)}${esc(X.shortName(X.empName(x.id || x)))}${x.w ? X.pwTag(x.w) : x.power != null ? `<em>${X.k(x.power)}</em>` : ''}</span>`).join('');
      if (t.kind === 'war') { const w = d.pol.wars[t.idx]; return `<b>War ${t.idx + 1} · ${esc(w.name)}</b><span>${esc(w.goal)} · since ${esc(w.since)}</span><div class="g-tw"><div class="a"><small>Attacking</small>${side(w.a)}</div><div class="d"><small>Defending</small>${side(w.d)}</div></div><small class="g-cl">Click to see both sides</small>`; }
      if (t.kind === 'plan') { const p = X.pol.plans[t.idx]; return `<b>War planned · ${esc(p.date)}</b><span>${esc(X.empName(p.a))} is getting ready to attack ${esc(X.empName(p.b))}</span><div class="g-tw"><div class="a"><small>Would attack</small>${side(p.sa)}</div><div class="d"><small>Would defend</small>${side(p.sd)}</div></div><small class="g-cl">Click to see both sides</small>`; }
      if (t.kind === 'pact') { const p = X.pol.pacts[t.idx]; return `<b>Defence pact</b><span>${esc(X.empName(p.a))} and ${esc(X.empName(p.b))} defend each other</span>`; }
      const s = d.sys.get(t.sys), x = d.sxBy.get(t.sys) || {}, mk = d.makes.get(t.sys) || {};
      let sub = '';
      if (t.kind === 'spot') sub = esc(t.label || SPOT_NAME[t.spot] || t.spot);
      else if (t.kind === 'mega') { const m = d.megaById.get(t.id); sub = `${esc(m.name)} · ${esc(X.empName(m.o))}${m.net != null ? ` · ${X.sg(m.net)} a month` : ''}`; }
      else if (t.kind === 'cre') { const c = d.creBy.get(t.id), p = c.fleets.filter(f => f.sys === t.sys).reduce((a, f) => a + f.power, 0); sub = `${esc(c.name)} · ${X.k(p)} · ${c.hostile ? X.odds(p)[1] : 'leaves you alone'}`; }
      else if (t.kind === 'gate' && t.gate === 'worm' && d.wormPairs[t.pair]) { const w = d.wormPairs[t.pair]; sub = `Wormhole ${w.n} · leads to ${esc(X.sname(w.a === t.sys ? w.b : w.a))}`; }
      else if (t.kind === 'gate') sub = {lgate: 'L-Gate', gateway: 'Gateway', relay: 'Hyper Relay', worm: 'Wormhole'}[t.gate];
      else if (t.kind === 'fp') { const f = d.fortplan.sites.find(x => x.sys === t.sys); sub = `${f.when === 'now' ? (f.slot === 'free' ? 'Build a fort here now' : 'Next fort (over your limit)') : 'Fort only if an event fires'}`; }
      else if (t.kind === 'fort') { const f = d.forts.find(x => x.sys === t.sys); sub = `Your ${X.roleLine(f.role)} · ${esc(f.level)} · defence ${X.k(f.def)}${f.job === 'holds' ? '</span><span>Holds back ' + f.vs.map(esc).join(', ') : ''}${f.soft ? `</span><span class="g-et">Not a bastion: ${X.k(f.def)} defence vs ${X.k(d.bastionDef)} on your bastions` : ''}`; }
      else { const et = s.o != null && (d.empires[String(s.o)] || {}).etype; sub = `${esc(X.empName(s.o))}${x.sb ? ` · ${esc(x.sb.lvl)}` : ''}${et ? `</span><span class="g-et">${esc(et)}` : ''}`; }
      const cols = (x.pl || []).filter(p => p.pop).length;
      const extra = layer === 'resources' && mk[resKey] ? `<span class="g-tr">${X.ico(resKey, 'g-ri s')}<b>${X.k(mk[resKey])}</b> a month</span>` : X.resRow(mk, 4);
      return `<b>${esc(s.n)}</b><span>${sub}</span>${cols ? `<span>${cols} colon${cols === 1 ? 'y' : 'ies'} · ${X.k((x.pl || []).reduce((a, p) => a + (p.pop || 0), 0))} pops</span>` : ''}${extra}<small class="g-cl">Click for everything in it</small>`;
    }
    function click(e) { tip.classList.remove('on'); const t = target(e); subs.pick.forEach(f => f(t)); }
    new ResizeObserver(apply).observe(host);
    draw(); apply();
    const ctl = {
      on: (ev, f) => subs[ev].push(f), fit, host, svg,
      /* where the map stands, and back to there */
      get view() { return [k, tx, ty]; }, to(v) { animateTo(v[0], v[1], v[2]); },
      get layerName() { return layer; }, get resKey() { return resKey; }, get namesOn() { return namesOn; }, get sel() { return sel; },
      home() { sel = null; draw(); fit(opts.start === 'me' ? mine : null, {pad: 40}); },
      show(s, noFit) { sel = s; draw(); if (!noFit && s && s.focus && s.focus.length) { const ids = [...new Set(s.focus.concat(s.focusMine ? mine : []))]; fit(ids, {single: ids.length === 1}); } },
      clear() { sel = null; draw(); },
      layer(n) { layer = n; draw(); },
      res(kk) { resKey = kk; draw(); },
      names(on) { namesOn = !!on; const b = (opts.keyHost || host).querySelector('[data-z="names"]'); b.classList.toggle('on', namesOn); b.setAttribute('aria-pressed', namesOn); draw(); subs.names.forEach(f => f(namesOn)); X.lastSw.names = namesOn; if (X.onSwitch) X.onSwitch(); },
      blocs(on) { blocsOn = !!on && BL.length > 0; const b = keyHost.querySelector('[data-z="blocs"]'); if (b) { b.classList.toggle('on', blocsOn); b.setAttribute('aria-pressed', blocsOn); } if (!blocsOn) spotBloc(null); draw(); X.lastSw.blocs = !!on; if (X.onSwitch) X.onSwitch(); },
      get blocsOn() { return blocsOn; },
      redraw: draw
    };
    if (opts.start === 'me') requestAnimationFrame(() => fit(mine, {pad: 40}));
    return ctl;
  };

  // ------------------------------------------------------------------ the layer panels (shared by every layout)
  X.panel = {};
  X.panel.defence = () => {
    const d = X.data, fp = d.fortplan, now = fp.sites.filter(x => x.when === 'now'), ev = fp.sites.filter(x => x.when === 'event');
    const tn = id => { const t = d.defBy.get(id); return t ? t.short || t.name.replace(/ \(.*\)$/, '') : id; };
    const roleTxt = f => f.roles.filter(r => d.defBy.get(r.t).rating !== 'event' || f.when === 'event').map(r => `${r.role === 'front' ? 'Front line' : 'Backup'} vs ${esc(tn(r.t))}`).join(' · ');
    const site = f => {
      const x = d.sxBy.get(f.sys) || {}, cols = (x.pl || []).filter(p => p.pop), pops = cols.reduce((a, p) => a + p.pop, 0);
      const front = f.roles.find(r => r.role === 'front' && d.defBy.get(r.t).rating !== 'event'), back = f.roles.find(r => r.role === 'backup' && d.defBy.get(r.t).rating !== 'event');
      let why = '';
      if (front) why = `Stops ${esc(tn(front.t))} at the door: ${X.n(front.colonies, 'colony', 'colonies')}, ${X.k(front.pops)} pops behind it.`;
      else if (back) why = `If the front falls, this still keeps ${X.n(back.colonies, 'colony', 'colonies')} (${X.k(back.pops)} pops) safe from ${esc(tn(back.t))}.`;
      else why = `Needed only if ${f.roles.map(r => esc(tn(r.t))).filter((v, i, a) => a.indexOf(v) === i).join(' or ')} happens.`;
      const lvl = f.heavy ? 'Star Fortress or more, with defence platforms: a colony sits in it' : front ? 'Starport or more: your FTL inhibitor stops them passing' : 'Starport, upgrade when the front is under attack';
      return `<li class="g-fp ${f.when === 'now' ? f.slot : 'ev'}" data-go="${f.sys}">
        <span class="ic">${X.shieldIcon(f.when === 'now' ? (f.slot === 'free' ? 'k-plan' : 'k-over') : 'k-ev')}</span>
        <span class="n"><b>${esc(X.sname(f.sys))}${f.heavy ? ' <em class="hvy">HEAVY</em>' : ''}</b><small>${roleTxt(f)}</small></span>
        <span class="w">${why}<i>${lvl}${cols.length ? ` · ${X.n(cols.length, 'colony', 'colonies')}, ${X.k(pops)} pops inside` : f.val ? '' : ' · nothing of value in it'}</i></span></li>`;
    };
    let h = `<div class="g-cap"><span>Starbases</span>${'<b class="u"></b>'.repeat(fp.used)}${'<b class="f"></b>'.repeat(fp.free)}<em>${fp.used} of ${fp.cap} used · ${fp.free} free</em></div>`;
    h += `<div class="g-gh go">Build now <b>${now.filter(x => x.slot === 'free').length}</b></div><ul class="g-fps">${now.filter(x => x.slot === 'free').map(site).join('')}</ul>`;
    h += `<div class="g-gh nx">Next, over your limit <b>${now.filter(x => x.slot === 'over').length}</b></div><ul class="g-fps">${now.filter(x => x.slot === 'over').map(site).join('')}</ul><p class="g-note">Each starbase over your limit raises the upkeep of all of them.</p>`;
    const fortOf = i => d.forts.find(f => f.sys === i) || {role: {k: 'empty', name: 'Starbase'}};
    h += `<div class="g-gh hold">Already holding <b>${fp.hold.length}</b></div><ul class="g-hold">${fp.hold.map(x => { const f = fortOf(x.sys); return `<li data-go="${x.sys}" class="${f.soft ? 'soft' : ''}">${X.roleIcon(f.role, 'mine' + (f.soft ? ' soft' : ''))}<b>${esc(X.sname(x.sys))}${x.heavy ? ' <em class="hvy">HEAVY</em>' : ''}<em class="rl">${esc(f.role.name)} · ${X.k(f.def)}</em></b><small>${x.holds.filter(t => d.defBy.get(t).rating !== 'event').map(t => esc(tn(t))).join(', ') || 'voidworms only'}</small></li>`; }).join('')}</ul>`;
    const soft = d.forts.filter(f => f.soft);
    if (soft.length) h += `<p class="g-risk">${soft.length === 1 ? `${esc(X.sname(soft[0].sys))} holds a chokepoint but is` : `${soft.map(f => esc(X.sname(f.sys))).join(', ')} hold chokepoints but are`} built as ${[...new Set(soft.map(f => f.role.name.split('–')[0].toLowerCase() + 's'))].join(' and ')}, not bastions. They still stop enemy fleets passing, but hold out for less (${soft.map(f => X.k(f.def)).join(', ')} defence against ${X.k(d.bastionDef)} on your bastions), and losing them costs their shipyards or naval capacity. Usual advice: bastions on the border, shipyards and anchorages further in.</p>`;
    h += `<div class="g-gh ev">Only if an event fires <b>${ev.length}</b></div><ul class="g-fps">${ev.map(site).join('')}</ul>`;
    h += `<div class="g-gh by">Line by line, per threat</div>`;
    for (const t of d.def) {
      h += `<section class="g-th lv-${t.rating}" data-def="${t.id}"><button class="g-thh"><b>${esc(tn(t.id))}</b>${X.chip(t.rating)}<small>${X.n(t.now.colonies, 'colony', 'colonies')}, ${X.k(t.now.pops)} pops in reach today</small></button>
        <div class="g-thb"></div></section>`;
    }
    return h;
  };
  X.defBody = (t, opt) => {
    const d = X.data, has = t.backup.length;
    opt = opt || (has ? 'layered' : 'front');
    const new1 = t.line1, stop = t.stoppers;
    const o = (k, n) => `<button class="${opt === k ? 'on' : ''}" data-defopt="${k}">${n}</button>`;
    let h = `<div class="g-seg">${new1.length || stop.length ? o('front', 'Front line') : ''}${has ? o('layered', 'Front + backup') : ''}${has ? o('deep', 'Backup only') : ''}</div>`;
    const fl = new1.length ? `New fort${new1.length > 1 ? 's' : ''} at ${new1.map(i => X.sysBtn(i)).join(' ')}` : '';
    const st = stop.length ? `your fort${stop.length > 1 ? 's' : ''} at ${stop.map(i => X.sysBtn(i)).join(' ')} already in the way` : '';
    if (opt === 'front') h += `<p class="g-one">${[fl, st].filter(Boolean).join(', with ')}. Keeps ${t.now.colonies === 1 ? 'your one colony there' : `all ${t.now.colonies} colonies`} (${X.k(t.now.pops)} pops) out of reach.</p><p class="g-risk">If one fort falls there is nothing behind it.</p>`;
    if (opt === 'layered') h += `<p class="g-one">${[fl, st].filter(Boolean).join(', with ')}, and a backup at ${t.backup.map(i => X.sysBtn(i)).join(' ')}.</p>
      <div class="g-two"><div><b>${X.k(t.now.pops)}</b><span>pops safe while the front holds</span></div><div><b>${X.k((t.backup_saves || {}).pops || 0)}</b><span>still safe if the front falls</span></div></div>
      <p class="g-risk">Between the lines (hatched): ${t.between_sum.systems} systems, ${t.between_sum.colonies} colon${t.between_sum.colonies === 1 ? 'y' : 'ies'}, ${X.k(t.between_sum.pops)} pops.</p>`;
    if (opt === 'deep') h += `<p class="g-one">Skip the front: one line at ${t.backup.map(i => X.sysBtn(i)).join(' ')}${new1.length ? `, ${new1.length} fort${new1.length > 1 ? 's' : ''} fewer` : ''}.</p>
      <div class="g-two"><div class="bad"><b>${t.between_sum.systems}</b><span>systems given up</span></div><div class="bad"><b>${X.k(t.between_sum.pops)}</b><span>pops given up (${t.between_sum.colonies} colon${t.between_sum.colonies === 1 ? 'y' : 'ies'})</span></div></div>
      <p class="g-risk">${t.between_sum.pops < 2000 ? 'Cheap to give up: little lives there.' : 'Costly: real colonies sit in the part you give up.'}</p>`;
    if (t.heavy.length) h += `<p class="g-act"><span>Heavy</span>${t.heavy.map(i => esc(X.sname(i))).join(', ')}: a colony sits in or right behind ${t.heavy.length > 1 ? 'them' : 'it'}. Make it a Star Fortress with defence platforms.</p>`;
    return h;
  };

  X.panel.politics = () => {
    const d = X.data, P = d.pol, Q = X.pol;
    const side = xs => xs.map(x => `<span>${X.sw(x.id || x)}${esc(X.shortName(X.empName(x.id || x)))}${x.w ? X.pwTag(x.w) : x.power != null ? `<em>${X.k(x.power)}</em>` : ''}</span>`).join('');
    const pw = xs => xs.reduce((a, x) => a + (x.power != null ? x.power : ((d.empires[x] || {}).power || 0)), 0);
    let h = `<p class="g-note g-poln">Click a war or a plan to see who stands on which side.</p>`;
    h += `<div class="g-gh war">At war now <b>${P.wars.length}</b></div>`;
    h += P.wars.map((w, n) => {
      const ap = pw(w.a), dp = pw(w.d), m = Math.max(ap, dp) || 1;
      return `<section class="g-war" data-warn="${n}"><button class="g-wh"><b><i class="g-wn">${n + 1}</i>${esc(w.name)}</b><small>${esc(w.goal)} · since ${esc(w.since)}</small></button>
        <div class="g-ws"><div class="a"><small>Attacking</small>${side(w.a)}</div><i>vs</i><div class="d"><small>Defending</small>${side(w.d)}</div></div>
        ${w.a.concat(w.d).some(x => x.w) ? '' : `<div class="g-wb"><b style="width:${(50 * ap / m).toFixed(1)}%" class="a"></b><b style="width:${(50 * dp / m).toFixed(1)}%" class="d"></b></div>`}
        <div class="g-wx"><span>War weariness</span><em>${w.ex[0]}%</em><em>${w.ex[1]}%</em></div></section>`;
    }).join('');
    h += `<div class="g-gh plan">Getting ready for war <b>${Q.plans.length}</b></div>`;
    h += Q.plans.map((p, n) => `<section class="g-war g-plan" data-plann="${n}"><button class="g-wh"><b><i class="g-wn pl" aria-hidden="true"></i>${esc(X.shortName(X.empName(p.a)))} <span class="g-to">→</span> ${esc(X.shortName(X.empName(p.b)))}</b><small>Planned for ${esc(p.date)}</small></button>
        <div class="g-ws"><div class="a"><small>Would attack</small>${side(p.sa)}</div><i>vs</i><div class="d"><small>Would defend</small>${side(p.sd)}</div></div>
        ${p.note ? `<p class="g-pnote">${esc(p.note)}</p>` : ''}</section>`).join('');
    const mine = P.rivals.filter(([a, b]) => X.isMe(a) || X.isMe(b));
    const rv = [...new Set(mine.map(([a, b]) => X.isMe(a) ? String(b) : String(a)))];
    const them = [...new Set(P.rivals.filter(([a, b]) => X.isMe(b)).map(([a]) => String(a)))];
    h += `<div class="g-gh riv">Rivalries with you <b>${rv.length}</b></div><ul class="g-pairs">${rv.map(r => `<li><span class="g-rv">${X.sw(r)}${esc(X.empName(r))}<small>${them.includes(r) ? 'rivals you back' : ''}</small></span></li>`).join('')}</ul>`;
    return h;
  };

  X.panel.resources = key => {
    const d = X.data;
    const vals = [...d.makes].filter(([, m]) => m[key] >= .5).map(([i, m]) => [i, m[key]]).sort((a, b) => b[1] - a[1]);
    const mine = vals.filter(([i]) => X.isMe(d.sys.get(i).o)), tot = vals.reduce((a, v) => a + v[1], 0);
    const unt = [...d.sxBy].map(([i, x]) => [i, x.dep && x.dep[key] ? x.dep[key][0] - x.dep[key][1] : 0]).filter(([i, v]) => v >= 2 && (d.jumps.get(i) || 99) <= 4 && (d.sys.get(i).o == null || X.isMe(d.sys.get(i).o))).sort((a, b) => b[1] - a[1]).slice(0, 8);
    const row = ([i, v], n, mx) => `<li data-go="${i}"><span class="r">${n + 1}</span><span class="n"><b>${esc(X.sname(i))}</b><small>${esc(X.shortName(X.empName(d.sys.get(i).o)))}</small></span><span class="bar"><b style="width:${(100 * v / mx).toFixed(1)}%"></b></span><em>${X.k(v)}</em></li>`;
    const mx = vals.length ? vals[0][1] : 1;
    let h = `<div class="g-rpick">${d.res.filter(r => vals.length || r.key === key).map(r => `<button data-res="${r.key}" class="${r.key === key ? 'on' : ''}" title="${esc(r.name)}">${X.ico(r.key)}</button>`).join('')}</div>`;
    h += `<div class="g-resh">${X.ico(key, 'g-ri l')}<b>${esc(d.resName.get(key))}</b><span>${X.k(tot)} a month across the galaxy · you make ${tot ? Math.round(100 * mine.reduce((a, v) => a + v[1], 0) / tot) : 0}%</span></div>`;
    h += `<div class="g-gh tp">Top systems in the galaxy</div><ol class="g-top">${vals.slice(0, 10).map((v, n) => row(v, n, mx)).join('')}</ol>`;
    h += `<div class="g-gh you">Your top systems</div><ol class="g-top">${mine.slice(0, 8).map((v, n) => row(v, n, mx)).join('') || '<li class="none">None of your systems make it</li>'}</ol>`;
    h += `<div class="g-gh un">Not mined yet, near you</div><ol class="g-top">${unt.map(([i, v], n) => `<li data-go="${i}"><span class="r">${n + 1}</span><span class="n"><b>${esc(X.sname(i))}</b><small>${X.isMe(d.sys.get(i).o) ? 'yours: build a station' : `unclaimed · ${d.jumps.get(i)} jump${d.jumps.get(i) === 1 ? '' : 's'}`}</small></span><em>${X.k(v)}</em></li>`).join('') || '<li class="none">Nothing left near you</li>'}</ol>`;
    h += `<p class="g-note">Systems add up every colony, station and megastructure in them. Numbers are what each makes before upkeep.</p>`;
    return h;
  };

  X.panel.megas = () => {
    const d = X.data, M = d.megas, mineM = M.filter(m => X.isMe(m.o));
    const others = M.filter(m => !X.isMe(m.o));
    const prod = others.filter(m => m.net != null && !m.building).sort((a, b) => b.net - a.net);
    const near = m => (d.jumps.get(m.sys) || 99);
    const cnt = v => M.filter(m => m.verdict === v).length;
    let h = `<div class="g-mcount"><span class="v-good"><b>${cnt('good')}</b>worth it</span><span class="v-ok"><b>${cnt('ok')}</b>pays its way</span><span class="v-waste"><b>${cnt('waste')}</b>costs more</span><span class="v-utility"><b>${cnt('utility')}</b>no output</span><span class="v-ruined"><b>${cnt('ruined')}</b>ruined</span></div>`;
    h += `<div class="g-gh you">Yours <b>${mineM.length}</b></div>${mineM.map(m => X.megaRow(m)).join('')}`;
    const bld = M.filter(m => m.building);
    h += `<div class="g-gh bld">Being built now <b>${bld.length}</b></div>${bld.map(m => X.megaRow(m, true)).join('') || '<p class="g-note">Nothing under construction.</p>'}`;
    h += `<div class="g-gh good">Worth it elsewhere, nearest first</div>${prod.filter(m => m.net > 0).sort((a, b) => near(a) - near(b)).map(m => X.megaRow(m, true)).join('')}`;
    h += `<div class="g-gh waste">Costing their owners more than they make <b>${prod.filter(m => m.net <= 0).length}</b></div><details class="g-more"><summary>Show them</summary>${prod.filter(m => m.net <= 0).map(m => X.megaRow(m, true)).join('')}</details>`;
    h += `<div class="g-gh ruin">Ruined: can be repaired <b>${cnt('ruined')}</b></div><details class="g-more"><summary>Show them</summary>${M.filter(m => m.verdict === 'ruined').sort((a, b) => near(a) - near(b)).map(m => X.megaRow(m, true)).join('')}</details>`;
    // what neighbours could build next: the save keeps no AI build plans, so this is what their tech allows
    const nb = d.fog ? [] : Object.keys(d.can).filter(id => !X.isMe(id) && d.board.some(b => b.id === id && b.jumps != null && b.jumps <= 4));
    h += `<div class="g-gh can">What your neighbours can build</div><p class="g-note">${d.fog ? 'Their technology is beyond what intel shows: in the game you only see how far ahead or behind they are.' : 'The save does not record what an AI plans to build. This is what each neighbour has the tech for.'}</p>`;
    h += `<ul class="g-can">${nb.map(id => `<li>${X.sw(id)}<b>${esc(X.shortName(X.empName(id)))}</b><span>${d.can[id].map(t => esc(d.techname[t])).join(' · ') || 'none yet'}</span></li>`).join('')}</ul>`;
    h += `<p class="g-note">Output of megastructures that are not yours is modelled from the game's rules (est.): the save keeps none for them. Values use the market price of each resource.</p>`;
    return h;
  };

  X.panel.monsters = () => {
    const d = X.data, you = d.you.power;
    const rows = d.creatures.map(c => {
      const near = Math.min(...c.fleets.map(f => d.jumps.has(f.sys) ? d.jumps.get(f.sys) : 99));
      const big = Math.max(...c.fleets.map(f => f.power));
      return {c, near, big};
    }).sort((a, b) => (b.c.hostile - a.c.hostile) || a.near - b.near);
    let h = `<p class="g-note">Each fight is your whole fleet (${X.k(you)}) against the biggest group in one system.</p>`;
    for (const grp of [['Hostile', r => r.c.hostile], ['Leave you alone', r => !r.c.hostile]]) {
      const list = rows.filter(grp[1]);
      h += `<div class="g-gh ${grp[0] === 'Hostile' ? 'host' : 'calm'}">${grp[0]} <b>${list.length}</b></div><ul class="g-mons">`;
      for (const {c, near, big} of list) {
        const [cls, w] = c.hostile ? X.odds(big) : ['o-calm', 'Harmless unless you attack'];
        h += `<li class="${cls}" data-cre="${c.id}"><button class="g-mh">${X.glyph('paw', 'k-mon ' + cls)}<span class="n"><b>${esc(c.name)}</b><small>${c.fleets.length} group${c.fleets.length === 1 ? '' : 's'} · ${near >= 99 ? 'far away' : near === 0 ? 'inside your space' : near + ' jump' + (near === 1 ? '' : 's')}${c.moves ? ' · roams' : ''}</small></span><span class="p"><em>${X.k(big)}</em><i>${w}</i></span></button><div class="g-mb"></div></li>`;
      }
      h += '</ul>';
    }
    return h;
  };
  // how to fight a creature: what they hide behind, what hits them hardest, and what protects your ships
  X.fightGuide = c => {
    const p = c.pools, t = (p.shield + p.armor + p.hull) || 1, pc = v => Math.round(v * 100) + '%';
    const seg = (k, v, l) => v > 0 ? `<i class="${k}" style="flex:${v / t}"><span>${v / t >= .14 ? l : ''}</span></i>` : '';
    let h = `<div class="g-sub">What they hide behind</div><div class="g-stk">${seg('sh', p.shield, 'Shields')}${seg('ar', p.armor, 'Armour')}${seg('hu', p.hull, 'Hull')}</div>
      <div class="g-stkk"><span><i class="sh"></i>${pc(p.shield / t)} shields</span><span><i class="ar"></i>${pc(p.armor / t)} armour</span><span><i class="hu"></i>${pc(p.hull / t)} hull</span>${p.evasion >= 20 ? `<span class="ev">dodges ${Math.round(p.evasion)}%: use high-tracking weapons</span>` : ''}</div>`;
    const hw = (c.hit_with || []).slice().sort((a, b) => b.value - a.value);
    const best = hw.filter(w => w.have).slice(0, 2), worst = hw.filter(w => w.have).slice(-1)[0];
    if (best.length) h += `<div class="g-sub">Hit them with</div><ul class="g-why">${best.map(w => `<li class="yes"><b>✓</b><span>${esc(w.label)}</span><em>×${w.value.toFixed(2)}</em><small>${esc(w.part)}</small></li>`).join('')}${worst && !best.includes(worst) && worst.value < .85 ? `<li class="no"><b>✕</b><span>${esc(worst.label)}</span><em>×${worst.value.toFixed(2)}</em><small>wasted on them</small></li>` : ''}</ul>`;
    const pr = c.protect || {}, rows = [];
    const sh = pr.pass_shield >= .6 ? ['no', `${pc(pr.pass_shield)} of their damage goes straight through shields`] : pr.shield >= 1.5 ? ['no', `their weapons do ×${pr.shield.toFixed(1)} to shields`] : pr.shield <= .6 ? ['yes', `their weapons do only ×${pr.shield.toFixed(2)} to shields`] : null;
    const ar = pr.pass_armor >= .6 ? ['no', `${pc(pr.pass_armor)} of their damage goes straight through armour`] : pr.armor >= 1.5 ? ['no', `their weapons do ×${pr.armor.toFixed(1)} to armour`] : pr.armor <= .6 ? ['yes', `their weapons do only ×${pr.armor.toFixed(2)} to armour`] : null;
    if (sh) rows.push(['Shields'].concat(sh)); if (ar) rows.push(['Armour'].concat(ar));
    if (sh && sh[0] === 'no' && !ar) rows.push(['Armour', 'yes', 'it takes what gets past your shields']);
    if (ar && ar[0] === 'no' && !sh) rows.push(['Shields', 'yes', 'they stop what would hit your armour']);
    if (pr.pass_shield >= .6 && pr.pass_armor >= .6) rows.push(['Hull', 'yes', 'only hull stops it: kill them fast']);
    if (pr.missile >= .25) rows.push(['Point defence', 'yes', `${pc(pr.missile)} of their damage is missiles it shoots down`]);
    if (pr.craft >= .15) rows.push(['Flak', 'yes', `${pc(pr.craft)} of their damage is strike craft`]);
    if (pr.short >= .3) rows.push(['Long range', 'yes', `${pc(pr.short)} of their damage is close range: keep your distance`]);
    if (rows.length) h += `<div class="g-sub">Protect your ships with</div><ul class="g-why">${rows.map(([k, v, w]) => `<li class="${v}"><b>${v === 'yes' ? '✓' : '✕'}</b><span>${k}</span><small>${esc(w)}</small></li>`).join('')}</ul>`;
    return h;
  };
  // ------------------------------------------------------------------ a fallen empire's record card: what they are like, when they wake, what not to do
  const FIC = {
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 6.4V12l4 2.6"/>',
    eye: '<path d="M1.8 12S5.6 5.4 12 5.4 22.2 12 22.2 12 18.4 18.6 12 18.6 1.8 12 1.8 12z"/><circle cx="12" cy="12" r="3.2" class="f"/>',
    fire: '<path class="f" d="M12.4 1.6c.8 4.4 6.4 6.4 6.4 12.6a6.8 6.8 0 0 1-13.6 0c0-3.2 1.8-5 3-6.6.4 1.8 1 2.6 2 3.2.2-3.4.4-6 2.2-9.2z"/>'
  };
  const TONE = {bad: 'g-fc-bad', good: 'g-fc-good'};
  X.feCard = f => {
    const d = X.data, it = f.base === 'machine', awake = f.mood === 'awake', all = [...d.fileBy.keys()], at = all.indexOf(String(f.id)), w = f.wake;
    const sub = s => `<div class="sub">${s}</div>`, p = s => `<p class="g-one">${esc(s)}</p>`, U = s => esc(s.toUpperCase());
    const tabs = [['glance', 'At a glance'], ['wake', awake ? 'How long' : 'Waking up'], ['back', awake ? 'Your options' : 'If angered']];
    if (!tabs.some(x => x[0] === X.fileTab)) X.fileTab = 'glance';
    const side = (k, h) => `<div class="g-fc-side" role="tabpanel" data-side="${k}"${k === X.fileTab ? '' : ' hidden'}>${h}</div>`;
    const pips = m => `<span class="g-fc-pips" role="img" aria-label="${m.n ? `${m.n} out of 5` : 'Unknown'}">${[1, 2, 3, 4, 5].map(i => `<i class="${i <= m.n ? 'f' : ''}"></i>`).join('')}</span>`;
    const places = f.rule.places.length ? `<div class="g-sysc">${f.rule.places.map(x => `<button data-see="${x.sys}" title="Show it on the map">${esc(x.name)}</button>`).join('')}</div>` : '';
    const glance = `<div class="scene"><i class="corner c1"></i><i class="corner c2"></i><i class="corner c3"></i><i class="corner c4"></i><img src="/gfx/events/${f.pic}.png?v=${encodeURIComponent(((MF.S.st || {}).art || {}).v || '')}" alt="" draggable="false"><span class="stamp des">${{calm: 'Asleep', angry: 'Angry', awake: 'Awake'}[f.mood]}</span><span class="cap">${U(f.tag)}</span></div>
      <h2 class="pname">${esc(f.name)}</h2>${p(f.line)}
      <dl class="kv2">${f.meters.map(m => `<dt>${U(m.t)}</dt><dd>${pips(m)}<span>${esc(m.v)}</span></dd>`).join('')}</dl>
      <div class="g-fc-rule"><small>${U(f.rule.head)}</small><b>${esc(f.rule.text)}</b>${f.rule.why ? `<p>${esc(f.rule.why)}</p>` : ''}${places}</div>
      <dl class="g-fc-ln">${f.short.map(l => `<dt><svg viewBox="0 0 24 24" aria-hidden="true">${FIC[l.icon] || ''}</svg>${U(l.t)}</dt><dd><b class="${TONE[l.tone] || ''}">${esc(l.b)}</b>${l.v ? `<span>${esc(l.v)}</span>` : ''}</dd>`).join('')}</dl>`;
    const mark = ok => ok == null ? '<em class="stamp mini dim">Unknown</em>' : ok ? '<em class="stamp mini ink">Done</em>' : '<em class="stamp mini g-fc-good">Not yet</em>';
    let wake = '';
    if (w.big) wake += `<div class="g-fc-big"><strong>${esc(w.big[0])}</strong><span>${esc(w.big[1])}</span></div>`;
    if (w.early) wake += sub(U(w.early.ask)) + `<div class="g-fc-ey"><span class="stamp ${TONE[w.early.tone] || 'ink'}">${esc(w.early.w)}</span><p>${esc(w.early.line)}</p></div>`;
    if (w.checks.length) wake += sub('WHAT IT TAKES') + `<ul class="g-fc-ck">${w.checks.map(c => `<li><b>${esc(c.t)}</b><span>${esc(c.v)}</span>${mark(c.ok)}</li>`).join('')}</ul>`;
    if (w.odds) wake += `<p class="g-note">${esc(w.odds)}</p>`;
    if (w.facts.length) wake += `<ul class="g-fc-ck">${w.facts.map(c => `<li><b>${esc(c.t)}</b><span>${esc(c.v)}</span></li>`).join('')}</ul>`;
    if (w.then.length) wake += (awake ? '' : sub(it ? 'ONCE IT IS AWAKE' : 'ONCE THEY ARE AWAKE')) + w.then.map(p).join('');
    let back = f.back.map(x => sub(U(x.t)) + p(x.v)).join('');
    if (f.log.length) back += sub('BETWEEN YOU') + `<ul class="g-fc-ck">${f.log.map(l => `<li><b>${esc(l.t)}</b><span>${esc(l.date)}</span></li>`).join('')}</ul>`;
    const to = n => all[(at + n + all.length) % all.length];
    return `<div class="ttl"><span>FALLEN EMPIRE</span></div>${all.length > 1 ? `<div class="ttr">${at + 1} / ${all.length}</div>` : ''}
      <button class="g-x" data-close aria-label="Close" title="Close (Esc)"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg></button>
      <div class="seg mini" role="tablist" aria-label="Parts of this record">${tabs.map(([k, n]) => `<button role="tab" data-ft="${k}" aria-selected="${k === X.fileTab}" class="${k === X.fileTab ? 'on' : ''}">${U(n)}</button>`).join('')}</div>
      ${side('glance', glance)}${side('wake', wake)}${side('back', back)}
      ${all.length > 1 ? `<div class="g-fc-ct"><button data-turn="prev" data-file="${to(-1)}">◀ PREV</button><button data-turn="next" data-file="${to(1)}">NEXT ▶</button></div>` : ''}`;
  };

  /* ---------- who can use a creature option: its rule paths from the game files, checked against our empire.
     open = you can do it now; later = you need a tech, perk or event first; used = done already; closed = not possible for your empire */
  const ROOT = id => String(id).replace(/^ethic_(fanatic|absolute)_/, 'ethic_');
  /* what a game flag means, in words; hard = your empire can't change it */
  const FLAG = {
    amoeba_encountered: ['after you meet the Space Amoebas'], crystals_encountered: ['after you meet the Crystalline Entities'],
    cutholoids_encountered: ['after you meet the Cutholoids'], synthetic_empire: ['after synthetic ascension'],
    animal_handler_alignment: ['only with the Primal Calling animal-handler stance', 1],
  };
  const NOFLAG = {
    attacked_curators: ['You attacked the Curators, so they no longer deal with you', 1],
    worm_events_available: ['Not while the Horizon Signal story is running in your empire', 1],
    finish_shroud_forged_liberation_flag: ['Not after the Shroud-Forged liberation', 1],
    genetic_ascension_stage_3_purity: ['Not past stage 3 of the BioGenesis purity path', 1],
    genetic_ascension_stage_3_cloning: ['Not past stage 3 of the BioGenesis cloning path', 1],
  };
  /* conditions the rules give in words; each is checked against what the save records, or left as a note when it can't be */
  let CRE = null;
  const GEN = ['ap_engineered_evolution'], PSI = ['ap_mind_over_matter'], CYB = ['ap_the_flesh_is_weak', 'ap_organo_machine_interfacing'], SYN = ['ap_synthetic_evolution', 'ap_synthetic_age'];
  const tookAny = l => X.data.me.perks.filter(x => l.includes(x));
  const OTHER = [
    [/^Has the .?Ever Hungry/i, me => me.menace.includes('menp_behemoth_ever_hungry') ? null : {hard: 1, why: 'Only on the Behemoth crisis path (Ever Hungry perk)'}],
    [/Ever Hungry/i, me => me.menace.includes('menp_behemoth_ever_hungry') ? {hard: 1, why: 'Not with the Ever Hungry menace perk'} : null],
    [/Galactic Community member/i, me => me.gc ? null : {soft: 1, why: 'Join the Galactic Community first'}],
    [/at least one rival/i, me => me.rivals ? null : {soft: 1, why: 'Declare a rival first'}],
    [/Nomadic empire/i, me => me.nomadic ? {hard: 1, why: 'Nomadic empires are never raided'} : null],
    [/Curator Enclave/i, me => me.curators === 'contact' ? null : me.curators === 'none' ? {hard: 1, why: 'There are no Curators in this galaxy'} : {soft: 1, why: 'Meet the Curator Order first (find their enclave)'}],
    [/not hostile to the/i, () => CRE && CRE.relation && CRE.relation.killed_by_you ? {hard: 1, why: 'You have already attacked it'} : null],
    [/You have contact with the/i, () => !CRE || !CRE.relation || CRE.relation.contact ? null : {soft: 1, why: 'Send a ship into its system first'}],
    [/Biomorphosis or Mind Over Matter/i, me => { const t = tookAny(GEN.concat(PSI)); return t.length ? {hard: 1, why: `You took ${list(t, 'and')}; machine parts are only for the cybernetic and synthetic paths`} : null; }],
    [/No Cybernetic, Psionic or Synthetic/i, me => { const t = tookAny(CYB.concat(PSI, SYN)); return t.length ? {hard: 1, why: `You took ${list(t, 'and')}; DNA is only for the genetic path or none`} : null; }],
    [/Integrated Anatomy/i, me => me.traditions.some(x => /integrated_anatomy$/.test(x)) ? null : {soft: 1, why: 'Adopt Integrated Anatomy (Cybernetics traditions) first'}],
    [/individualist machine/i, me => me.founder_class === 'MACHINE' ? null : {hard: 1, why: 'Only for machine (robot) empires'}],
    [/already have Starborne Biology/i, () => hasTech('tech_unique_mutation_starborne_biology') ? {used: 1, why: 'You already have Starborne Biology'} : null],
    [/Mutated Voidworm Nest relic/i, () => ({soft: 1, why: 'Get the Mutated Voidworm Nest relic first'})],
  ];
  X.nm = id => { const d = X.data, t = window.TT && TT.byKey.get(id); return (t && t.name) || (d.names || {})[id] || String(id).replace(/^(tech|ethic|civic|origin|auth|ap)_/, '').replace(/_/g, ' ').replace(/^./, c => c.toUpperCase()); };
  const list = (v, w) => { const n = v.map(X.nm); return n.length < 2 ? n[0] || '' : n.slice(0, -1).join(', ') + ' ' + w + ' ' + n[n.length - 1]; };
  const hasTech = id => { const t = window.TT && TT.byKey.get(id); return t ? t.state === 'researched' : X.data.me.techs.includes(id); };
  function cond(c) {
    const me = X.data.me, eth = me.ethics, gest = eth.includes('ethic_gestalt_consciousness');
    const yourEth = () => 'you are ' + list(eth.filter(x => x !== 'ethic_gestalt_consciousness'), 'and');
    switch (c.k) {
      case 'ethic_any': return c.v.some(x => eth.includes(x)) ? null : {hard: 1, why: `Needs ${list([...new Set(c.v.map(ROOT))], 'or')} ethics; ${gest ? 'you are a gestalt' : yourEth()}`};
      case 'ethic_none': { const bad = c.v.filter(x => eth.includes(x)); return bad.length ? {hard: 1, why: `Not for ${list(bad, 'or')} empires`} : null; }
      case 'gestalt': return c.v === gest ? null : {hard: 1, why: c.v ? 'Only for hive minds and machine intelligences' : 'Not for hive minds or machine intelligences'};
      case 'authority_any': return c.v.includes(me.authority) ? null : {hard: 1, why: `Needs ${list(c.v, 'or')} authority; yours is ${X.nm(me.authority)}`};
      case 'authority_none': return c.v.includes(me.authority) ? {hard: 1, why: `Not for ${X.nm(me.authority)} empires`} : null;
      case 'civic_any': return c.v.some(x => me.civics.includes(x)) ? null : {hard: 1, why: `Needs the ${list(c.v, 'or')} civic`};
      case 'civic_none': { const bad = c.v.filter(x => me.civics.includes(x)); return bad.length ? {hard: 1, why: `Not with the ${list(bad, 'or')} civic`} : null; }
      case 'origin_any': return c.v.includes(me.origin) ? null : {hard: 1, why: `Only for the ${list(c.v, 'or')} origin; yours is ${X.nm(me.origin)}`};
      case 'origin_none': return c.v.includes(me.origin) ? {hard: 1, why: `Not with your ${X.nm(me.origin)} origin`} : null;
      case 'dlc': return me.dlcs.some(x => x.toLowerCase().replace(/^the /, '') === String(c.v).toLowerCase().replace(/^the /, '')) ? null : {hard: 1, why: `Needs the ${c.v} DLC, which this game doesn't have`};
      case 'tech': { const miss = c.v.filter(x => !hasTech(x)); return miss.length ? {soft: 1, techs: miss, why: `Research ${list(miss, 'and')} first`} : null; }
      case 'tech_any': return c.v.some(hasTech) ? null : {soft: 1, techs: c.v, why: `Research ${list(c.v, 'or')} first`};
      case 'perk': { const miss = c.v.filter(x => !me.perks.includes(x)); return miss.length ? {soft: 1, why: `Take the ${list(miss, 'and')} ascension perk first`} : null; }
      case 'flag': { if (me.flags.includes(c.v)) return null; const f = FLAG[c.v] || ['Only after an earlier event']; return f[1] ? {hard: 1, why: f[0][0].toUpperCase() + f[0].slice(1)} : {soft: 1, why: f[0][0].toUpperCase() + f[0].slice(1)}; }
      case 'no_flag': { if (!me.flags.includes(c.v)) return null; const f = NOFLAG[c.v]; return f ? {hard: 1, why: f[0]} : {used: 1, why: 'Already decided in this game'}; }
      case 'other': { const m = OTHER.find(([re]) => re.test(c.text)); return m ? m[1](me) : {unk: 1, why: c.text}; }
      default: return null;
    }
  }
  const PICK = {amoeba: 'AMOEBAS', crystal: 'CRYSTALS', drone: 'DRONES', cutholoid: 'CUTHOLOIDS', voidworm: 'VOIDWORMS'};
  const chosen = (type, name) => {
    const me = X.data.me, key = Object.keys(PICK).find(k => type && type.startsWith(k)); if (!key) return null;
    const P = PICK[key], mods = me.mods || [], pr = me.projects || [];
    const pick = mods.includes(`${key}_hunting_buff`) || mods.includes(`${key}s_hunting_buff`) ? 'hunt'
      : pr.includes(`${P}_PACIFICATION_PROJECT`) || mods.includes(`pacified_${key}s`) ? 'peace' : pr.includes(`${P}_PROJECT`) ? 'study' : null;
    const mine = /^hunt/i.test(name) ? 'hunt' : /^study/i.test(name) ? 'study' : /^make peace/i.test(name) ? 'peace' : null;
    if (!mine) return null;
    const fc = CRE && (me.fc || {})[String(CRE.id)];
    if (!pick && fc === 'in_progress') return {st: 'later', fc: 1, why: ['Finish first contact with them first: you choose when it ends'], extra: [], other: []};
    if (!pick) return null;
    const NAME = {hunt: 'Hunt them', study: 'Study them', peace: 'Make peace'};
    return mine === pick ? {st: 'used', mine: 1, why: [pick === 'hunt' ? 'You chose this at first contact' : 'You chose this at first contact; the research project is still open'], extra: [], other: []}
      : {st: 'used', why: [`You chose ${NAME[pick]} instead`], extra: [], other: []};
  };
  X.optCheck = (o, type) => {
    const me = X.data.me;
    if (!me) return {st: 'open', why: [], extra: []};
    const ch = chosen(type, o.name);
    if (ch && (ch.mine || ch.fc)) return ch;
    const all = (o.paths && o.paths.length ? o.paths : [[]]);
    /* a path made only of things the save can't show (an anomaly choice) is listed as another way, never counted as open */
    const unk = c => c.k === 'other' && !OTHER.some(([re]) => re.test(c.text));
    const special = all.filter(p => p.length && p.every(unk)).map(p => p.map(c => c.text).join(' and '));
    const paths = all.filter(p => !(p.length && p.every(unk))).map(p => {
      const res = p.map(cond).filter(Boolean), fails = res.filter(f => !f.unk);
      return {fails, hard: fails.filter(f => f.hard).length, used: fails.some(f => f.used), soft: fails.filter(f => f.soft).length,
              extra: res.filter(f => f.unk).map(f => f.why)};
    }).sort((a, b) => (a.used - b.used) || (a.hard - b.hard) || (a.soft - b.soft) || (a.extra.length - b.extra.length));
    if (!paths.length) return {st: 'later', why: ['Only in special cases'], extra: [], other: special};
    const b = paths[0];
    /* never possible for this empire beats "already decided"; then a choice made at first contact or an event that ran once */
    if (!b.hard && o.once && me.flags.includes(o.once)) return ch || {st: 'used', why: ['Already decided in this game'], extra: [], other: []};
    const st = !b.fails.length ? 'open' : b.used ? 'used' : b.hard ? 'closed' : 'later';
    const why = [...new Set((st === 'closed' ? b.fails.filter(f => f.hard) : b.fails).map(f => f.why))];
    return {st, why, extra: b.extra, other: st === 'open' ? [] : special};
  };
  const STAMP = {open: ['YOU CAN', 'o-open'], later: ['NOT YET', 'o-later'], used: ['DONE', 'o-used'], closed: ['NOT FOR YOU', 'o-closed'], mine: ['YOUR CHOICE', 'o-used o-mine']};
  X.techChip = id => {
    const t = window.TT && TT.byKey.get(id), stt = t ? t.state : (hasTech(id) ? 'researched' : 'locked');
    const ic = t && window.MF && MF.H ? MF.H.ti(t, 18) : '';
    const mk = window.MF && MF.techMark ? MF.techMark(stt, 'sm') : '';
    const lab = window.TT && TT.STATES[stt] ? TT.STATES[stt].label : stt;
    return `<button class="g-tch s-${stt}" data-tech="${esc(id)}" title="${esc(X.nm(id))} · ${esc(lab)} · open in the tech tree">${ic}<span>${esc(X.nm(id))}</span>${mk}</button>`;
  };
  X.optRow = (o, e) => {
    const [lab, cls] = STAMP[e.mine ? 'mine' : e.st];
    const techs = (o.techs || []).filter((x, i, a) => a.indexOf(x) === i);
    return `<li class="g-opt ${cls}"${e.st === 'closed' ? ' aria-disabled="true"' : ''}><div class="g-oh"><b>${esc(o.name)}</b><span class="g-ost">${lab}</span></div>`
      + (e.st !== 'open' && e.why.length ? `<span class="g-owhy">${e.why.map(esc).join(' · ')}</span>` : '')
      + (e.other && e.other.length ? `<span class="g-oalso"><em>Another way:</em> ${e.other.map(esc).join(' · ')}</span>` : '')
      + (o.how ? `<span><em>How:</em> ${esc(o.how)}</span>` : '') + (o.gives ? `<span><em>You get:</em> ${esc(o.gives)}</span>` : '')
      + (e.extra && e.extra.length ? `<span class="g-oalso"><em>${e.st === 'open' ? 'Also needs' : 'And'}:</em> ${e.extra.map(esc).join(' · ')}</span>` : '')
      + (techs.length ? `<span class="g-otech">${techs.map(X.techChip).join('')}</span>` : '') + '</li>';
  };
  X.creBody = c => {
    const d = X.data, you = d.you.power, L = (d.lore || {})[c.type];
    const big = Math.max(...c.fleets.map(f => f.power));
    let h = c.hostile ? X.bars(you, big, 'Biggest group', X.odds(big)[0] === 'o-lose' ? 'lv-fortify' : 'lv-watch') : '';
    h += `<div class="g-sub">Where</div><div class="g-sysc">${[...new Set(c.fleets.map(f => f.sys))].filter(s => d.sys.has(s)).map(s => `<button data-go="${s}">${esc(X.sname(s))}</button>`).join('')}</div>`;
    if (c.hostile && c.pools) h += X.fightGuide(c);
    if (L) {
      if (L.what) h += `<p class="g-one">${esc(L.what)}</p>`;
      if (L.options && L.options.length) {
        CRE = c;
        const ev = L.options.map(o => ({o, e: X.optCheck(o, c.type)})), RK = {open: 0, later: 1, used: 2, closed: 3};
        ev.sort((a, b) => ((b.e.mine || 0) - (a.e.mine || 0)) || RK[a.e.st] - RK[b.e.st]);
        const n = ev.filter(x => x.e.st === 'closed').length;
        h += `<div class="g-sub">What you can do with them${n ? `<small>${n} not possible for your empire</small>` : ''}</div><ul class="g-opts">${ev.map(({o, e}) => X.optRow(o, e)).join('')}</ul>`;
      }
      if (L.kill) h += `<div class="g-sub">If you kill them</div><ul class="g-opts"><li>${L.kill.gives ? `<span><em>You get:</em> ${esc(L.kill.gives)}</span>` : ''}${L.kill.risk ? `<span><em>Watch out:</em> ${esc(L.kill.risk)}</span>` : ''}</li></ul>`;
      if (L.quirk) h += `<p class="g-risk">${esc(L.quirk)}</p>`;
    } else h += `<p class="g-note">Options and events for this creature are still being looked up in the game files.</p>`;
    return h;
  };

  X.panel.gates = () => {
    const d = X.data, G2 = d.gates, N = G2.notes || {};
    const dist = i => d.jumps.has(i) ? d.jumps.get(i) : Infinity, away = n => n === Infinity ? 'no known way' : X.n(n, 'jump');
    const ev = d.evBy.get('voidworms'), worm = ev && (ev.spots || []).find(x => x.kind === 'worm') ? ev.spots.find(x => x.kind === 'worm').sys : null;
    const worms = d.wormPairs;
    let h = `<div class="g-gh worm">Wormholes <b>${worms.length}</b></div><p class="g-note">${esc(N.worm || '')}</p><ul class="g-gl2">${worms.map(w => `<li><b class="pnumb" title="The number on both ends on the map">${w.n}</b><button data-go="${w.a}">${esc(X.sname(w.a))}</button><i>⇄</i><button data-go="${w.b}">${esc(X.sname(w.b))}</button><em>${away(Math.min(dist(w.a), dist(w.b)))}</em>${[w.a, w.b].includes(worm) ? '<small>Voidworm home on the far side</small>' : ''}</li>`).join('')}</ul>`;
    h += `<div class="g-gh lg">L-Gates <b>${G2.lgate.length}</b></div><p class="g-note">${esc(N.lgate || '')}</p><ul class="g-gl2">${G2.lgate.sort((a, b) => (dist(a.sys) === dist(b.sys) ? 0 : dist(a.sys) - dist(b.sys))).map(g => `<li><button data-go="${g.sys}">${esc(X.sname(g.sys))}</button><small>${g.owner ? esc(X.empName(g.owner)) : 'unclaimed'}</small><em>${away(dist(g.sys))}</em></li>`).join('')}</ul>`;
    h += `<div class="g-gh gwy">Gateways <b>${G2.gateway.length}</b></div><p class="g-note">${esc(N.gateway || '')}</p><ul class="g-gl2">${G2.gateway.sort((a, b) => (dist(a.sys) === dist(b.sys) ? 0 : dist(a.sys) - dist(b.sys))).map(g => `<li><button data-go="${g.sys}">${esc(X.sname(g.sys))}</button><small>${esc(X.empName(g.o))}${g.ruined ? ' · ruined' : ''}</small><em>${away(dist(g.sys))}</em></li>`).join('')}</ul>`;
    h += `<div class="g-gh rl">Hyper Relays <b>${G2.relay.length}</b></div><p class="g-note">Relays next to each other are joined by thick teal relay lanes on the map; a relay with no relay next to it keeps its triangle.</p>`;
    return h;
  };

  X.panel.all = () => {
    const d = X.data, fp = d.fortplan, now = fp.sites.filter(x => x.when === 'now' && x.slot === 'free');
    const host = d.creatures.filter(c => c.hostile && c.fleets.some(f => (d.jumps.get(f.sys) || 99) <= 3));
    const good = d.megas.filter(m => m.verdict === 'good' && !X.isMe(m.o)).sort((a, b) => (d.jumps.get(a.sys) || 99) - (d.jumps.get(b.sys) || 99));
    const card = (lay, title, body) => `<button class="g-allc" data-layer="${lay}"><span>${title}</span>${body}<i>Open this layer →</i></button>`;
    return [
      card('threats', 'Threats', `<b>${d.levels.fortify.length} to fortify against · ${d.levels.watch.length} to watch</b><small>${esc(d.levels.fortify.map(b => b.label || b.name).join(', '))}</small>`),
      card('defence', 'Defence', `<b>Build ${now.length} fort${now.length === 1 ? '' : 's'} now</b><small>${now.map(x => esc(X.sname(x.sys))).join(' and ')} · ${fp.free} of your ${fp.cap} slots are free</small>`),
      card('politics', 'Politics', `<b>${d.pol.wars.length} wars · ${d.pol.plans.length} being planned</b><small>${d.pol.plans.map(p => esc(X.shortName(X.empName(p.a))) + ' → ' + esc(X.shortName(X.empName(p.b)))).join(' · ')}</small>`),
      card('megas', 'Megastructures', `<b>${good.length} worth it outside your space</b><small>${good.length ? 'Nearest: ' + good.slice(0, 2).map(m => esc(m.name)).join(', ') : 'None near you'}</small>`),
      ...(d.sci ? [card('science', 'Science', (l => `<b>${l.length} ${l.length === 1 ? 'thing' : 'things'} your science ships and labs can do now</b><small>${l.filter(f => f.w >= 3).slice(0, 3).map(f => esc(f.n)).join(', ')}</small>`)(d.sci.finds.filter(f => f.st === 'now' && !(f.trap && f.trap.skip)).sort((a, b) => b.w - a.w)))] : []),
      card('monsters', 'Monsters', `<b>${host.length} hostile within 3 jumps</b><small>${host.length ? host.map(c => esc(c.name)).join(', ') : 'Nothing hostile close by'}</small>`),
      card('gates', 'Gates', `<b>${d.gates.worm.length} wormholes · ${d.gates.lgate.length} L-Gates</b><small>${esc((d.gates.notes || {}).card || '')}</small>`),
      card('resources', 'Resources', `<b>What every system makes</b><small>Pick a resource to see who makes the most</small>`)
    ].join('');
  };

  /* clicks inside any panel or card: systems, routes, defence options, wars, megastructures, monsters, resources */
  X.wire = (el, ctl, api) => {
    el.addEventListener('click', e => {
      const tc = e.target.closest('[data-tech]');
      if (tc) { e.stopPropagation(); if (window.MF && MF.openTech) MF.openTech(tc.dataset.tech); return; }
      const go = e.target.closest('[data-go]');
      if (go) { e.stopPropagation(); return api.openSys(+go.dataset.go); }
      const rs = e.target.closest('[data-res]'); if (rs) return api.res(rs.dataset.res);
      const ly = e.target.closest('[data-layer]'); if (ly && api.layer) return api.layer(ly.dataset.layer);
      const mg = e.target.closest('[data-megaid]'); if (mg) { const m = X.data.megaById.get(+mg.dataset.megaid); return api.openSys(m.sys); }
      const df = e.target.closest('[data-defopt]'); if (df) { const sec = df.closest('[data-def]'); return api.def(sec.dataset.def, df.dataset.defopt, sec); }
      const th = e.target.closest('.g-thh'); if (th) { const sec = th.closest('[data-def]'); return api.def(sec.dataset.def, null, sec, true); }
      const wr = e.target.closest('.g-wh'); if (wr) return api.war(+wr.closest('[data-warn]').dataset.warn, wr.closest('[data-warn]'));
      const cr = e.target.closest('.g-mh'); if (cr) return api.cre(cr.closest('[data-cre]').dataset.cre, cr.closest('[data-cre]'));
      const dl = e.target.closest('.g-link[data-def]'); if (dl && api.gotoDef) return api.gotoDef(dl.dataset.def);
    });
  };
  /* fill every route box inside a container (moves and system cards) */
  X.fillRoutes = (el, ctl) => {
    el.querySelectorAll('[data-routeto]').forEach(b => { const r = X.route(+b.dataset.routeto); b.innerHTML = X.routeHtml(r) + `<button class="g-link" data-showroute="${b.dataset.routeto}">Show it on the map →</button>`; b._r = r; });
    el.querySelectorAll('[data-routefor]').forEach(b => { const m = X.data.moveBy.get(b.dataset.routefor); b.innerHTML = X.routeHtml(X.routeMany(m.route.to, m.route.war)); });
  };


  // ------------------------------------------------------------------ panels wired to the map (same in every layout)
  X.LDESC = {all: 'Everything on one map', threats: 'Who to fortify against, what to do about them, and what is coming',
    defence: 'Where to put forts: front lines, backups behind them, and what you can afford to give up',
    politics: 'Who is at war, who is getting ready for one, and who stands with whom', resources: 'What every system makes, colonies, stations and megastructures together',
    megas: 'Every megastructure in the galaxy and whether it pays for itself', monsters: 'Space creatures: how strong, where, and what you can do with them',
    science: 'What your science ships can do, what it pays, and what is worth it', gates: 'Wormholes, L-Gates, Gateways and Hyper Relays'};
  X.LICON = {
    all: '<path d="M-7-2L0-6 7-2 0 2z"/><path d="M-7 1.5L0 5.5 7 1.5" fill="none" stroke-width="1.8"/>',
    threats: '<circle r="6.5" fill="none" stroke-width="2"/><circle r="2.6"/>',
    defence: '<path d="M0-7L6-4.6V0c0 4-2.7 6.3-6 7.5C-3.3 6.3-6 4-6 0V-4.6z"/>',
    politics: '<path d="M-5.5-6L6 5.5M5.5-6L-6 5.5" fill="none" stroke-width="2.2" stroke-linecap="round"/><path d="M-7 3.5l3.5 3.5M7 3.5l-3.5 3.5" fill="none" stroke-width="2.2" stroke-linecap="round"/>',
    resources: '<path d="M0-7L6-1 0 7-6-1z"/>', megas: '<circle r="6" fill="none" stroke-width="2.4"/><circle r="2"/>',
    monsters: '<circle cx="0" cy="2.4" r="3.2"/><circle cx="-4.6" cy="-2" r="1.7"/><circle cx="-1.6" cy="-5" r="1.7"/><circle cx="1.6" cy="-5" r="1.7"/><circle cx="4.6" cy="-2" r="1.7"/>',
    science: '<path d="M-2.4-6.6h4.8M-1.5-6.4v3.6L-5.6 4.6c-.7 1.3.1 2.2 1.4 2.2h8.4c1.3 0 2.1-.9 1.4-2.2L1.5-2.8v-3.6" fill="none" stroke-width="1.9"/><path d="M-3.6 2.4h7.2l1.5 2.9c.3.6 0 .9-.6.9h-9c-.6 0-.9-.3-.6-.9z"/>',
    gates: '<circle r="6" fill="none" stroke-width="2" stroke-dasharray="3 2"/><circle r="2.2"/>'};
  X.licon = k => `<svg class="g-li" viewBox="-8 -8 16 16" aria-hidden="true">${X.LICON[k]}</svg>`;

  /* The three tabs: WHO · MOVES · COMING. tabsEl: where the tab buttons go (null = inside the container) */
  X.mountThreats = (box, map, api, startTab) => {
    const d = X.data;
    const near = d.levels.ignore.filter(b => !b.far), far = d.levels.ignore.filter(b => b.far);
    const doN = d.moves.filter(m => m.verdict === 'do').length, conN = d.moves.filter(m => m.verdict === 'consider').length;
    const coming = d.timeline.slice(1), anyEv = ['khan', 'raids', 'voidworms'].map(id => d.evBy.get(id)).filter(Boolean);
    const grp = (lv, name, list) => `<div class="wm-gh lv-${lv}"><span>${name}</span><b>${list.length}</b></div><ul class="g-rows">${list.map(b => X.boardRow(b)).join('')}</ul>`;
    box.innerHTML = `${api.tabsOutside ? '' : `<nav class="wm-tabs" role="tablist">
        <button role="tab" data-t="who"><b>WHO</b><small><em class="r">${d.levels.fortify.length}</em> fortify · <em class="g">${d.levels.watch.length}</em> watch</small></button>
        <button role="tab" data-t="moves"><b>MOVES</b><small><em class="s">${doN}</em> to do · ${conN} maybe</small></button>
        <button role="tab" data-t="coming"><b>COMING</b><small>${coming.length ? 'next: ' + esc(coming[0].date) : 'nothing dated'}</small></button></nav>`}
      <div class="wm-pane" data-p="who">${grp('fortify', 'Fortify against', d.levels.fortify)}${grp('watch', 'Watch', d.levels.watch)}${grp('ignore', 'Ignore', near)}
        <details class="wm-far"><summary>${far.length} more to ignore, all far away</summary><ul class="g-rows">${far.map(b => X.boardRow(b)).join('')}</ul></details></div>
      <div class="wm-pane" data-p="moves">${d.moves.map(m => `<section class="wm-mv vd-${m.verdict}" data-move="${m.id}"><button class="wm-mh">
          <span class="wm-when">${esc(m.when)}</span>${X.vchip(m.verdict)}<strong>${esc(m.title)}</strong><small>${esc(m.one)}</small></button><div class="wm-mb"></div></section>`).join('')}</div>
      <div class="wm-pane" data-p="coming"><ol class="wm-tl">${d.timeline.map((t, i) => `<li class="k-${t.kind}" data-tl="${i}"><button class="wm-th"><span class="wm-d">${esc(t.date)}</span><b>${esc(t.title)}</b>${t.note ? `<small>${esc(t.note)}</small>` : ''}</button><div class="wm-tb"></div></li>`).join('')}</ol>
        ${anyEv.length ? `<div class="wm-anyh">Could happen any year</div>
        <ul class="wm-any">${anyEv.map(e => `<li data-ev="${e.id}"><button class="wm-th"><b>${esc(e.title)}</b><small>${esc(e.odds || e.when)}</small></button><div class="wm-tb"></div></li>`).join('')}</ul>` : ''}</div>`;
    const closeAll = () => box.querySelectorAll('.open').forEach(x => { x.classList.remove('open'); const b = x.querySelector('.g-rb,.wm-mb,.wm-tb'); if (b) b.innerHTML = ''; });
    const tab = t => {
      (api.tabsOutside || box).querySelectorAll('[data-t]').forEach(b => b.classList.toggle('on', b.dataset.t === t));
      box.querySelectorAll('.wm-pane').forEach(p => p.classList.toggle('on', p.dataset.p === t));
    };
    const toggle = (node, body, html, sel) => {
      const was = node.classList.contains('open');
      closeAll(); if (api.shut) api.shut();
      if (was) { map.home(); return; }
      node.classList.add('open'); node.querySelector(body).innerHTML = html; X.fillRoutes(node, map);
      node.scrollIntoView({block: 'nearest', behavior: 'smooth'});
      map.show(sel);
    };
    const ctl = {
      tab: t => { closeAll(); if (api.shut) api.shut(); map.home(); tab(t); },
      openMove(id) { tab('moves'); const n = box.querySelector(`.wm-mv[data-move="${id}"]`), m = d.moveBy.get(id); if (!n.classList.contains('open')) toggle(n, '.wm-mb', X.moveBody(m), X.sel.move(m)); },
      openEv(id) { tab('coming'); const n = box.querySelector(`[data-ev="${id}"]`) || box.querySelector(`.wm-tl li[data-tl="${d.timeline.findIndex(t => t.ref === id)}"]`), e = d.evBy.get(id); if (n && !n.classList.contains('open')) toggle(n, '.wm-tb', X.evBody(e), X.sel.ev(e)); },
      openBoard(id) { const b = d.boardBy.get(id); if (!b) return; tab('who'); const row = box.querySelector(`.g-row[data-b="${b.id}"]`); if (row.closest('details')) row.closest('details').open = true; if (!row.classList.contains('open')) toggle(row, '.g-rb', X.boardBody(b), X.sel.board(b)); if (api.file && d.fileBy.has(String(id))) api.file(id); }
    };
    box._h = e => {
      const t = e.target.closest('[data-t]'); if (t && !api.tabsOutside) return ctl.tab(t.dataset.t);
      const lm = e.target.closest('.g-link[data-move]'); if (lm) return ctl.openMove(lm.dataset.move);
      const le = e.target.closest('.g-link[data-ev]'); if (le) return ctl.openEv(le.dataset.ev);
      const ld = e.target.closest('.g-link[data-def]'); if (ld) return api.gotoDef(ld.dataset.def);
      const rh = e.target.closest('.g-rh'); if (rh) return ctl.openBoard(rh.closest('.g-row').dataset.b);
      const mh = e.target.closest('.wm-mh'); if (mh) { const n = mh.closest('.wm-mv'), m = d.moveBy.get(n.dataset.move); return toggle(n, '.wm-mb', X.moveBody(m), X.sel.move(m)); }
      const th = e.target.closest('.wm-th'); if (th) {
        const li = th.closest('li');
        if (li.dataset.ev) { const ev = d.evBy.get(li.dataset.ev); return toggle(li, '.wm-tb', X.evBody(ev), X.sel.ev(ev)); }
        const t1 = d.timeline[+li.dataset.tl];
        if (t1.kind === 'news') return toggle(li, '.wm-tb', `<p class="g-one">${esc(t1.note)}</p>`, X.sel.news());
        if (d.moveBy.has(t1.ref)) { const m = d.moveBy.get(t1.ref); return toggle(li, '.wm-tb', X.moveBody(m), X.sel.move(m)); }
        const ev = d.evBy.get(t1.ref); return toggle(li, '.wm-tb', X.evBody(ev), X.sel.ev(ev));
      }
      return 'unhandled';
    };
    tab(startTab || 'who');
    return ctl;
  };

  /* one layer's panel in box; api.openSys(id) opens a system the layout's own way */
  X.mountLayer = (box, lay, map, api, arg) => {
    const d = X.data;
    if (!box._wired) {
      box._wired = true;
      box.addEventListener('click', e => {
        if (e.target.closest('[data-showroute]')) { const b = e.target.closest('[data-routeto]'); const i = +e.target.closest('[data-showroute]').dataset.showroute; return map.show({pin: i, route: X.route(i), focus: X.route(i).path}); }
        if (box._h && box._h(e) !== 'unhandled') return;
        const go = e.target.closest('[data-go]'); if (go) { e.stopPropagation(); return api.openSys(+go.dataset.go); }
        const fe = e.target.closest('[data-file]'); if (fe && api.file) return api.file(fe.dataset.file);
        if (box._h2) box._h2(e);
      });
    }
    box._h = null; box._h2 = null; X._polPick = null;
    X.sci.leave();
    map.layer(lay === 'threats' ? 'threats' : lay);
    if (lay === 'threats') return X.mountThreats(box, map, api, arg);
    if (lay === 'defence') {
      box.innerHTML = X.panel.defence(); map.show(X.sel.fortplan());
      const open = (id, opt, sec, toggleIt) => {
        const was = sec.classList.contains('open');
        box.querySelectorAll('.g-th.open').forEach(x => { x.classList.remove('open'); x.querySelector('.g-thb').innerHTML = ''; });
        if (toggleIt && was) { map.show(X.sel.fortplan()); return; }
        const t = d.defBy.get(id); opt = opt || (t.backup.length ? 'layered' : 'front');
        sec.classList.add('open'); sec.querySelector('.g-thb').innerHTML = X.defBody(t, opt);
        sec.scrollIntoView({block: 'nearest', behavior: 'smooth'});
        map.show(X.sel.def(t, opt));
      };
      box._h2 = e => {
        const df = e.target.closest('[data-defopt]'); if (df) { const sec = df.closest('[data-def]'); return open(sec.dataset.def, df.dataset.defopt, sec); }
        const th = e.target.closest('.g-thh'); if (th) { const sec = th.closest('[data-def]'); return open(sec.dataset.def, null, sec, true); }
      };
      if (arg) { const sec = box.querySelector(`[data-def="${arg}"]`); if (sec) open(arg, null, sec); }
      return;
    }
    if (lay === 'politics') {
      box.innerHTML = X.panel.politics(); map.clear(); map.fit(null);
      const Q = X.pol;
      const pick = (el, sel) => {
        const was = el.classList.contains('open');
        box.querySelectorAll('.open').forEach(x => x.classList.remove('open'));
        if (was) return map.clear();
        el.classList.add('open'); map.show(sel);
      };
      X._polPick = (kind, idx) => {
        if (kind === 'pact') {
          box.querySelectorAll('.open').forEach(x => x.classList.remove('open'));
          const p = Q.pacts[idx], cur = map.sel;
          return cur && cur.pactIdx === idx ? map.clear() : map.show(X.sel.pair(p.a, p.b, 'pact', idx));
        }
        const el = box.querySelector(kind === 'war' ? `[data-warn="${idx}"]` : `[data-plann="${idx}"]`);
        if (!el) return;
        if (!el.classList.contains('open')) el.querySelector('.g-wh') ? el.querySelector('.g-wh').click() : el.click();
        el.scrollIntoView({block: 'nearest', behavior: 'smooth'});
      };
      box._h2 = e => {
        const w = e.target.closest('[data-warn] > .g-wh'); if (w) { const sec = w.parentNode; return pick(sec, X.sel.war(d.pol.wars[+sec.dataset.warn])); }
        const pl = e.target.closest('[data-plann] > .g-wh'); if (pl) { const sec = pl.parentNode; return pick(sec, X.sel.plan(+sec.dataset.plann)); }
      };
      if (arg && arg.kind) X._polPick(arg.kind, arg.idx);
      return;
    }
    if (lay === 'resources') {
      const draw = k => { box.innerHTML = X.panel.resources(k); map.res(k); };
      draw(arg || map.resKey); map.clear();
      box._h2 = e => { const r = e.target.closest('[data-res]'); if (r) draw(r.dataset.res); };
      return;
    }
    if (lay === 'megas') { box.innerHTML = X.panel.megas(); map.clear(); box._h2 = e => { const m = e.target.closest('[data-megaid]'); if (m) api.openSys(d.megaById.get(+m.dataset.megaid).sys); }; return; }
    if (lay === 'monsters') {
      box.innerHTML = X.panel.monsters(); map.clear();
      box._h2 = e => {
        const h = e.target.closest('.g-mh'); if (!h) return;
        const li = h.closest('[data-cre]'), was = li.classList.contains('open'), c = d.creBy.get(li.dataset.cre);
        box.querySelectorAll('.g-mons li.open').forEach(x => { x.classList.remove('open'); x.querySelector('.g-mb').innerHTML = ''; });
        if (was) return map.clear();
        li.classList.add('open'); li.querySelector('.g-mb').innerHTML = X.creBody(c);
        const per = new Map(); for (const f of c.fleets) if (d.sys.has(f.sys)) per.set(f.sys, (per.get(f.sys) || 0) + f.power);
        map.show({pins: [...per].map(([s, p]) => ({sys: s, label: `${X.k(p)}`})), focus: [...per.keys()]});
      };
      if (arg) { const li = box.querySelector(`[data-cre="${arg}"] .g-mh`); if (li) li.click(); }
      return;
    }
    if (lay === 'science') return X.sci.mount(box, map, d, arg);
    if (lay === 'gates') { box.innerHTML = X.panel.gates(); map.clear(); return; }
    if (lay === 'all') { box.innerHTML = X.panel.all(); map.clear(); box._h2 = e => { const l = e.target.closest('[data-layer]'); if (l) api.layer(l.dataset.layer); }; return; }
  };
  /* a map click, read the same way in every layout */
  X.onPick = (map, api) => map.on('pick', t => {
    if (!t) return;
    if (t.kind === 'empire') return !X.isMe(t.id) && api.empire && api.empire(t.id);
    if (t.kind === 'war' || t.kind === 'plan' || t.kind === 'pact') return map.layerName === 'politics' && X._polPick ? X._polPick(t.kind, t.idx) : api.layerTo && api.layerTo('politics', {kind: t.kind, idx: t.idx});
    if (t.kind === 'cre' && api.cre) return api.cre(t.id, t.sys);
    if (t.kind === 'sci') return map.layerName === 'science' ? X.sci.open(t.id) : api.layer('science', t.id);
    if (t.sys != null) return api.openSys(t.sys);
  });

  // ------------------------------------------------------------------ view shell
  let builtFor = null;
  // the campaign and the empire on show: another one's open system means nothing here
  const whose = () => { const st = MF.S.st; return st.save.name.replace(/[^\\/]*$/, '') + '|' + (st.viewing ? st.viewing.country : ''); };
  X.view = render => {
    MF.views.map = {
      render(el) {
        // a new save or another "Other empires" setting: a fresh galaxy, but the reader stays where they were
        const other = builtFor && builtFor !== MF.S.st;
        if (other || ((X.data || X.err) && loadedMode !== X.mode())) {
          X.keepSci = whose() === X.lastWhose ? X.sci.state() : null; X.keep = X.lastLayer; X.keepSw = X.lastSw; X.keepSys = whose() === X.lastWhose ? X.lastSys : null; X.keepFile = whose() === X.lastWhose ? X.lastFile : null;
          X.reset(); el.dataset.built = '0'; if (other) builtFor = null;
        }
        if (X.err) { el.innerHTML = `<div class="g-load err"><b>The map could not be drawn</b><span>${esc(X.err)}</span></div>`; return; }
        if (!X.data) {
          el.innerHTML = '<div class="g-load">Loading the galaxy…</div>'; el.dataset.built = '0';
          X.load().then(() => MF.S.view === 'map' && MF.renderView('map', true), e => { X.err = e.message || String(e); loading = null; builtFor = MF.S.st; MF.S.view === 'map' && MF.renderView('map', true); });
          return;
        }
        if (el.dataset.built === '1') return;
        el.dataset.built = '1'; builtFor = MF.S.st; X.lastWhose = whose();
        if (X.life) X.life.abort();   // the last map's listeners on the page
        X.life = new AbortController();
        render(el, X.data);
      }
    };
  };
})();

/* C · RAIL + DRAWER: a rail of layers down the map's left edge; the panel follows the layer.
 * A system opens in a wide drawer along the bottom of the map: what it makes, its planets, and the way there side by side. */
(function () {
  'use strict';
  const X = window.GAL, esc = X.esc, MF = window.MF;
  // the layer and the two switches outlast a reload
  const remember = () => { MF.LS.map = Object.assign({layer: X.lastLayer}, X.lastSw); MF.saveLS(); if (MF.onMapNames) MF.onMapNames(); };
  // the History page's map goes by the same System names switch, and can turn it
  let built = null;
  MF.mapNames = () => !!(MF.LS.map || {}).names;
  MF.setMapNames = on => {
    if (built && built.el.isConnected && built.el.dataset.built === '1') { built.map.names(on); return; }
    MF.LS.map = Object.assign({}, MF.LS.map, {names: !!on});
    for (const sw of [X.lastSw, X.keepSw]) if (sw) sw.names = !!on;   // a map that is about to be built starts from these
    MF.saveLS();
    if (MF.onMapNames) MF.onMapNames();
  };
  X.view((el, d) => {
    el.innerHTML = `<div class="wm vc">
      <aside class="wm-side box"><div class="ttl"><span class="vc-t">THE GALAXY AND YOU</span></div>${MF.findBox('mq', 'system, empire or dig', 'Find a system, an empire, or something for your science ships', 'side')}<p class="vc-d"></p><div class="vc-body"></div></aside>
      <div class="vc-main"><nav class="vc-rail" role="tablist" aria-label="Map layers">${X.LAYERS.map(([k, n]) => `<button role="tab" data-l="${k}">${X.licon(k)}<span>${k === 'megas' ? 'Megas' : n}</span></button>`).join('')}</nav>
        <div class="vc-mapbox"><div class="vc-key"></div><div class="vc-mapin"><div class="wm-map"></div><section class="vc-drawer" hidden aria-label="System"><div class="vc-dh"></div><div class="vc-cin"></div></section><section class="box g-fc" hidden aria-label="Fallen empire"></section><section class="box sc-card" hidden aria-label="Find"></section></div></div></div></div>`;
    const body = el.querySelector('.vc-body'), drawer = el.querySelector('.vc-drawer'), cin = el.querySelector('.vc-cin'), dh = el.querySelector('.vc-dh'), card = el.querySelector('.g-fc');
    const map = X.map(el.querySelector('.wm-map'), {start: 'me', keyHost: el.querySelector('.vc-key'), inset: () => X.sci.inset() || {r: card.hidden ? 52 : card.offsetWidth + 34, b: drawer.hidden ? 0 : drawer.offsetHeight + 14}});
    let cur = null, threats = null, prev = null;
    let sciBack = null;   // the find or plan a system was opened over, back when that one closes
    const shutSci = () => { const s = X.sci.state(), at = map.view; if (X.sci.shut(true)) sciBack = Object.assign(s, {at}); else if (drawer.hidden && card.hidden) sciBack = null; };
    let under = null, own = null;   // the record a system was opened over, back when that one closes; what the open card or drawer itself put on the map
    const show = s => map.show(own = s);
    X.sci.leave(true);   // the layer of a map that is gone
    const api = {
      openSys(i) {
        shutSci();   // one side page at a time
        if (!card.hidden) { under = X.lastFile; card.hidden = true; } else if (drawer.hidden) { prev = map.sel; under = null; }
        X.lastSys = i; X.lastFile = null;
        cin.innerHTML = `<div class="g-card wide">${X.sysCard(i, {close: true, wide: true})}</div>`;
        dh.replaceChildren(cin.querySelector('.g-ch'));   /* the header stays put while the rest scrolls */
        drawer.hidden = false; cin.scrollTop = 0;
        X.fillRoutes(cin, map); show(X.sel.sys(i));
      },
      /* a fallen empire's record, on whatever layer you are */
      file(id) {
        const f = d.fileBy.get(String(id)); if (!f) return;
        shutSci();
        if (drawer.hidden && card.hidden) prev = map.sel;
        drawer.hidden = true; under = null; X.lastSys = null; X.lastFile = String(id);
        card.innerHTML = X.feCard(f); card.hidden = false;
        const pic = card.querySelector('.scene img');   // no such picture in this install: say so, as a planet does
        pic.addEventListener('error', () => { const no = document.createElement('div'); no.className = 'ph-none'; no.textContent = 'NO IMAGERY'; pic.replaceWith(no); });
        show(X.sel.file(f));
      },
      /* a find's card is about to open: a system or a record in its place goes */
      away() { if (drawer.hidden && card.hidden) return; drawer.hidden = card.hidden = true; under = null; X.lastSys = null; X.lastFile = null; },
      shut() { under = null; if (!card.hidden) { card.hidden = true; X.lastFile = null; } },
      layer: (k, arg) => setLayer(k, arg), layerTo: (k, arg) => setLayer(k, arg),
      gotoDef: id => setLayer('defence', id),
      empire: id => { if (cur !== 'threats' && d.fileBy.has(String(id))) return api.file(id); if (cur !== 'threats') setLayer('threats'); threats.openBoard(id); },
      cre: id => setLayer('monsters', id)
    };
    X.sci.wire(el.querySelector('.sc-card'), api);
    drawer.addEventListener('click', e => {
      if (e.target.closest('[data-close]')) return closeDrawer();
      const sr = e.target.closest('[data-showroute]'); if (sr) { const r = X.route(+sr.dataset.showroute); return show({pin: r.to, route: r, focus: r.path}); }
      const go = e.target.closest('[data-go]'); if (go) return api.openSys(+go.dataset.go);
      const fe = e.target.closest('[data-file]'); if (fe) return api.file(fe.dataset.file);
      const mg = e.target.closest('[data-megaid]'); if (mg) return setLayer('megas');
    });
    card.addEventListener('click', e => {
      if (e.target.closest('[data-close]')) return closeDrawer();
      const ft = e.target.closest('[data-ft]'); if (ft) {
        X.fileTab = ft.dataset.ft;
        card.querySelectorAll('[data-ft]').forEach(b => { b.classList.toggle('on', b === ft); b.setAttribute('aria-selected', b === ft); });
        return card.querySelectorAll('[data-side]').forEach(s => { s.hidden = s.dataset.side !== X.fileTab; });
      }
      const f = d.fileBy.get(X.lastFile), see = e.target.closest('[data-see]');
      if (see) return show(Object.assign(X.sel.file(f), {pin: +see.dataset.see, focus: [+see.dataset.see]}));
      const turn = e.target.closest('[data-turn]'); if (turn) {
        api.empire(turn.dataset.file);   // on Threats its row opens with it
        const b = card.querySelector(`[data-turn="${turn.dataset.turn}"]`); if (b) b.focus({preventScroll: true});
      }
    });
    function closeDrawer() {
      if (!drawer.hidden && under) return api.file(under);
      if (drawer.hidden && card.hidden) return;
      drawer.hidden = card.hidden = true; X.lastSys = null; X.lastFile = null;
      if (sciBack && cur === 'science') { const s = sciBack; sciBack = null; X.sci.again(s); return map.to(s.at); }
      if (map.sel === own) map.show(prev, true);   // unless something else has been picked since
    }
    // picking something else in the panel puts the record away
    el.querySelector('.wm-side').addEventListener('click', () => { if (!card.hidden && map.sel !== own) api.shut(); });
    document.addEventListener('keydown', e => { if (e.key === 'Escape' && !e.defaultPrevented && MF.S.view === 'map' && el.isConnected && !X.sci.shut()) closeDrawer(); }, {signal: X.life.signal});
    function setLayer(k, arg) {
      cur = k; X.lastLayer = k; X.lastSys = null; X.lastFile = null; remember();
      el.querySelectorAll('.vc-rail [data-l]').forEach(b => { b.classList.toggle('on', b.dataset.l === k); b.setAttribute('aria-selected', b.dataset.l === k); });
      el.querySelector('.vc-t').textContent = k === 'threats' ? 'THE GALAXY AND YOU' : X.LAYERS.find(l => l[0] === k)[1].toUpperCase();
      el.querySelector('.vc-d').textContent = X.LDESC[k];
      body.classList.toggle('thr', k === 'threats');
      drawer.hidden = card.hidden = true; under = null; body.scrollTop = 0;
      const r = X.mountLayer(body, k, map, api, arg);
      if (k === 'threats') { threats = r; map.home(); }
    }
    el.querySelector('.vc-rail').addEventListener('click', e => { const b = e.target.closest('[data-l]'); if (b) setLayer(b.dataset.l); });
    X.onPick(map, api);
    const was = MF.LS.map || {}, first = X.keep || was.layer, sw = X.keepSw || was;
    X.keep = null; X.keepSw = null; X.lastSw = {names: false, blocs: false};
    setLayer(X.LAYERS.some(l => l[0] === first) ? first : 'threats');
    if (sw.names) map.names(true);
    if (sw.blocs) map.blocs(true);
    X.onSwitch = remember; built = {el, map}; remember();

    // find: any system on this map, your colonies by name, and every empire you know by name
    const planet = c => ((d.sxBy.get(c.sys) || {}).pl || []).filter(p => p.pop);
    const places = d.systems.map(s => ({n: s.n, sys: s.id, o: s.o, t: `System · ${X.jumpsTxt(s.id) || 'no way there'}`}))
      .concat(d.colonies.flatMap(c => planet(c).filter(p => p.n !== X.sname(c.sys)).map(p => ({n: p.n, sys: c.sys, o: X.ME, t: `Your colony · ${X.sname(c.sys)}`}))))
      .concat(Object.entries(d.empires).filter(([, e]) => !/^(Hidden|Unidentified) empire$/.test(e.name)).map(([id, e]) => ({n: e.name, emp: id, o: id, t: X.isMe(id) ? 'You' : 'Empire'})))
      .concat(X.sci.finds(d))
      .filter(x => x.n);
    MF.wireFind(el.querySelector('#mq'), {
      none: 'NOTHING ON THE MAP MATCHES',
      search: v => MF.match(places, v, x => x.n),
      row: x => x.sci ? `<i class="fsw none"></i><span class="nm">${esc(x.n)}</span><small>${esc(x.t)}</small>` : `<i class="fsw${x.o == null ? ' none' : ''}"${x.o == null ? '' : ` style="background:${X.rgb(x.o)}"`}></i><span class="nm">${esc(x.n)}</span><small>${esc(x.t)}</small>`,
      pick: x => {
        if (x.sci) return cur === 'science' ? X.sci.open(x.sci) : setLayer('science', x.sci);
        if (x.emp == null) return api.openSys(x.sys);
        if (d.boardBy.has(x.emp)) return api.empire(x.emp);
        drawer.hidden = card.hidden = true; under = null; X.lastSys = null; X.lastFile = null;
        map.show(X.sel.group([x.emp]));   // you, and the few that aren't on the threat list
      }
    });
    const at = X.keepSys; X.keepSys = null;
    if (at != null && d.sys.has(at)) requestAnimationFrame(() => el.dataset.built === '1' && api.openSys(at));
    const sci = X.keepSci; X.keepSci = null;
    if (sci && cur === 'science') X.sci.again(sci);
    const was2 = X.keepFile; X.keepFile = null;
    if (was2 != null && d.fileBy.has(was2)) requestAnimationFrame(() => el.dataset.built === '1' && api.file(was2));
  });
})();
