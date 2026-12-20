/* Stellaris Overseer: the page's link to the local server.
 *
 * Polls /api/poll; when a new save has been loaded it fetches /api/state and /api/techtree,
 * hands the tree to TT.load() and tells the views. Also: the save list (/api/saves,
 * /api/select), the export text for Copy brief (/api/export) and the URLs of game art
 * (/gfx/...), which the server reads from the game install.
 *
 *   Overseer.state()             -> the full state ({save, report, next, art, gen, ...}) or null
 *   Overseer.on('state'|'status'|'poll', cb) -> subscribe; returns an unsubscribe function
 *   Overseer.updateStatus()      -> Promise: new versions, the update setting, an install's progress
 *   Overseer.updateAct('check'|'install'|'mode'|'seen', body) -> Promise: the update status after it
 *   Overseer.status()            -> {loading, error, pinned}
 *   Overseer.saves()             -> Promise<{pinned, saves:[{name, path, modified, size}]}>
 *   Overseer.selectSave(path)    -> Promise; null = follow the newest save
 *   Overseer.selectEmpire(id)    -> Promise; show the save from that country's side; null = the save's own player
 *   Overseer.exportText(sections, 'md'|'json') -> Promise<string>
 *   Overseer.copyText(text)      -> Promise; clipboard copy
 *   Overseer.alerts(state)       -> [{lv, text, act, target}] the "needs attention" list, worst first
 *   Overseer.gfx(kind, key)      -> URL of game art for that key, or null when the game has none
 *   Overseer.techIcon(tech)      -> URL of a tech's icon, or null
 */
