/* History, part one: what happened and when, as far as you may know it, and the words for it.
 * The server tells the facts (/api/history/story: the recorded saves and the game's own event log);
 * stage.js draws them. Years are numbers (2264.43), empires are ids as text.
 *
 *   MF.hist.load()            -> the story, fetched again when a save or a recording changed it
 *   MF.hist.at(key, id, y)    -> a figure from the save closest to y, or null when none is near
 *   MF.hist.events(), wars(), chapters(id), headline(event) ...
 *
 * Wire control's "Other empires" applies to the past too: with your intel only, a figure shows
 * from the dates your intel reached it, and empires you haven't met stay unnamed. */
(function () {
  'use strict';
  const MF = window.MF, A = window.Overseer, esc = A.esc;
  const N = MF.hist = {d: null};

  // ------------------------------------------------------------------ dates and numbers
  const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const yr = N.yr = d => { const [y, m, t] = d.split('.').map(Number); return y + (m - 1) / 12 + (t - 1) / 360; };
  N.monthOf = y => { const a = Math.floor(y + 1e-6); return `${MON[Math.min(11, Math.max(0, Math.floor((y - a) * 12 + 1e-4)))]} ${a}`; };
  N.date = d => { const [y, m, t] = d.split('.'); return `${+t} ${MON[m - 1]} ${y}`; };
  const f = N.f = v => {
    if (v == null) return '–';
    const s = Math.abs(v) >= 1000 ? A.short(v) : Math.abs(v) >= 100 || Number.isInteger(v) ? String(Math.round(v)) : String(Math.round(v * 10) / 10);
    return s.replace('-', '−');
  };
  N.ord = n => n + (n % 100 > 10 && n % 100 < 14 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] || 'th');
  N.pct = (a, b) => { const n = a ? Math.round((b / a - 1) * 100) : 0; return a ? `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n)}%` : ''; };
  const NUM = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve'];
  const num = n => NUM[n] || f(n);
  const many = (n, one, more) => `${num(n)} ${n === 1 ? one : more || one + 's'}`;
  const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
  const list = l => (l.length > 1 ? `${l.slice(0, -1).join(', ')} and ${l[l.length - 1]}` : l[0] || '');

  // ------------------------------------------------------------------ the measures
  // [key, name, the intel their figure needs (empires.js), counted in steps]
  const K = N.K = [
    ['pops', 'Pops', 'pops'], ['power', 'Fleet power', 'power'], ['econ', 'Economy', 'res'], ['tech', 'Research', 'res'],
    ['systems', 'Systems', null, 1], ['colonies', 'Colonies', 'cols', 1], ['size', 'Empire size', 'size'], ['score', 'Victory score', 'res']
  ];
  const kOf = k => K.find(q => q[0] === k);
  N.kname = k => kOf(k)[1];
  N.steps = k => !!kOf(k)[3];
  const need = N.need = k => (kOf(k)[2] ? MF.intelNeed(kOf(k)[2]) : 0);

  // ------------------------------------------------------------------ loading
  const memo = new Map();
  const mode = N.mode = () => MF.pref('intel');
  // seen: the systems you know, for the two settings that hide some (from the Map page's own data)
  let asked = null, sighted = null, seen = null;

  /* The story for the save on the page, with the systems you know in it. `key` changes with the save, the empire and
     every recording. Nothing on the page changes until N.use() takes it. */
  const get = (url, bad) => fetch(url, {cache: 'no-store'}).then(r => r.json().then(j => { if (!r.ok) throw new Error(j.error || r.status); return j; })).catch(e => { bad(); throw e; });
  N.load = key => {
    const m = mode();
    if (!asked || asked.key !== key) {
      const mine = asked = {key};
      mine.p = get('/api/history/story', () => { if (asked === mine) asked = null; }).then(prep);
    }
    if (m !== 'all' && (!sighted || sighted.key !== key || sighted.mode !== m)) {
      const mine = sighted = {key, mode: m};
      mine.p = get('/api/map?view=' + m, () => { if (sighted === mine) sighted = null; }).then(j => new Set((j.systems || []).map(s => String(s.id))));
    }
    return Promise.all([asked.p, m === 'all' ? null : sighted.p]).then(([d, ids]) => ({d, ids}));
  };
  N.use = got => { N.d = got.d; seen = got.ids && {ids: got.ids}; memo.clear(); };
  const knownSystem = N.knownSystem = s => mode() === 'all' || !!(seen && seen.ids.has(s));

  function prep(j) {
    const d = {me: String(j.me), dates: j.dates, Y: j.dates.map(yr), E: {}, stars: j.stars, recording: j.recording, switched_off: j.switched_off, own_intel: j.own_intel !== false, recorded: j.recorded, gaps: j.gaps.map(t => t.map(String)), systems: j.systems};
    for (const [i, e] of Object.entries(j.empires)) {
      d.E[i] = Object.assign(e, {i, b: e.born ? yr(e.born) : null, x: e.gone ? yr(e.gone) : null, regular: e.kind === 'default' || e.kind === 'awakened_fallen_empire', asleep: e.kind === 'fallen_empire'});
    }
    d.ev = j.events.map((e, i) => Object.assign(e, {i, y: yr(e.d), who: (e.who || []).map(String), sys: e.sys == null ? null : String(e.sys)}));
    d.wars = j.wars.map((w, i) => {
      const a0 = w.s ? yr(w.s) : null, last = w.seen ? yr(w.seen) : null, now = d.Y[d.Y.length - 1];
      return Object.assign(w, {
        i, a: w.a.map(String), d: w.d.map(String), win: w.win == null ? null : String(w.win), lost: (w.lost || []).map(String),
        gains: (w.gains || []).map(g => Object.assign(g, {to: String(g.to), from: String(g.from)})),
        a0, b0: w.e ? yr(w.e) : w.res === 'on' ? now : Math.min(now, Math.max((a0 || 0) + 1, last || 0))
      });
    });
    // a campaign starts on the first date anybody logged
    d.y1 = d.Y[d.Y.length - 1];
    d.y0 = Math.floor(Math.min(d.Y[0], ...d.ev.slice(0, 1).map(e => e.y), ...(d.ev.length ? [2200] : [])) + 1e-6);
    d.wide = Math.max(d.y1, d.y0 + 1);   // the chart is never narrower than a year
    return d;
  }

  // ------------------------------------------------------------------ who is who, as far as you know
  const known = N.known = i => { const e = N.d.E[i]; return !!e && (i === N.d.me || mode() === 'all' || (mode() === 'intel' && e.met)); };
  const name = N.name = i => (known(i) ? N.d.E[i].name : mode() === 'off' ? 'another empire' : 'an unidentified empire');
  N.plain = t => t.replace(/\{(\d+)\}/g, (m, i) => name(i)).replace(/^an(other)? /, m => cap(m));
  N.rich = t => esc(t).replace(/\{(\d+)\}/g, (m, i, at) => {
    const s = at === 0 ? cap(name(i)) : name(i);
    return known(i) && N.d.E[i].regular ? `<button class="hy-n" data-pick="${i}">${esc(s)}</button>` : esc(s);
  });
  N.flagSrc = i => (i === N.d.me && A.flag()) || `/gfx/flags/${i}.png?v=${encodeURIComponent(((MF.S.st && MF.S.st.art) || {}).fv || '')}`;
  N.hasFlag = i => known(i) && N.d.E[i].here;
  N.flag = (i, px, cls) => {
    const st = `width:${px}px;height:${px}px`;
    return N.hasFlag(i) ? `<img class="efg ${cls || ''}" src="${N.flagSrc(i)}" style="${st}" alt="" draggable="false">`
      : known(i) ? `<span class="efg hy-gone ${cls || ''}" style="${st};--c:rgb(${N.d.E[i].color.join(',')})" title="No longer in the game"></span>`
        : `<span class="efg none ${cls || ''}" style="${st}" aria-hidden="true">?</span>`;
  };
  // the empires with a turn of their own; a fallen one joins them when it wakes up
  N.regular = () => { const k = 'reg' + mode(); if (!memo.has(k)) memo.set(k, Object.keys(N.d.E).filter(i => N.d.E[i].regular && known(i))); return memo.get(k); };
  N.asleep = () => Object.keys(N.d.E).filter(i => N.d.E[i].asleep && known(i));

  // ------------------------------------------------------------------ figures
  // a save this many years away still says something about a date
  const NEAR = N.NEAR = 3;
  /* One empire's points for a measure: {y, v}, one for every save that has it (and that your intel reached). */
  const series = N.series = (k, i) => {
    const q = `${k}|${i}|${mode()}`;
    if (memo.has(q)) return memo.get(q);
    const e = N.d.E[i], v = (e && e[k]) || [], n = need(k), all = i === N.d.me || mode() === 'all';
    const p = !known(i) ? [] : v.map((x, t) => ({y: N.d.Y[t], v: x, t})).filter(x => x.v != null && (all || (e.intel && e.intel[x.t] != null && e.intel[x.t] >= n)));
    memo.set(q, p);
    return p;
  };
  const dead = (i, y) => { const e = N.d.E[i]; return !e || (e.x != null && y >= e.x - 0.001) || (e.b != null && y < e.b - 0.01); };
  // what the closest save says
  const near = (p, y, most) => { let b = null; for (const q of p) if (!b || Math.abs(q.y - y) < Math.abs(b.y - y)) b = q; return b && Math.abs(b.y - y) <= (most || NEAR) ? b.v : null; };
  const at = N.at = (k, i, y) => (dead(i, y) ? null : near(series(k, i), y));
  // how it changed in the ten years before a date, when saves within a year of both ends say so
  N.decade = (k, i, y) => {
    const p = series(k, i), a = near(p, y - 10, 1), b = near(p, y, 1);
    return a && b != null && !dead(i, y) ? N.pct(a, b) : '';
  };
  // where its line is, on the way between two saves
  N.lineAt = (k, i, y) => {
    const p = series(k, i);
    if (!p.length || dead(i, y) || y < p[0].y - 0.01) return null;
    let a = p[0];
    for (const q of p) {
      if (q.y > y) return N.steps(k) && q.y - a.y <= NEAR ? a.v : a.v + (q.v - a.v) * Math.max(0, (y - a.y) / (q.y - a.y || 1));
      a = q;
    }
    return y > a.y + 0.6 ? null : a.v;
  };
  /* The figure as text: what a save close by says, or, on a long stretch without saves (drawn dotted), about where
     the line is. '' when neither can be told. */
  N.reading = (k, i, y) => {
    const p = series(k, i), n = p.findIndex(q => q.y > y), a = p[n - 1], b = p[n];
    if (a && b && b.y - a.y > NEAR && y - a.y > 0.5 && b.y - y > 0.5 && !dead(i, y)) return `≈${f(Math.round(N.lineAt(k, i, y)))}`;
    const v = at(k, i, y);
    return v == null ? '' : f(v);
  };
  // everyone in order: by where they stand at a date, or by the best they ever reached
  N.order = (k, y, o) => {
    o = o || {};
    const pool = o.asleep ? N.regular().concat(N.asleep()) : N.regular();
    const v = i => (o.peak ? Math.max(0, ...series(k, i).map(q => q.v)) : at(k, i, y));
    return pool.map(i => ({i, v: v(i)})).filter(q => q.v != null && (!o.peak || q.v > 0)).sort((a, b) => b.v - a.v);
  };

  // ------------------------------------------------------------------ borders
  /* The save whose borders stand for a date: the last one before it, or one that follows within a year when that is closer. */
  const saveAt = N.saveAt = y => {
    const Y = N.d.Y;
    let n = 0;
    while (n + 1 < Y.length && Y[n + 1] <= y + 0.003) n++;
    return n + 1 < Y.length && Y[n + 1] - y < Math.abs(y - Y[n]) && Y[n + 1] - y <= 1 ? n + 1 : n;
  };
  const owners = N.owners = t => {
    const q = `own|${t}|${mode()}|${seen ? 1 : 0}`;
    if (memo.has(q)) return memo.get(q);
    const o = {};
    for (const s in N.d.systems) {
      if (!knownSystem(s)) continue;
      let w = null;
      for (const [from, id] of N.d.systems[s]) { if (from > t) break; w = id; }
      if (w != null) o[s] = String(w);
    }
    memo.set(q, o);
    return o;
  };

  // ------------------------------------------------------------------ wars and events you know of
  const mineIn = w => w.a.concat(w.d).includes(N.d.me);
  const sides = w => w.a.concat(w.d);
  N.mineIn = mineIn; N.sides = sides;
  N.wars = () => {
    const q = 'wars' + mode();
    if (!memo.has(q)) memo.set(q, N.d.wars.filter(w => w.a0 != null && (mineIn(w) || (known(w.a[0]) && known(w.d[0])))));
    return memo.get(q);
  };
  N.war = i => N.wars().find(w => w.i === i);
  N.mine = e => e.who.includes(N.d.me);
  N.events = () => {
    const q = 'ev' + mode();
    if (!memo.has(q)) memo.set(q, N.d.ev.filter(e => N.mine(e) || (e.who.every(known) && (mode() !== 'off' || !e.who.length))));
    return memo.get(q);
  };
  N.place = e => (e.sys != null && knownSystem(e.sys) && N.d.stars[e.sys] ? N.d.stars[e.sys] : null);

  N.length = w => { const y = w.b0 - w.a0; return y >= 2 ? `${Math.floor(y)} years` : `${Math.max(1, Math.round(y * 12))} ${Math.round(y * 12) <= 1 ? 'month' : 'months'}`; };
  // a figure the save has, but your intel didn't reach
  const hidden = (k, i, t) => { const e = N.d.E[i]; return !!e && (e[k] || [])[t] != null && !series(k, i).some(q => q.t === t); };
  // figures before and after a war: undefined without a save from around then, null when the empire was gone, 'hid' beyond your intel
  const before = w => { const l = N.d.Y.filter(y => y <= w.a0 + 0.006 && w.a0 - y <= NEAR); return l.length ? N.d.Y.indexOf(l[l.length - 1]) : -1; };
  const after = w => N.d.Y.findIndex(y => y >= w.b0 - 0.006 && y - w.b0 <= NEAR);
  N.around = w => [before(w), after(w)];
  N.warFig = (k, i, w) => N.around(w).map(t => {
    if (t < 0) return undefined;
    if (hidden(k, i, t)) return 'hid';
    // the figure of that very save, or none: one from the other side of the war would be wrong
    const q = series(k, i).find(z => z.t === t);
    return q ? q.v : dead(i, N.d.Y[t]) ? null : 'na';
  });

  // ------------------------------------------------------------------ headlines
  const MEGA = [[/dyson_swarm/, 'Dyson swarm'], [/dyson/, 'Dyson sphere'], [/ring_world/, 'ring world'], [/arc_furnace/, 'arc furnace'], [/spy_orb/, 'sentry array'],
    [/think_tank/, 'science nexus'], [/matter_decompressor/, 'matter decompressor'], [/mega_art/, 'mega art installation'], [/strategic_coordination/, 'strategic coordination center'],
    [/interstellar_assembly/, 'interstellar assembly'], [/mega_shipyard/, 'mega shipyard'], [/quantum_catapult/, 'quantum catapult'], [/grand_archive/, 'grand archive']];
  const mega = e => (MEGA.find(m => m[0].test(e.what)) || [0, 'megastructure'])[1];
  const an = s => (/^[aeiou]/i.test(s) ? 'an ' : 'a ') + s;
  const CRISIS = {
    great_khan: ['The Great Khan rises', 'The marauders unite under one leader.'], gray_tempest: ['The Gray Tempest breaks out', 'Nanites pour out of the L-Cluster.'],
    formless: ['The Formless arrive', ''], voidworm_plague: ['The voidworm plague spreads', ''], unbidden: ['The Unbidden break through', 'They come from another dimension.'],
    kaleidoscope: ['The Kaleidoscope appears', ''], become_the_crisis: ['An empire turns on the whole galaxy', 'It has set out to become the crisis.'],
    prethoryn_sourge: ['The Prethoryn Scourge arrives', 'A swarm from beyond the galaxy.'], contingency: ['The Contingency awakens', 'Ancient machines set out to end all life.'],
    cetana: ['Cetana, the Synthetic Queen, rises', ''], war_in_heaven: ['War in Heaven', 'Two awakened empires fight over the galaxy.'],
    heirs_khan_ascendant: ['The Khan’s heirs ascend', ''], nexus_storm: ['A Nexus Storm forms', '']
  };
  const ASC = {
    synthesization_regular: 'synthetic', cyberization_regular: 'cybernetic', cyberization_assimilator: 'cybernetic', psionic_regular: 'psionic', biomorphosis_regular: 'genetic',
    modularity: 'modularity', nanotech: 'nanotech', virtuality: 'virtuality'
  };
  const SOLO = {
    custodian: 'becomes Galactic Custodian', emperor: 'founds the Galactic Imperium', heaven_won: 'wins the War in Heaven', galaxy_destroyed: 'destroys the galaxy',
    end_of_the_cycle: 'brings on the End of the Cycle', homeworld_lost: 'loses its homeworld', shroud: 'breaches the Shroud', enclave: 'destroys an enclave',
    homeworld: 'finds its lost homeworld', purge: 'begins a purge'
  };
  // the same event always gets the same wording
  const pick = (e, l) => l[[...e.d].reduce((a, c) => a + c.charCodeAt(0), 0) % l.length];
  const now = (k, i) => { const p = series(k, i); return p.length && N.d.E[i].here ? p[p.length - 1].v : null; };
  const holds = i => { const n = now('systems', i); return n ? `{${i}} holds ${many(n, 'system')} today.` : ''; };

  /* An event as a headline and a line below it. Empires are {id}: see plain() and rich(). */
  N.headline = e => {
    const [a, b] = e.who.map(i => `{${i}}`), p = N.place(e), at0 = p ? p[0] : '', w = e.war == null ? null : N.d.wars[e.war];
    switch (e.k) {
      case 'war': { const n = w ? sides(w).length : 2; return [`${a} goes to war with ${b}`, n > 2 ? `${cap(num(n))} empires are in it.` : '']; }
      case 'warend': return warEnd(e, w, a, b);
      case 'rebellion': return b ? [pick(e, [`${b} breaks from ${a}`, `Revolt splits ${a}: ${b} is born`]), [at0 && `The rising began at ${at0}.`, holds(e.who[1])].filter(Boolean).join(' ')]
        : [pick(e, [`Rebels rise against ${a}`, `Revolt shakes ${a}`]), at0 ? `The rising began at ${at0}.` : ''];
      case 'broke': return e.n >= 3 ? [pick(e, [`${a} is broke, again and again`, `Empty coffers in ${a}`, `${a} lives beyond its means`]), `It ran a deficit ${e.n} times between ${e.d.slice(0, 4)} and ${e.until.slice(0, 4)}.`]
        : [`${a} runs out of money`, e.n > 1 ? (e.until.slice(0, 4) === e.d.slice(0, 4) ? 'Twice that year.' : `And again in ${e.until.slice(0, 4)}.`) : ''];
      case 'vassal': return [pick(e, [`${b} bows to ${a}`, `${a} takes ${b} as a subject`]), ''];
      case 'federation': return [`${e.what ? `The ${e.what.replace(/^The /, '')}` : 'A federation'} is founded`, e.who.length > 1 ? `Its founders: ${list(e.who.map(i => `{${i}}`))}.` : `Founded by ${a}.`];
      case 'community': return ['The Galactic Community is founded', 'The galaxy’s empires sit in one chamber for the first time.'];
      case 'market': return ['The galactic market opens', 'Empires can now trade every resource in one place.'];
      case 'mega': return [e.first ? `${a} builds the galaxy’s first ${mega(e)}` : `${a} builds ${an(mega(e))}`, at0 ? `It stands at ${at0}.` : ''];
      case 'ascension': return e.what === 'evopred_absorb' ? [`${a} absorbs another species`, ''] : [e.what === 'synthesization_regular' ? `${a} leaves flesh behind` : `${a} ascends`, `It completed its ${ASC[e.what] || ''} ascension.`.replace('  ', ' ')];
      case 'awakening': return [`${a} awakens`, 'A fallen empire stirs after ages of sleep.'];
      case 'birth': return [`${a} joins the galaxy`, holds(e.who[0])];
      case 'fall': return [`${a} is gone`, `Last seen in ${e.until.slice(0, 4)}, missing by ${e.d.slice(0, 4)}.`];
      case 'crisis': return CRISIS[e.what] || ['A crisis begins', ''];
      case 'leviathan': return [e.n > 1 ? `${a} hunts guardians` : `${a} brings down a guardian`, e.n > 1 ? `${e.n} kills by ${e.until.slice(0, 4)}.` : ''];
      case 'planet_destroyed': { const what = at0 || mode() === 'all' || N.mine(e) ? e.what : ''; return [`${a} destroys a world`, what || at0 ? `${what || 'It'} ${what && at0 ? `at ${at0} ` : ''}is no more.` : '']; }
      default: return [`${a} ${SOLO[e.k] || 'makes history'}`, at0 ? `At ${at0}.` : ''];
    }
  };
  // what a war moved between its two sides, seen from the side that gained the most
  const spoils = w => {
    const by = {};
    w.gains.forEach(g => { const q = by[w.a.includes(g.to) ? 'a' : 'd'] = by[w.a.includes(g.to) ? 'a' : 'd'] || {n: 0, col: [], to: g.to}; q.n += g.systems; if (mode() === 'all' || mineIn(w)) q.col.push(...(g.colonies || [])); });
    return Object.values(by).sort((x, y) => y.n - x.n)[0] || null;
  };
  N.spoils = spoils;
  const names3 = l => (l.length > 4 ? `${l.slice(0, 3).join(', ')} and ${l.length - 3} more` : list(l));
  const loot = q => `${many(q.n, 'system')}${q.col.length ? ` and ${many(q.col.length, 'colony', 'colonies')}` : ''}`;
  function warEnd(e, w, a, b) {
    const len = w.a0 == null ? '' : N.length(w), q = spoils(w);
    if (w.fell && w.win) return [`${b} is no more`, `${a} finished it off${len ? ` after ${len} of war` : ''}.`];
    if (w.res === 'won') return w.subject ? [`${a} beats ${b} into submission`, len ? `${cap(len)} of war end with a new subject.` : ''] : [`${a} wins its war with ${b}`, len ? `It took ${len}.` : ''];
    if (q && q.n) { const from = w.a.includes(q.to) ? w.d[0] : w.a[0]; return [q.col.length ? `{${q.to}} takes ${q.col[0]} from {${from}}` : `{${q.to}} takes ${many(q.n, 'system')} from {${from}}`, `The treaty after ${len} hands over ${loot(q)}.`]; }
    return [`${a} and ${b} make peace`, len ? `The war lasted ${len}, and nobody won it.` : ''];
  }
  N.bad = e => ['broke', 'rebellion', 'fall', 'purge', 'homeworld_lost', 'planet_destroyed', 'crisis', 'galaxy_destroyed', 'enclave'].includes(e.k) || (e.k === 'warend' && !!N.d.wars[e.war].fell);

  // how much an event matters: what playback stops for, and what makes the news
  const WEIGHT = {crisis: 60, awakening: 55, galaxy_destroyed: 90, heaven_won: 50, community: 40, emperor: 45, custodian: 34, rebellion: 30, fall: 26, federation: 22, homeworld_lost: 26, planet_destroyed: 30,
    ascension: 20, vassal: 14, market: 15, birth: 11, homeworld: 14, end_of_the_cycle: 50};
  N.weight = e => {
    const w = e.war == null ? null : N.d.wars[e.war];
    const v = e.k === 'warend' ? (w.fell ? 34 : w.subject ? 24 : 18) : e.k === 'war' ? 12 : e.k === 'mega' ? (e.first ? 16 : 6) : e.k === 'broke' ? 10 + Math.min(12, e.n || 0) : WEIGHT[e.k] || 4;
    return v + (N.mine(e) && e.lv === 1 ? 50 : 0) - (e.lv - 1) * 8;
  };

  // ------------------------------------------------------------------ a war in words
  const RES = {peace: 'NO WINNER', on: 'STILL ON', unknown: 'END NOT ON RECORD'};
  N.result = w => { const q = spoils(w); return w.res === 'won' ? 'WON' : w.res === 'peace' && q && q.n ? 'PEACE, WITH GAINS' : RES[w.res]; };
  N.warText = w => {
    const len = N.length(w), q = spoils(w), me = N.d.me, col = q && q.col.length ? `: ${names3(q.col)}` : '';
    const got = !q || !q.n ? '' : q.to === me || (w.a.includes(me) ? w.a : w.d.includes(me) ? w.d : []).includes(q.to) ? `gave you ${loot(q)}${col}` : mineIn(w) ? `cost you ${loot(q)}${col}` : `gave {${q.to}} ${loot(q)}`;
    if (w.res === 'on') return `Fighting for ${len} so far.`;
    if (w.res === 'unknown') return `The saves don’t say how it ended.`;
    if (w.res === 'peace') return got ? `The treaty after ${len} ${got}.` : `It ended after ${len}, and nobody won it.`;
    const loser = w.lost[0];
    return `{${w.win}} won after ${len}.${w.fell ? ` That was the end of {${loser}}.` : w.subject ? ' The loser became a subject.' : got ? ` It ${got}.` : ''}`;
  };
  const ORD = ['', 'first ', 'second ', 'third ', 'fourth ', 'fifth ', 'sixth ', 'seventh ', 'eighth ', 'ninth '];
  // which war between the same two empires it is, when there were several
  const nth = w => { const p = [w.a[0], w.d[0]], l = N.wars().filter(q => p.includes(q.a[0]) && p.includes(q.d[0])).sort((x, y) => x.a0 - y.a0); return l.length > 1 ? ORD[l.indexOf(w) + 1] || '' : ''; };
  N.warName = w => { const [a, b] = [w.a[0], w.d[0]], me = N.d.me; return a === me || b === me ? `The ${nth(w)}war with ${name(a === me ? b : a)}` : `${cap(name(a))} against ${name(b)}`; };

  // ------------------------------------------------------------------ one empire's story in chapters
  /* One sentence about an event, told by `id`. */
  function say(e, id) {
    const o = e.who.find(i => i !== id), O = o ? `{${o}}` : 'an unknown enemy', y = e.d.slice(0, 4), w = e.war == null ? null : N.d.wars[e.war], p = N.place(e), at0 = p ? ` at ${p[0]}` : '';
    switch (e.k) {
      case 'war': {
        if (!w) return '';
        const att = w.a.includes(id), foes = (att ? w.d : w.a).filter(i => known(i) || i === o).slice(0, 3).map(i => `{${i}}`);
        const lost = w.res === 'unknown' ? ' How that war ended isn’t on record.' : '';
        return (att ? `In ${y} it went to war with ${list(foes)}.` : `In ${y} ${list(foes)} attacked.`) + lost;
      }
      case 'warend': return sayEnd(e, w, id, O, y);
      case 'rebellion': return e.who[1] === id ? `It was born on ${N.date(e.d)}, when rebels${at0} threw off ${O}.` : e.who[1] ? `In ${y} rebels${at0} broke away and founded ${O}.` : `In ${y} rebels rose${at0}. They won no state of their own.`;
      case 'broke': return e.n >= 3 ? `Money ran short: ${num(e.n)} deficits between ${y} and ${e.until.slice(0, 4)}.` : `In ${y} it ran out of money.`;
      case 'vassal': return e.who[0] === id ? `${O} became its subject in ${y}.` : `In ${y} it became a subject of ${O}.`;
      case 'mega': return e.first ? `In ${y} it built the galaxy’s first ${mega(e)}${at0}.` : '';
      case 'federation': return `In ${y} it helped to found ${e.what ? `the ${e.what.replace(/^The /, '')}` : 'a federation'}.`;
      case 'ascension': return e.what === 'evopred_absorb' ? '' : `In ${y} it completed its ${ASC[e.what] || ''} ascension.`.replace('  ', ' ');
      case 'awakening': return `In ${y} it woke up after ages of sleep.`;
      case 'birth': return `It joined the galaxy in ${y}.`;
      case 'fall': return `By ${y} it was gone.`;
      case 'leviathan': return `In ${y} it brought down a guardian.`;
      default: return SOLO[e.k] ? `In ${y} it ${SOLO[e.k].replace(/^\w+/, v => ({becomes: 'became', founds: 'founded', wins: 'won', destroys: 'destroyed', brings: 'brought', loses: 'lost', breaches: 'breached', finds: 'found', begins: 'began'}[v] || v))}.` : '';
    }
  }
  function sayEnd(e, w, id, O, y) {
    const L = w.a0 == null ? '' : ` after ${N.length(w)}`, q = spoils(w), side = w.a.includes(id) ? w.a : w.d;
    if (w.res === 'won') {
      const won = e.who[0] === id || (side.includes(w.win) && w.win !== id);
      if (w.fell) return won ? `In ${y} it finished off ${O}${L}.` : `In ${y} ${O} won the last war, and it was no more.`;
      if (won) return `In ${y} it beat ${O}${L}${w.subject ? ' and made it a subject' : ''}.`;
      return w.subject ? `It lost in ${y}${L}, and bowed to ${O}.` : `It lost to ${O} in ${y}${L}.`;
    }
    if (!q || !q.n) return `Peace came in ${y}${L}, and nobody had won.`;
    if (side.includes(q.to)) {
      // what the treaty did to its people, when saves from both sides of it say so
      const t = N.saveAt(w.b0 - 0.02), u = after(w), p0 = at('pops', id, N.d.Y[t]), p1 = u < 0 ? null : at('pops', id, N.d.Y[u]);
      const jump = q.to === id && p0 && p1 && p1 / p0 > 1.2 && N.d.Y[u] - N.d.Y[t] < 2 ? `, and its people went from ${f(p0)} to ${f(p1)}` : '';
      return `The war ended on ${N.date(e.d)}${L}. The treaty handed over ${loot(q)}${q.col.length > 1 ? `, ${q.col[0]} among them` : ''}${jump}.`;
    }
    return `In ${y},${L}, peace cost it ${loot(q)}, to ${O}.`;
  }

  /* A chapter closes when a war starts or ends, a revolt splits the empire, or it gains a master. */
  N.chapters = id => {
    const q = `ch|${id}|${mode()}`;
    if (!memo.has(q)) memo.set(q, chapters(id));
    return memo.get(q);
  };
  function chapters(id) {
    const d = N.d, e = d.E[id], me = id === d.me, all = N.events();
    const start = e.b == null ? d.y0 : e.b, end = e.x == null ? d.y1 : e.x;
    const ev = all.filter(x => x.who.includes(id) && x.lv < 3);
    const com = me && all.find(x => x.k === 'community');
    const cut = [start, end];
    ev.forEach(x => { if (['war', 'warend', 'vassal', 'rebellion'].includes(x.k) && x.y > start + 0.1 && x.y < end - 0.1) cut.push(x.y); });
    if (com && com.y > start + 1 && com.y < end - 1) cut.push(com.y);
    const at0 = [...new Set(cut)].sort((a, b) => a - b), C = [];
    for (let i = 1; i < at0.length; i++) C.push([at0[i - 1], at0[i]]);
    if (!C.length) C.push([start, Math.max(end, start + 0.1)]);
    // a chapter that is too short joins its shorter neighbour; your own wars keep theirs
    const min = Math.max(5, (end - start) / 7);
    for (let i = 0; i < C.length && C.length > 1;) {
      if (C[i][1] - C[i][0] >= min || (me && C[i][1] - C[i][0] > 1.5)) { i++; continue; }
      const len = n => (C[n] ? C[n][1] - C[n][0] : Infinity), j = len(i - 1) <= len(i + 1) ? i - 1 : i, a = Math.max(0, Math.min(j, C.length - 2));
      C.splice(a, 2, [C[a][0], C[a + 1][1]]);
      i = 0;
    }
    const out = C.map(([a, z], n) => chapter(id, a, z, n, C.length, ev, com));
    // several wars with the same enemy are counted
    out.forEach((c, n) => { if (c.war) c.title = `The ${nth(c.war)}war with ${name(c.foe)}${out.slice(0, n).some(x => x.war === c.war) ? ' goes on' : ''}`; });
    return out;
  }
  function chapter(id, a, z, n, count, ev, com) {
    const d = N.d, me = id === d.me, last = n === count - 1, foeOf = w => (w.a.includes(id) ? w.d : w.a)[0];
    const E = ev.filter(x => x.y >= a - 0.02 && (last ? x.y <= z + 0.02 : x.y < z - 0.02));
    const wars = N.wars().filter(w => sides(w).includes(id) && w.a0 < z - 0.1 && w.b0 > a + 0.1);
    const master = N.events().filter(x => x.y <= a + 0.1 && x.who[1] === id && (x.k === 'vassal' || (x.k === 'warend' && d.wars[x.war].subject))).pop();
    const split = E.find(x => x.k === 'rebellion' && x.who[0] === id && x.who[1]), born = E.find(x => x.k === 'rebellion' && x.who[1] === id);
    const fought = wars.reduce((t, w) => t + Math.min(z, w.b0) - Math.max(a, w.a0), 0) / Math.max(0.1, z - a), gone = d.E[id].x != null && last;
    const years = Math.round(z - a);
    let title, foe = null, war = null;
    if (born) title = 'Born in revolt';
    else if (gone) title = 'The last years';
    else if (split) title = 'The empire splits';
    else if (wars.length && fought > 0.5) { foe = wars.length === 1 ? foeOf(wars[0]) : null; war = foe ? wars[0] : null; title = foe ? `The war with ${name(foe)}` : 'Years of war'; }
    else if (master && d.E[id].x == null) title = `Under ${name(master.who[0])}`;
    else if (n === 0) title = wars.length ? 'The early years' : 'The quiet years';
    else if (wars.length) {
      // counted from what this chapter tells: a war that ends it belongs to the next
      const over = E.filter(x => x.k === 'warend').map(x => d.wars[x.war]).filter(w => w.res === 'won' && sides(w).includes(id)), won = over.filter(w => (w.a.includes(w.win) ? w.a : w.d).includes(id)).length, lost = over.length - won;
      title = !over.length ? 'An uneasy peace' : won && lost ? 'Fortunes of war' : `${won === 1 || lost === 1 ? 'A war' : `${cap(num(won || lost))} wars`} ${won ? 'won' : 'lost'}`;
    }
    else if (com && Math.abs(a - com.y) < 0.1) title = 'The age of the Community';
    else title = years < 1 ? 'A short peace' : years === 1 ? 'A year of peace' : `${cap(num(years))} years of peace`;

    const seen1 = new Set(), said = E.slice().sort((x, y) => x.y - y.y || (y.k === 'birth') - (x.k === 'birth')).map(x => say(x, id)).filter(s => s && !seen1.has(s) && seen1.add(s));
    const P = [], first = n === 0 && !born && d.E[id].b == null;
    if (first) {
      const s0 = series('systems', id).find(q => q.y - a < 1);
      said.unshift(!me ? 'It was there from the start.' : s0 ? `It set out in ${Math.floor(a)} with ${many(s0.v, 'system')}.` : `It set out in ${Math.floor(a)}.`);
    }
    if (said.length) P.push(said.join(' '));
    const g = grown(id, a, z, last);
    if (g && !(me && last && E.some(x => x.k === 'warend' && spoils(d.wars[x.war])))) P.push(g);
    if (!P.length) P.push(me ? 'Nothing worth a headline happened to you.' : 'Nothing worth a headline happened to it.');
    // a quiet chapter says what the rest of the galaxy was up to
    const far = E.length < 3 && z - a > 8 ? N.events().filter(x => x.lv === 1 && !x.who.includes(id) && x.y >= a && x.y < z).sort((x, y) => N.weight(y) - N.weight(x)).slice(0, 2).sort((x, y) => x.y - y.y) : [];
    return {a, z, title, p: P, far, foe, war};
  }
  // how it grew in those years, from the save closest to their start to the last one in them
  function grown(id, a, z, last) {
    const inside = k => { const l = series(k, id).filter(p => p.y <= z + (last ? 0.01 : 0)), before1 = l.filter(p => p.y <= a).pop(); return l.filter(p => p.y > a || (p === before1 && a - p.y <= NEAR)); };
    const s = inside('systems'), p = inside('pops');
    if (s.length < 2) return '';
    const [u, v] = [s[0].v, s[s.length - 1].v], pops = p.length ? p[p.length - 1] : null;
    const line = v > u ? `It grew from ${many(u, 'system')} to ${num(v)}` : v < u ? `It shrank from ${many(u, 'system')} to ${num(v)}` : `Its borders held at ${many(v, 'system')}`;
    return `${line}${pops ? `, with ${f(pops.v)} pops by ${Math.floor(pops.y)}` : ''}.`;
  }

  // ------------------------------------------------------------------ marks, cut like the app's own glyphs
  const I = {
    war: 'M12 1l2.6 6.2L21 4.9l-2.3 6.4L23 14l-6.2 1.6.2 6.4-5-4-5 4 .3-6.4L1 14l4.3-2.7L3 4.9l6.4 2.3z',
    warend: 'M12 1.8l3.1 6.7 7.3.9-5.4 5 1.5 7.2L12 18l-6.5 3.6L7 14.4l-5.4-5 7.3-.9z',
    peace: 'M3 6.5h18v4H3zM3 13.5h18v4H3z',
    rebellion: 'M10.3 22v-8.2L4 7.5V2h3.2v4.2L12 11l4.8-4.8V2H20v5.5l-6.3 6.3V22z',
    broke: 'M2 3.5h7v5h5v5h5v3.5h3L17.5 23 13 17h2.8v-.3h-5v-5h-5v-5H2z',
    vassal: 'M1.5 5h9.5v3H4.5v8H11v3H1.5zM13 5h9.5v14H13v-3h6.5V8H13zM7 10.5h10v3H7z',
    federation: 'M8 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zm0 2.6a2.9 2.9 0 1 0 0 5.8 2.9 2.9 0 0 0 0-5.8zM16 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zm0 2.6a2.9 2.9 0 1 0 0 5.8 2.9 2.9 0 0 0 0-5.8zM12 10.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zm0 2.6a2.9 2.9 0 1 0 0 5.8 2.9 2.9 0 0 0 0-5.8z',
    birth: 'M4 17.5a8 8 0 0 1 16 0zM1.5 19.3h21v2.5h-21zM10.8 2h2.4v5h-2.4zM3 6.8l1.7-1.7 3.5 3.5-1.7 1.7zM21 6.8l-1.7-1.7-3.5 3.5 1.7 1.7z',
    fall: 'M5 2.2l7 7 7-7L21.8 5l-7 7 7 7-2.8 2.8-7-7-7 7L2.2 19l7-7-7-7z',
    mega: 'M12 1.5a10.5 10.5 0 1 1 0 21 10.5 10.5 0 0 1 0-21zm0 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15zM12 8.2a3.8 3.8 0 1 1 0 7.6 3.8 3.8 0 0 1 0-7.6z',
    community: 'M12 1.5l10.5 5.3V9h-21V6.8zM4 10.3h3.2v7.5H4zM10.4 10.3h3.2v7.5h-3.2zM16.8 10.3H20v7.5h-3.2zM1.5 19h21v3h-21z',
    market: 'M11 2h2v2.2h8v2.2h-1.3L23 14a4 4 0 0 1-8 0l3-7.6h-5V19h5v3H6v-3h5V6.4H6L9 14a4 4 0 0 1-8 0l3.3-7.6H3V4.2h8z',
    ascension: 'M12 2l9 9-2.6 2.6L12 7.2l-6.4 6.4L3 11zM12 10.5l9 9-2.6 2.6L12 15.7l-6.4 6.4L3 19.5z',
    crisis: 'M12 1.5c5.3 0 8.7 3.4 8.7 8 0 3.2-1.6 5-3.2 6.2V21h-3v-3h-1.5v3h-2v-3H9.5v3h-3v-5.3C4.9 14.5 3.3 12.7 3.3 9.5c0-4.6 3.4-8 8.7-8zM8.3 8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4zm7.4 0a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4z',
    leviathan: 'M3 2c3 5 3.5 11 1.5 19C1.5 14 1.5 8 3 2zM10.5 2c3 5 3.5 12 1.5 20-3-7-3-13-1.5-20zM18.5 2c3 5 3.5 11 1.5 19-3-7-3-13-1.5-19z',
    colony: 'M3 16.5a9 9 0 0 1 18 0zM2 18.5h20V21H2z'
  };
  const ALIAS = {purge: 'crisis', galaxy_destroyed: 'crisis', homeworld_lost: 'fall', planet_destroyed: 'fall', enclave: 'fall', homeworld: 'colony', awakening: 'birth', custodian: 'community',
    emperor: 'community', heaven_won: 'warend', end_of_the_cycle: 'crisis', shroud: 'ascension'};
  const markOf = e => { const w = e.war == null ? null : N.d.wars[e.war]; return e.k === 'warend' ? (w.fell ? 'fall' : w.res === 'peace' && !(spoils(w) || {}).n ? 'peace' : 'warend') : e.k; };
  N.iconPath = k => I[k] || I[ALIAS[k]] || I.mega;
  N.markPath = e => N.iconPath(markOf(e));
  N.icon = k => `<svg class="g hy-g" viewBox="0 0 24 24" aria-hidden="true"><path fill-rule="evenodd" d="${N.iconPath(k)}"/></svg>`;
  N.mark = e => N.icon(markOf(e));
})();