(function () {
  'use strict';

  // ---------------------------------------------------------------- numbers
  // (+ 0 turns a rounded -0 into 0, so an empty fleet list never reads "−0")
  const num = (v, d = 1) => v == null ? '–' : (Math.round(v * 10 ** d) / 10 ** d + 0).toLocaleString('en-US');
  function short(v) {
    if (v == null) return '–';
    const a = Math.abs(v);
    if (a >= 1e6) return (v / 1e6).toFixed(a >= 1e7 ? 0 : 1) + 'M';
    if (a >= 1e5) return Math.round(v / 1e3) + 'k';
    if (a >= 1e4) return (v / 1e3).toFixed(1) + 'k';
    if (a >= 100) return Math.round(v).toLocaleString('en-US');
    return num(v);
  }
  const signed = (v, f = short) => v == null ? '–' : (v > 0 ? '+' : v < 0 ? '−' : '±') + f(Math.abs(v));
  const clamp = x => Math.max(0, Math.min(1, x || 0));
  const pct = (a, b) => a != null && b ? Math.round(a / b * 100) + '%' : '–';
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'}[c]));
  const NOT_FOUND = 'not found in save';

  // ---------------------------------------------------------------- domain helpers
  const RESEARCH = ['physics_research', 'society_research', 'engineering_research'];
  const stabLevel = s => s == null ? 'info' : s < 25 ? 'critical' : s < 50 ? 'warning' : 'good';
  const named = x => x ? x.name : '–';

  // Pops in jobs without fixed positions (civilian, servant, purging, ...), naming those jobs.
  function catchAll(p) {
    // working catch-all jobs only: purge and the *_unemployment jobs are counted apart
    const js = (p.jobs || []).filter(j => j.unlimited && j.filled > 0 && j.job.key !== 'purge' && !/_unemployment$/.test(j.job.key)).sort((a, b) => b.filled - a.filled);
    return {pops: p.civilians || 0, names: js.map(j => j.job.name), jobs: js};
  }
  // Jobs with a fixed number of positions: filled / available.
  function jobsTotals(p) {
    let filled = 0, avail = 0;
    for (const j of p.jobs || []) if (!j.unlimited) { filled += j.filled || 0; avail += j.available || 0; }
    return {filled, avail};
  }
  // [[Named, n], ...] or [Named, ...] -> [{name, key, count}, ...] biggest first
  function countNamed(list) {
    const m = new Map();
    for (const it of list || []) {
      const [x, c] = Array.isArray(it) ? [it[0], it[1]] : [it, 1];
      const k = x.name;
      const cur = m.get(k) || {name: k, key: x.key, count: 0};
      cur.count += c; m.set(k, cur);
    }
    return [...m.values()].sort((a, b) => b.count - a.count);
  }
  const researchNet = (st, area) => { const r = ((st.report.economy || {}).resources || []).find(x => x.key === area + '_research'); return r ? r.net : null; };

  // "Needs attention". act: 'planet:<i>' | 'res:<key>' | 'view:<name>' | null
  // Each rule is one the game itself treats as a problem (common/alerts.txt and
  // common/defines), worded with the save's own numbers. `why` is the one-line reason.
  //   stockpile empty and falling ........ alert_resource_shortage (HIGH)       -> critical
  //   stockpile runs out soon ............. alert_negative_income ("Low Stockpile") -> serious <= 6 months, warning <= 24
  //   war exhaustion 100% ................. alert_high_war_exhaustion (HIGH), WAR_EXHAUSTION_HIGH_THRESHOLD = 1.0
  //   stability < 25 ...................... alert_low_stability, LOW_PLANET_STABILITY = 25
  //   stability < 50 ...................... BASE_PLANET_STABILITY = 50: below it, jobs produce less
  //   crime >= 50 ......................... HIGH_PLANET_CRIME = 50
  //   housing / amenities short ........... both lower stability (the game's stability text)
  //   nothing researched .................. alert_<area>_research
  //   empty jobs while pops are civilians . jobs standing empty that idle pops could fill
  // Not raised: a slow drain with years of stock left, pops being purged (a choice
  // you made), and small numbers of civilians.
  function alerts(st) {
    const r = st.report, out = [], e = r.economy || {};
    // within a level: grouped by section in this order, then worst first inside a section
    let sec = 0;
    const push = (lv, text, why, act, sort = 0, more = '') => out.push({lv, text, why, act, sort, sec, more});
    if (r.header.version_mismatch) push('warning', `Save is from ${r.header.game_version}; game files are ${r.header.installed_game_version || '?'}`, 'Names, costs and effects come from your installed game and may not match this save');

    sec++;
    // ---- resources
    for (const x of e.resources || []) {
      if (RESEARCH.includes(x.key) || x.net == null || x.net >= 0) continue;
      const stock = x.stockpile || 0, act = 'res:' + x.key;
      if (stock <= 0) { push('critical', `${x.name} shortage: ${signed(x.net)} a month, nothing stored`, 'An empty stockpile with negative income hits the whole empire until it is fixed', act, x.net); continue; }
      const months = stock / -x.net;
      if (months <= 24) push(months <= 6 ? 'serious' : 'warning', `${x.name} runs out in ${months < 1 ? 'under a month' : `~${Math.round(months)} months`}`, `${signed(x.net)} a month against ${short(stock)} stored`, act, months);
    }

    sec++;
    // ---- wars you are in
    const me = r.header.player_country;
    for (const w of ((r.empires || {}).wars || [])) {
      if (!w.involves_you) continue;
      const att = (w.attackers || []).some(x => x.id === me);
      const ex = att ? w.attacker_exhaustion : w.defender_exhaustion;
      if (ex == null) continue;
      if (ex >= 1) push('critical', `${w.name}: war exhaustion ${Math.round(ex * 100)}%`, 'At 100% the enemy can force a status-quo peace on you', 'view:empires', -ex);
      else if (ex >= 0.75) push('warning', `${w.name}: war exhaustion ${Math.round(ex * 100)}%`, 'At 100% the enemy can force a status-quo peace on you', 'view:empires', -ex);
    }

    sec++;
    // ---- research
    for (const a of st.next.areas) if (!a.researching) push('warning', `${a.name}: nothing being researched`, 'Research points this month are going nowhere', 'view:research');

    sec++;
    // ---- capacity
    if (e.naval_capacity_max != null && e.naval_capacity_used > e.naval_capacity_max) push('warning', `Over naval capacity: ${num(e.naval_capacity_used, 0)} of ${num(e.naval_capacity_max, 0)}`, 'Every ship over the cap raises fleet upkeep', 'view:military');
    if (e.starbase_capacity_max != null && e.starbase_capacity_used > e.starbase_capacity_max) push('warning', `Over starbase capacity: ${num(e.starbase_capacity_used, 0)} of ${num(e.starbase_capacity_max, 0)}`, 'Upgraded starbases over the cap cost extra upkeep', 'view:military');

    sec++;
    // ---- colonies: collected per rule, merged into one line when three or more share it
    const per = {};
    // label: the line for one colony; tag: the short form used when lines are merged
    const hit = (rule, lv, p, i, val, label, tag) => (per[rule] = per[rule] || {lv, list: []}).list.push({p, i, val, label, tag});
    (r.planets || []).forEach((p, i) => {
      if (p.stability != null && p.stability < 25) hit('stab25', 'serious', p, i, p.stability, `stability ${num(p.stability, 0)}`, num(p.stability, 0));
      else if (p.stability != null && p.stability < 50) hit('stab50', 'warning', p, i, p.stability, `stability ${num(p.stability, 0)}`, num(p.stability, 0));
      if (p.crime != null && p.crime >= 50) hit('crime', 'warning', p, i, -p.crime, `crime ${num(p.crime, 0)}`, num(p.crime, 0));
      if (p.free_housing != null && p.free_housing < 0) hit('housing', 'warning', p, i, p.free_housing, `${short(-p.free_housing)} housing short`, '−' + short(-p.free_housing));
      if (p.free_amenities != null && p.free_amenities < 0) hit('amen', 'warning', p, i, p.free_amenities, `${short(-p.free_amenities)} amenities short`, '−' + short(-p.free_amenities));
      const idle = (p.civilians || 0) + (p.unemployed || 0);
      const open = (p.jobs || []).reduce((s, j) => s + (!j.unlimited && j.available != null ? Math.max(0, j.available - (j.filled || 0)) : 0), 0);
      const could = Math.min(idle, open);
      if (p.pops && could / p.pops >= 0.05) hit('empty', 'warning', p, i, -could, `${short(open)} jobs empty, ${short(idle)} pops idle`, '');
    });
    const RULES = {
      stab25: ['Low stability', 'Under 25: the game\'s own low-stability alert, with unrest and revolt risk'],
      stab50: ['Stability under 50', 'Below 50, jobs on the colony produce less; above it they produce more'],
      crime: ['High crime', 'Crime of 50 or more is the game\'s high-crime level and lowers stability'],
      housing: ['Housing short', 'Overcrowding lowers stability and slows pop growth'],
      amen: ['Amenities short', 'Missing amenities lower stability'],
      empty: ['Jobs standing empty', 'Pops sit in Civilian or unemployment while paying jobs on the same colony stay open'],
    };
    for (const [rule, g] of Object.entries(per)) {
      const [title, why] = RULES[rule];
      const l = g.list.sort((a, b) => a.val - b.val);
      if (l.length < 3) for (const x of l) push(g.lv, `${x.p.name}: ${x.label}`, why, 'planet:' + x.i, x.val);
      else push(g.lv, `${title} on ${l.length} colonies: ${l.slice(0, 3).map(x => x.tag ? `${x.p.name} ${x.tag}` : x.p.name).join(' · ')}${l.length > 3 ? ` +${l.length - 3}` : ''}`, why, 'planet:' + l[0].i, l[0].val, l.map(x => `${x.p.name}: ${x.label}`).join('\n'));
    }

    sec++;
    // ---- factions: the game's approval levels, and what they do to members' happiness
    const pp = r.people;
    if (pp) {
      const R = pp.rules || {}, lines = [R.approval_very_low, R.approval_low, R.approval_high, R.approval_very_high].filter(x => x != null);
      // a whole percent that never contradicts its level: 59.99% sits below 60%
      const ap = a => { const r1 = Math.round(a * 100); return (lines.some(l => (a < l) !== (r1 / 100 < l)) ? Math.floor(a * 100) : r1) + '%'; };
      const WORD = {very_low: 'very low', low: 'low'};
      for (const f of pp.factions || []) {
        if (f.approval == null || !WORD[f.band]) continue;
        const under = f.band === 'very_low' ? R.approval_very_low : R.approval_low;
        const hap = f.member_happiness != null ? `${f.member_happiness > 0 ? '+' : '−'}${Math.round(Math.abs(f.member_happiness) * 100)}% happiness` : 'less happiness';
        const who = f.members != null ? `its ${short(f.members)} members get ${hap}` : `its members get ${hap}`;
        const why = `${WORD[f.band][0].toUpperCase() + WORD[f.band].slice(1)} approval (under ${Math.round(under * 100)}%): ${who}, which lowers stability where they live`;
        // suppressing a faction is a choice: a note, not a warning
        if (f.suppressed) push('info', `You suppress the ${f.name}: approval ${ap(f.approval)}`, why, 'people', f.approval);
        else push(f.band === 'very_low' ? 'serious' : 'warning', `${f.name}: approval ${ap(f.approval)}`, why, 'people', f.approval);
      }
    }

    sec++;
    // the version note repeats the warning at the top
    const notes = (r.notes || []).concat(st.next.notes || []).filter((x, i, a) => a.indexOf(x) === i)
      .filter(x => !(r.header.version_mismatch && x.startsWith('Save was written by ')));
    for (const n of notes) push('info', n);
    const rank = {critical: 0, serious: 1, warning: 2, info: 3};
    return out.sort((a, b) => rank[a.lv] - rank[b.lv] || a.sec - b.sec || a.sort - b.sort).map(a => ({...a, target: parseAct(a.act)}));
  }
  function parseAct(act) {
    if (!act) return null;
    const [kind, arg] = act.split(/:(.*)/s);
    if (kind === 'planet') return {view: 'planets', planet: +arg};
    if (kind === 'res') return {view: 'economy', resource: arg};
    if (kind === 'view') return {view: arg};
    if (kind === 'people') return {view: 'planets', ptab: 'people'};
    if (kind === 'tech') return {view: 'techtree', tech: arg};
    return null;
  }

  // ---------------------------------------------------------------- game art (from the server)
  let state = null, artSets = {};
  const art = () => (state && state.art) || {};
  function indexArt(st) {
    artSets = {};
    const ix = (st.art && st.art.index) || {};
    for (const k of Object.keys(ix)) artSets[k] = new Set(ix[k]);
  }
  const gfx = (cat, key) => key && artSets[cat] && artSets[cat].has(key)
    ? `/gfx/${cat}/${encodeURIComponent(key)}.png?v=${encodeURIComponent(art().v || '')}` : null;
  const techIcon = t => t && t.icon != null ? `/gfx/tech/${encodeURIComponent(t.key)}.png?v=${encodeURIComponent(art().v || '')}` : null;
  const flag = () => art().flag ? `/gfx/flag.png?g=${state.gen}` : null;
  const emblem = () => art().emblem ? `/gfx/emblem.png?g=${state.gen}` : null;
  const banner = () => art().banner ? `/gfx/banner.png?g=${state.gen}` : null;
  const flagColors = () => art().flag_colors || [];
  const planetArt = p => p && p.class ? (gfx('planet_scenes', p.class.key) || gfx('planets', p.class.key)) : null;

  // ---------------------------------------------------------------- live state
  let status = {loading: null, error: null, pinned: null};
  let gen = 0;
  const subs = {state: new Set(), status: new Set(), poll: new Set()};
  const emit = (ev, v) => subs[ev].forEach(cb => { try { cb(v); } catch (e) { console.error(e); } });
  function setStatus(s) {
    const next = {...status, ...s};
    if (next.loading === status.loading && next.error === status.error && next.pinned === status.pinned) return;
    status = next; emit('status', {...status});
  }
  const LOST = 'Lost contact with the Stellaris Overseer program. Is it still running?';

  async function getJSON(url, opts) {
    const r = await fetch(url, opts);
    if (!r.ok) throw new Error(`${url}: ${r.status}`);
    return r.json();
  }
  // the poll gives up on an answer that never comes (a server that went away
  // without closing the connection) and tries again
  async function getPoll() {
    const ac = new AbortController(), t = setTimeout(() => ac.abort(), 8000);
    try {
      const r = await fetch('/api/poll', {signal: ac.signal});
      if (!r.ok) throw new Error(`/api/poll: ${r.status}`);
      return await r.json();
    } finally { clearTimeout(t); }
  }
  async function pull() {
    const [st, tree] = await Promise.all([getJSON('/api/state'), getJSON('/api/techtree')]);
    if (!st || !st.gen || st.gen === gen) return;
    if (window.TT) TT.load(tree);
    state = st; gen = st.gen; indexArt(st);
    emit('state', st);
  }
  let pollT = null, polling = false;
  // the program's version, and where an update is: an install ends with the server
  // restarting as the new version, and the page then reloads into it
  let version = null, phase = 'idle';
  const UPDATING = new Set(['download', 'verify', 'install', 'restart']);
  async function poll() {
    clearTimeout(pollT);
    if (polling) return;
    polling = true;
    try {
      const p = await getPoll();
      if (p.version && version && p.version !== version) {
        location.reload();
        return;
      }
      version = p.version || version;
      phase = (p.upd && p.upd.phase) || 'idle';
      emit('poll', p);
      setStatus({loading: p.loading, error: p.error, pinned: p.pinned});
      if (p.gen && p.gen !== gen) await pull();
    } catch (e) {
      setStatus(phase === 'install' || phase === 'restart' ? {loading: 'Starting the new version', error: null} : {loading: null, error: LOST});
    } finally {
      polling = false;
      pollT = setTimeout(poll, UPDATING.has(phase) ? 700 : 2000);
    }
  }

  const updateStatus = () => getJSON('/api/update');
  async function updateAct(what, body) {
    const r = await fetch('/api/update/' + what, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body || {})});
    const j = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(j.error || `${what}: ${r.status}`);
    clearTimeout(pollT); pollT = setTimeout(poll, 300);
    return j;
  }

  async function selectSave(path) {
    setStatus({loading: path ? 'Loading the chosen save' : 'Loading the newest save', error: null, pinned: path || null});
    try {
      await getJSON('/api/select', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({path: path || null})});
    } catch (e) {
      setStatus({loading: null, error: 'Could not switch saves: ' + e.message});
    }
    pollT = setTimeout(poll, 300);
  }

  // the server rebuilds everything (header, flag, colours, every view) from the chosen empire's side
  async function selectEmpire(country, label) {
    setStatus({loading: label || 'Switching empire', error: null});
    try {
      await getJSON('/api/empire', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({country: country == null ? null : country})});
    } catch (e) {
      setStatus({loading: null, error: 'Could not switch empire: ' + e.message});
    }
    pollT = setTimeout(poll, 300);
  }

  // ---------------------------------------------------------------- export (Copy brief)
  // in the brief's own order (the game setup always comes with the empire summary)
  const SECTIONS = [
    {key: 'economy', name: 'Economy', desc: 'Resources, budget, colony output, policies'},
    {key: 'megastructures', name: 'Megastructures', desc: 'Yours and their next stages, what to build next'},
    {key: 'research', name: 'Research', desc: 'Your real cost and time left, options, traditions'},
    {key: 'planets', name: 'Planets', desc: 'Pops, jobs, districts, production'},
    {key: 'colonization', name: 'New worlds', desc: 'Worlds to settle or terraform'},
    {key: 'fleets', name: 'Fleets', desc: 'Military and civilian fleets'},
    {key: 'starbases', name: 'Starbases', desc: 'Modules, buildings, outposts'},
    {key: 'empires', name: 'Empires', desc: 'Every empire met, federations, wars, who would fight'}
  ];
  async function exportText(sections, fmt) {
    const sel = (sections || []).filter(k => SECTIONS.some(s => s.key === k));
    if (!sel.length) throw new Error('Pick at least one section');
    const r = await fetch(`/api/export?sections=${sel.join(',')}&format=${fmt === 'json' ? 'json' : 'md'}`);
    const text = await r.text();
    if (!r.ok) throw new Error(text || String(r.status));
    return text;
  }
  async function copyText(text) {
    try { await navigator.clipboard.writeText(text); }
    catch (e) {
      const ta = document.createElement('textarea'); ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
      document.body.appendChild(ta); ta.select(); document.execCommand('copy'); ta.remove();
    }
  }

  window.Overseer = {
    // data
    state: () => state, report: () => state && state.report, status: () => ({...status}),
    on(ev, cb) { subs[ev].add(cb); return () => subs[ev].delete(cb); },
    saves: () => getJSON('/api/saves'),
    selectSave, selectEmpire, exportText, copyText, SECTIONS, updateStatus, updateAct,
    start: poll,
    // helpers
    num, short, signed, clamp, pct, esc, named, NOT_FOUND,
    RESEARCH, stabLevel, catchAll, jobsTotals, countNamed, researchNet, alerts, parseAct,
    // art
    gfx, techIcon, flag, emblem, banner, flagColors, planetArt
  };
})();
