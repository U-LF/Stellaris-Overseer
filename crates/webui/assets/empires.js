/* STATE WIRE: the Empires view. Every empire in the galaxy by fleet power, grouped as empires,
 * fallen empires and marauders; a dossier for the one picked (fleet, designs, planets,
 * resources); and the war check: who fights on each side if you declare war on them.
 * All figures are the save's own (country.military_power etc.); see docs/save-format.md.
 * Wire control's display can limit other empires to what your intel shows in-game, or hide them. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, H = MF.H, S = MF.S, $ = MF.$, $$ = MF.$$, LS = MF.LS;
  const esc = A.esc;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const resIcon = H.res;

  S.egrp = LS.egrp || 'regular';
  S.emp = LS.emp != null ? +LS.emp : null;
  S.ewar = false;

  const artV = () => encodeURIComponent(((S.st && S.st.art) || {}).fv || '');
  function flag(c, px, cls) {
    const st = `width:${px}px;height:${px}px`;
    if (c && c.you && A.flag()) return `<img class="efg ${cls || ''}" src="${A.flag()}" style="${st}" alt="" draggable="false">`;
    return c && c.flag ? `<img class="efg ${cls || ''}" src="/gfx/flags/${c.id}.png?v=${artV()}" style="${st}" alt="" loading="lazy" draggable="false">`
      : `<span class="efg none ${cls || ''}" style="${st}" aria-hidden="true">?</span>`;
  }
  const globe = (key, px) => {
    const u = H.url('globes', key) || H.url('planets', key);
    return u ? `<img class="pth" src="${u}" alt="" style="width:${px}px;height:${px}px" draggable="false">` : `<span class="pth none" style="width:${px}px;height:${px}px">◯</span>`;
  };
  // hull pips: one slanted block per ship, wider for heavier hulls
  const HULL = {corvette: 1, frigate: 1, destroyer: 2, cruiser: 3, battleship: 4, titan: 5, colossus: 5, juggernaut: 5, star_eater: 5,
    small_ship_fallen_empire: 2, large_ship_fallen_empire: 4, massive_ship_fallen_empire: 5,
    marauder_corvette: 1, marauder_destroyer: 2, marauder_cruiser: 3, marauder_galleon: 4};
  const hullW = k => HULL[k] != null ? HULL[k] : /_stage_3$/.test(k) ? 4 : /_stage_2$/.test(k) ? 3 : /_stage_1$/.test(k) ? 2 : 2;
  const pips = (key, n, cap) => { const k = Math.min(n, cap || 24); return `<span class="pips h${hullW(key)}" aria-hidden="true"><span class="pp">${'<i></i>'.repeat(k)}</span>${n > k ? `<em>+${n - k}</em>` : ''}</span>`; };
  const pw = v => v == null ? H.na() : A.short(v);
  const ratioText = (a, b) => {
    if (!a && !b) return 'Even';
    if (!a || !b) return 'No fleet';
    const r = a / b;
    return r >= 1 ? `${r >= 10 ? Math.round(r) : r.toFixed(1)}×` : `${(1 / r) >= 10 ? Math.round(1 / r) : (1 / r).toFixed(1)}× weaker`;
  };

  // ------------------------------------------------------------------ intel: what you would see in-game
  // wire control's display: 'all' (everything the save records), 'intel' (what your intel on each
  // empire reveals, by the game's intel levels) or 'off' (no other empires)
  const imode = () => (MF.pref ? MF.pref('intel') : 'all');
  // intel 0-100: each category reaches its next level at these values (the game's intel categories)
  const LV = {gov: [10, 40, 70, 99], dip: [20, 50, 80, 99], eco: [30, 60, 90, 99], mil: [30, 60, 90, 99]};
  // [category, level, what it shows]
  const NEED = {
    gov: ['gov', 1, 'Government and ethics'], origin: ['gov', 2, 'Origin'], size: ['gov', 3, 'Empire size'], species: ['gov', 1, 'Species'],
    fed: ['dip', 1, 'Federation'], pacts: ['dip', 2, 'Overlord and subjects'],
    rel: ['mil', 1, 'Fleet strength compared with yours'], bases: ['mil', 1, 'Starbases'], ships: ['mil', 2, 'Ships and designs'], power: ['mil', 3, 'Exact fleet power'],
    cols: ['eco', 1, 'Colonies'], top: ['eco', 2, 'Their largest colonies'], pops: ['eco', 3, 'Pops'], res: ['eco', 3, 'Resources and income']
  };
  const intelOf = c => (c && c.met && c.intel != null ? c.intel : 0);
  const needAt = k => LV[NEED[k][0]][NEED[k][1] - 1];
  MF.intelNeed = needAt;   // the history goes by the same levels
  const sees = (c, k) => !c || c.you || imode() !== 'intel' || LV[NEED[k][0]].filter(t => intelOf(c) >= t).length >= NEED[k][1];
  // an empire you haven't met has no name or flag yet
  const known = c => !c || c.you || imode() !== 'intel' || c.met;
  const nameOf = c => (known(c) ? c.name : 'Unidentified empire');
  const tipFor = (c, k) => `${NEED[k][2]}: needs intel ${needAt(k)} · you have ${c.met ? intelOf(c) : 'none (not met)'}`;
  // a locked figure: the lock and the intel it needs ("INTEL 60"), or just the lock where a number would
  // read as the figure itself (table cells, totals)
  const lockV = (c, k) => `<span class="lkv" title="${esc(tipFor(c, k))}">${H.g('lock')}<i>INTEL</i><b>${needAt(k)}</b></span>`;
  const lockI = (c, k) => `<span class="lkv" title="${esc(tipFor(c, k))}" aria-label="Locked">${H.g('lock')}</span>`;
  const unkTag = (c, k) => `<span class="prl r0 sm" title="${esc(tipFor(c, k))}">UNKNOWN</span>`;
  // the game's word for a fleet against yours (RELATIVE_POWER_*: superior from 1.5×, overwhelming from 2.5×)
  function rel(c, you) {
    const r = (c.power || 0) / Math.max((you && you.power) || 0, 1e-9);
    if (r >= 2.5) return {k: 5, w: 'Overwhelming', d: 'Far stronger than you'};
    if (r >= 1.5) return {k: 4, w: 'Superior', d: 'Stronger than you'};
    if (r > 1 / 1.5) return {k: 3, w: 'Equivalent', d: 'Evenly matched'};
    if (r > 1 / 2.5) return {k: 2, w: 'Inferior', d: 'Weaker than you'};
    return {k: 1, w: 'Pathetic', d: 'Much weaker than you'};
  }
  const relTag = (r, sm) => `<span class="prl r${r.k}${sm ? ' sm' : ''}" title="${esc(r.d)} (the game's relative power)">${esc(up(r.w))}</span>`;
  // a fleet figure as far as your intel goes: exact, the game's word for it, or locked
  const powerOf = (c, you, sm) => (sees(c, 'power') ? pw(c.power) : sees(c, 'rel') ? relTag(rel(c, you), sm) : sm ? unkTag(c, 'rel') : lockV(c, 'rel'));
  const lockLine = (c, k, what, cls) => {
    const have = intelOf(c), need = needAt(k);
    return `<div class="colr ${cls || ''}" title="${esc(tipFor(c, k))}">${H.g('lock')}<span class="cw">${esc(what || NEED[k][2])}</span><span class="cbar"><i style="width:${Math.min(100, have / need * 100).toFixed(1)}%"></i></span><span class="cn">${have}<small>/${need}</small></span></div>`;
  };
  // a panel your intel doesn't reach folds to one line
  const lockedBox = (cls, title, c, k) => `<section class="box ${cls} pcol">${H.ttl(title)}${lockLine(c, k)}</section>`;
  // the ladder under a dossier: where your intel on them sits, and what each step shows
  const STEPS = [[10, 'Government'], [20, 'Federation'], [30, 'Fleet strength · colonies'], [40, 'Origin'], [50, 'Pacts'], [60, 'Ships · designs · largest colonies'], [70, 'Empire size'], [90, 'Exact fleet · pops · resources']];
  function ladder(c) {
    const v = intelOf(c), next = STEPS.find(x => x[0] > v);
    return `<div class="ildr" title="Your intel on them: ${v}">
      <div class="ildh"><span class="ildk">${H.g('intel')}INTEL</span><b>${v}</b><span class="ildn">${next ? `Next at <b>${next[0]}</b>: ${esc(next[1])}` : 'Everything visible'}</span></div>
      <div class="ildt"><i class="ildf" style="width:${v}%"></i>${STEPS.map(x => `<span class="ils${v >= x[0] ? ' on' : ''}" style="left:${x[0]}%" title="${x[0]}: ${esc(x[1])}"><em>${x[0]}</em></span>`).join('')}</div>
      <div class="ildg"><span>Raise it:</span><span class="ilc">Embassy <b>+20</b></span><span class="ilc">Research agreement <b>30</b></span><span class="ilc">Defensive pact <b>40</b></span><span class="ilc">Trust: <b>half</b> counts</span></div>
    </div>`;
  }

  // with your intel only, wars and federations among empires you haven't met stay out of sight
  const seenParty = (e, id) => { const x = find(e, id); return !x || known(x); };
  const shownWars = e => (imode() === 'intel' ? e.wars.filter(w => w.involves_you || [...w.attackers, ...w.defenders].some(p => seenParty(e, p.id))) : e.wars);
  const shownFeds = e => (imode() === 'intel' ? e.federations.filter(f => [...f.members, ...f.associates].some(m => { const x = find(e, m.id); return !x || (known(x) && sees(x, 'fed')); })) : e.federations);

  // the save's own sentences (war names, who joins and why) name other empires: with your intel only,
  // the ones you haven't met stay unnamed
  let EMP = null;
  function scrub(text) {
    if (imode() !== 'intel' || !text || !EMP) return text;
    let t = String(text);
    // whole names only, so a known empire whose name contains an unmet one's stays intact
    allCards(EMP).filter(x => !known(x) && x.name).sort((a, b) => b.name.length - a.name.length)
      .forEach(x => { t = t.replace(new RegExp(`(^|[^\\p{L}\\p{N}])${x.name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}])`, 'gu'), '$1an unidentified empire'); });
    return t.replace(/^an unidentified/, 'An unidentified');
  }

  function data(st) { return st.report.empires || null; }
  function allCards(e) { return [e.you, ...e.groups.flatMap(g => g.empires)]; }
  function find(e, id) { return allCards(e).find(c => c.id === id) || null; }
  function pick(e) {
    if (imode() === 'off') return e.you;
    let c = S.emp != null ? find(e, S.emp) : null;
    if (!c) {
      const g = e.groups.find(x => x.key === S.egrp) || e.groups[0];
      c = (g && (g.empires.find(x => x.met) || g.empires[0])) || e.you;
    }
    return c;
  }
  function select(id, war) {
    S.emp = id; LS.emp = id;
    const e = data(S.st), c = e && find(e, id);
    if (c && !c.you) {
      const g = e.groups.find(x => x.empires.some(y => y.id === id));
      if (g) { S.egrp = g.key; LS.egrp = g.key; }
    }
    S.ewar = !!war && !!(c && c.war);
    MF.saveLS();
    if (S.view === 'empires') { MF.renderView('empires', false); MF.writeHash(); } else { S.stale.add('empires'); MF.go('empires'); }
  }
  MF.selectEmpire = select;
  MF.empHash = () => {
    const e = S.st && data(S.st);
    const c = e && pick(e);
    return c ? `empires/${c.id}${S.ewar ? '/war' : ''}` : 'empires';
  };
  MF.empRoute = b => {
    const [id, w] = String(b || '').split('/');
    if (id !== '' && !isNaN(+id)) { S.emp = +id; S.ewar = w === 'war'; }
  };

  // ------------------------------------------------------------------ list
  function listRow(c, max, rank, you) {
    const intel = imode() === 'intel' && !c.you;
    const tags = [];
    if (c.at_war_with_you) tags.push('<span class="stamp mini red">AT WAR</span>');
    if (!c.met) tags.push('<span class="stamp mini">NOT MET</span>');
    const icons = [
      c.ties.some(t => t === 'Rivals you' || t === 'Your rival') ? '<i class="etg rv" title="Rivalry">RIVAL</i>' : '',
      c.ties.some(t => t.startsWith('Truce')) ? `<i class="etg tr" title="${esc(c.ties.find(t => t.startsWith('Truce')))}">TRUCE</i>` : '',
      c.ties.includes('Shares a border') ? '<i class="etg bd" title="Shares a border with you">BORDER</i>' : ''
    ].join('');
    const sub = !known(c) ? c.kind : [c.federation && sees(c, 'fed') ? `${c.federation.role} · ${c.federation.name}` : '', c.overlord && sees(c, 'pacts') ? scrub(`Subject of ${c.overlord.name}`) : '', c.subjects.length && sees(c, 'pacts') ? `${c.subjects.length} subject${c.subjects.length > 1 ? 's' : ''}` : ''].filter(Boolean)[0] || c.kind;
    const exact = sees(c, 'power');
    return `<div class="erow${c.you ? ' you' : ''}${S.emp === c.id ? ' on' : ''}${c.met ? '' : ' unmet'}" data-emp="${c.id}" tabindex="0" role="button" aria-pressed="${S.emp === c.id}">
      <span class="erk">${c.you ? 'YOU' : intel ? `<span class="pik" title="Your intel on them">${H.g('intel')}<b>${c.met ? intelOf(c) : '–'}</b></span>` : String(rank).padStart(2, '0')}</span>${flag(known(c) ? c : null, 30)}
      <span class="en"><b>${esc(nameOf(c))}</b><small><span class="es">${esc(sub)}</span>${tags.join('')}${icons}</small></span>
      <span class="ep" title="${exact ? `Fleet power ${A.num(c.power || 0, 0)}` : esc(tipFor(c, 'power'))}">${powerOf(c, you, true)}</span>
      ${exact ? H.bar((c.power || 0) / max, c.you ? 'hot' : '') : H.bar(1, sees(c, 'rel') ? 'fog' : 'fog none')}
    </div>`;
  }
  function list(e) {
    if (imode() === 'off') {
      return `<section class="box elist">${H.ttl('Galaxy')}
        <div class="ehd2"><span>#</span><span></span><span>EMPIRE</span><span>FLEET</span></div>
        ${listRow(e.you, Math.max(e.you.power || 0, 1e-9), 0, e.you)}
        <div class="eoff">${H.g('hidden')}<b>OTHER EMPIRES ARE HIDDEN</b><span>Turned off in wire control's display settings</span><button class="chipb" data-cell="disp">${H.g('display')}<span>DISPLAY</span></button></div>
      </section>`;
    }
    const g = e.groups.find(x => x.key === S.egrp) || e.groups[0];
    const intel = imode() === 'intel';
    // with your intel only, the order gives no hint of the fleets you can't see
    let rows = g ? g.empires : [];
    if (intel) {
      const key = c => sees(c, 'power') ? [0, -(c.power || 0), ''] : sees(c, 'rel') ? [1, -rel(c, e.you).k, c.name] : c.met ? [2, 0, c.name] : [3, 0, ''];
      rows = [...rows].sort((a, b) => { const x = key(a), y = key(b); return x[0] - y[0] || x[1] - y[1] || x[2].localeCompare(y[2]); });
    }
    const max = Math.max(...rows.filter(c => sees(c, 'power')).map(c => c.power || 0), e.you.power || 0, 1e-9);
    const unk = intel ? rows.filter(c => !sees(c, 'power')) : [];
    const kn = rows.filter(c => sees(c, 'power')).reduce((t, c) => t + (c.power || 0), 0);
    const total = unk.length ? `${kn ? '≥ ' + A.short(kn) : ''}<small class="punk">${unk.length} UNKNOWN</small>` : pw(g && g.total_power);
    const tabs = e.groups.map(x => `<button role="tab" data-eg="${x.key}" class="${x.key === g.key ? 'on' : ''}" aria-selected="${x.key === g.key}" title="${esc(x.name)}: ${x.empires.length}">${esc(up(x.name.replace(/ empires$/i, '')))} <b>${x.empires.length}</b></button>`).join('');
    return `<section class="box elist${intel ? ' intel' : ''}">${H.ttl('Galaxy', intel ? 'BY WHAT YOU KNOW' : 'BY FLEET POWER')}
      ${MF.findBox('eq', 'empire name', 'Find an empire', 'side')}
      <div class="seg etabs" role="tablist" aria-label="Kind of empire">${tabs}</div>
      <div class="ehd2"><span>${intel ? `<span class="pik h" title="Your intel on each empire">${H.g('intel')}</span>` : '#'}</span><span></span><span>EMPIRE</span><span>FLEET</span></div>
      ${listRow(e.you, max, 0, e.you)}
      <div class="erows">${rows.map((c, i) => listRow(c, max, i + 1, e.you)).join('')}</div>
      <div class="esum"><span>${esc(g.name)}: combined fleet</span><b>${total}</b></div>
    </section>`;
  }

  // "3 Behemoths", or the ships by name when they have no word in common
  function specials(c) {
    const l = c.special_ships || [], n = l.reduce((t, h) => t + h.count, 0), last = l.length ? l[0].name.split(' ').pop() : 'ships';
    return l.every(h => h.name.split(' ').pop() === last) ? `${n} ${last}${n === 1 ? '' : 's'}` : l.map(h => `${h.count} ${h.name}`).join(', ');
  }

  // ------------------------------------------------------------------ dossier
  function header(c, you) {
    const intel = imode() === 'intel' && !c.you;
    const eth = sees(c, 'gov') ? c.ethics.map(x => `<span class="eth" title="${esc(x.name)}">${H.img('ethics', x.key, 'ico')}<span>${esc(x.name)}</span></span>`).join('') : '';
    const chips = [];
    // what your intel doesn't reach is left out rather than hinted at
    if (c.federation && sees(c, 'fed')) chips.push(`<span class="echip"><b>${esc(up(c.federation.role))}</b>${esc(c.federation.name)}</span>`);
    if (c.overlord && sees(c, 'pacts')) chips.push(`<span class="echip" data-emp="${c.overlord.id}" role="button" tabindex="0"><b>SUBJECT OF</b>${esc(scrub(c.overlord.name))}</span>`);
    if (c.subjects.length && sees(c, 'pacts')) chips.push(`<span class="echip" title="${esc(c.subjects.map(s => s.name).join(', '))}"><b>OVERLORD OF</b>${c.subjects.length} empire${c.subjects.length > 1 ? 's' : ''}</span>`);
    if (c.declared_crisis) chips.unshift('<span class="echip tie hot" title="The Galactic Community declared this empire the Crisis">Declared the Crisis</span>');
    if (sees(c, 'power')) {
      if (c.special_power > 0) chips.push(`<span class="echip" title="${esc(`${(c.special_ships || []).map(h => `${h.count} × ${h.name}`).join(', ')}. The game leaves these ships out of an empire's fleet power; they are counted here`)}"><b>COUNTS IN</b>${esc(specials(c))} · ${pw(c.special_power)}</span>`);
      if (c.arkship_power > 0) chips.push(`<span class="echip" title="The game counts a nomad's arkships in its fleet power"><b>COUNTS IN</b>Arkships · ${pw(c.arkship_power)}</span>`);
    }
    for (const t of c.ties) chips.push(`<span class="echip tie${/Rival/.test(t) ? ' hot' : ''}">${esc(t)}</span>`);
    const ratio = c.you || !sees(c, 'power') ? null : (c.power || 0) / Math.max(you.power || 0, 1e-9);
    const gov = [c.government && c.government.name, c.authority && c.authority.name].filter(Boolean).join(' · ');
    const govLine = !sees(c, 'gov') ? lockV(c, 'gov') : `${esc(gov || c.kind)}${c.origin ? ` · ${sees(c, 'origin') ? `<span class="dim">${esc(c.origin.name)}</span>` : lockV(c, 'origin')}` : ''}`;
    const r = !c.you && !sees(c, 'power') && sees(c, 'rel') ? rel(c, you) : null;
    const lock = (k, v) => (sees(c, k) ? v : lockV(c, k));
    return `<section class="box dbl edh">${H.ttl(c.you ? 'Your empire' : c.kind, c.met ? (c.intel != null ? `INTEL ${c.intel}` : '') : 'NOT MET')}
      <div class="eid">${flag(known(c) ? c : null, 92, 'big')}
        <div class="enm"><h2>${esc(nameOf(c))}</h2><div class="egv">${govLine}</div><div class="eths">${eth}</div></div>
        ${c.war ? `<button class="wbtn${S.ewar ? ' on' : ''}" data-ewar title="Who would fight if you declared war on them">${H.g('serious')}<span>${S.ewar ? 'CLOSE WAR CHECK' : 'WAR CHECK'}</span></button>` : ''}
      </div>
      ${chips.length ? `<div class="echips">${chips.join('')}</div>` : ''}
      <div class="estat">
        ${sees(c, 'power') ? `<div class="ro key"><b title="${A.num(c.power || 0, 0)}">${pw(c.power)}</b><span>Fleet power${c.power_rank ? ` · #${c.power_rank}` : ''}</span></div>`
          : r ? `<div class="ro key prel" title="${esc(tipFor(c, 'power'))}">${relTag(r)}<span>Fleet power · ${esc(r.d.toLowerCase())}</span></div>`
          : `<div class="ro key"><b>${lockV(c, 'rel')}</b><span>Fleet power</span></div>`}
        ${ratio != null ? `<div class="ro"><b class="${ratio > 1 ? 'hot' : ''}">${esc(ratio >= 1 ? ratioText(c.power || 0, you.power || 0) : ratioText(c.power || 0, you.power || 0))}</b><span>${ratio >= 1 ? 'Stronger than you' : 'Compared with you'}</span><div class="vsb"><i style="width:${Math.min(100, ratio / (1 + ratio) * 100).toFixed(1)}%"></i></div></div>` : ''}
        <div class="ro"><b>${lock('ships', c.warships)}</b><span>${sees(c, 'ships') ? `Warships · ${c.warfleets} fleets` : 'Warships'}</span></div>
        ${c.nomadic ? '' : `<div class="ro" title="Starbases and defence platforms"><b>${lock('bases', pw(c.station_power))}</b><span>Station power</span></div>`}
        <div class="ro"><b>${lock('cols', `${c.colonies}${c.controlled > c.colonies ? `<small>+${c.controlled - c.colonies} held</small>` : ''}`)}</b><span>Colonies</span></div>
        <div class="ro"><b>${lock('pops', c.pops == null ? H.na() : A.short(c.pops))}</b><span>Pops</span></div>
        <div class="ro"><b>${lock('size', c.empire_size == null ? H.na() : A.num(c.empire_size, 0))}</b><span>Empire size</span></div>
      </div>
      ${intel ? ladder(c) : ''}
    </section>`;
  }

  function fleetBox(c) {
    const max = Math.max(...c.hulls.map(h => h.count), 1);
    return `<section class="box ehul">${H.ttl('Fleet', `${c.warships} WARSHIPS`)}
      ${c.hulls.length ? `<div class="hd"><span>HULL</span><span></span><span>SHIPS</span></div>${c.hulls.map(h => `<div class="row" title="${h.count} × ${esc(h.name)}"><span class="nm">${esc(h.name)}</span><span class="epw">${pips(h.key, h.count, Math.round(24 * h.count / max) || 1)}</span><span class="v b1">${h.count}</span></div>`).join('')}`
        : '<div class="empty">No warships</div>'}
    </section>`;
  }
  function designBox(c) {
    return `<section class="box edes">${H.ttl('Ship designs in service', `${c.designs.length}`)}
      ${c.designs.length ? `<div class="hd"><span>DESIGN</span><span>HULL</span><span>LOADOUT</span><span>SHIPS</span></div>${c.designs.map(d => `<details class="dsn"><summary class="row"><span class="nm">${esc(d.name)}</span><span class="mt">${esc(d.hull)}</span><span class="los">${H.loadout(d.fit)}</span><span class="v b1">${d.count}</span></summary>
        <div class="dfit">${H.fit(d.fit)}</div></details>`).join('')}`
        : '<div class="empty">No warships in service</div>'}
    </section>`;
  }
  // species: who lives there, what they prefer, and how well they live on each world type
  const trait = (t, px) => { const u = H.url('traits', t.key); return u ? `<img class="tri" src="${u}" alt="" style="width:${px}px;height:${px}px" draggable="false">` : ''; };
  const habCls = v => v >= 0.7 ? 'hi' : v >= 0.4 ? 'md' : v > 0 ? 'lo' : 'no';
  function speciesBox(c) {
    const sp = c.species || [];
    if (!sp.length) return '';
    const cols = (sp[0].hab || []).slice(0, 10);
    const pct = v => `${Math.round(v * 100)}`;
    return `<section class="box esp">${H.ttl('Species', `${sp.length}${sp.length >= 8 ? '+' : ''}`)}
      <div class="hd"><span>SPECIES</span><span>SHARE OF POPS</span><span>PREFERS</span>${cols.map(h => `<span class="hc" title="${esc(h.class.name)}">${globe(h.class.key, 18)}<small>${esc(h.class.name.replace(/ World$/, '').slice(0, 4).toUpperCase())}</small></span>`).join('')}<span class="hc" title="Another world type the species prefers">OTHER</span></div>
      ${sp.map(x => {
        const extra = (x.hab || []).slice(10);
        return `<details class="spr"><summary class="row">
          <span class="nm">${x.preference ? trait(x.preference, 18) : ''}<span>${esc(x.name)}</span>${x.founder ? '<em title="Founder species">FOUNDER</em>' : ''}</span>
          ${sees(c, 'pops') ? `<span class="shr"><i><s style="width:${(x.share * 100).toFixed(1)}%"></s></i><b>${x.share >= 0.01 ? Math.round(x.share * 100) + '%' : x.pops > 0 ? '<1%' : '0%'}</b><small>${x.pops > 0 ? A.short(x.pops) : ''}</small></span>` : `<span class="shr">${lockI(c, 'pops')}</span>`}
          <span class="prf">${x.preference ? esc(x.preference.name.replace(/ Preference$/, '')) : '<span class="faint">none</span>'}</span>
          ${(x.hab || []).slice(0, 10).map(h => `<span class="hv ${habCls(h.value)}" title="${esc(x.name)} on ${esc(h.class.name)}: ${pct(h.value)}%">${pct(h.value)}</span>`).join('')}
          <span class="hv ${extra.length ? habCls(extra[0].value) : 'no'}">${extra.map(h => `${globe(h.class.key, 14)}${pct(h.value)}`).join('') || ''}</span>
        </summary>
        <div class="sptr">${x.traits.map(t => `<span class="trt">${trait(t, 20)}<span>${esc(t.name)}</span></span>`).join('') || '<span class="faint">No other traits</span>'}</div></details>`;
      }).join('')}
      <div class="wnote">Habitability on each world type: the species' traits plus the empire's techs, traditions, perks and civics, before a planet's own features.</div>
    </section>`;
  }
  function planetBox(c) {
    if (!sees(c, 'cols')) return lockedBox('epla', 'Planets', c, 'cols');
    const top = !c.top_colonies.length ? ''
      : !sees(c, 'top') ? `<div class="sub">LARGEST COLONIES</div>${lockLine(c, 'top', 'Largest colonies', 'in')}`
      : `<div class="sub">LARGEST COLONIES<span class="r">POPS</span></div>${c.top_colonies.map(p => `<div class="row ecol">${globe(p.class && p.class.key, 20)}<span class="nm">${esc(p.name)}</span><span class="mt">${esc(p.class ? p.class.name.replace(/ World$/, '') : '')}${p.size ? ` · ${p.size}` : ''}</span><span class="v b1">${!sees(c, 'pops') ? lockI(c, 'pops') : p.pops == null ? H.na() : A.short(p.pops)}</span></div>`).join('')}`;
    return `<section class="box epla">${H.ttl('Planets', `${c.colonies} COLONIES`)}
      ${c.classes.length ? `<div class="ecls">${c.classes.map(k => `<span class="ecl" title="${k.count} × ${esc(k.name)}">${globe(k.key, 34)}<b>${k.count}</b><small>${esc(k.name.replace(/ World$/, ''))}</small></span>`).join('')}</div>` : '<div class="empty">No colonies</div>'}
      ${top}
    </section>`;
  }
  function resBox(c) {
    const net = new Map(c.net.map(x => [x.key, x]));
    const keys = [...new Set([...c.stock.map(x => x.key), ...c.net.map(x => x.key)])];
    const stock = new Map(c.stock.map(x => [x.key, x]));
    return `<section class="box eres">${H.ttl('Resources', 'STOCK · A MONTH')}
      ${keys.length ? `<div class="hd"><span></span><span>RESOURCE</span><span>STOCK</span><span>A MONTH</span></div>${keys.map(k => { const s = stock.get(k), n = net.get(k), nm = (s || n).name; return `<div class="row">${resIcon(k === 'research' ? 'physics_research' : k)}<span class="nm">${esc(nm)}</span><span class="v b1">${s ? A.short(s.amount) : k === 'research' ? '' : c.nomadic && (k === 'energy' || k === 'minerals') ? '<span class="dim" title="Kept in its Operational Reserves">·</span>' : H.na()}</span><span class="v">${n ? H.sg(n.amount) : H.na()}</span></div>`; }).join('')}`
        : '<div class="empty">This kind of country keeps no stockpile</div>'}
    </section>`;
  }

  // ------------------------------------------------------------------ war check
  function joinerRow(j, max, cls, e) {
    const x = find(e, j.id), exact = !x || sees(x, 'power');
    return `<div class="row jr ${cls || ''}" data-emp="${j.id}" tabindex="0" role="button">
      ${x && x.you ? flag(x, 26) : flag(!x || known(x) ? {id: j.id, flag: true, you: j.reason === 'You'} : null, 26)}
      <span class="nm">${esc(x ? nameOf(x) : j.name)}<small>${esc(scrub(j.reason))}</small></span>
      <span class="v b1">${exact ? pw(j.power) : powerOf(x, e.you, true)}</span>${exact ? H.bar(j.power / max, cls === 'mine' ? '' : 'hot') : H.bar(1, 'fog')}
    </div>`;
  }
  function warBox(c, e) {
    const w = c.war, out = w.stays_out || [];
    const sure = w.enemy_power, mine = w.ally_power;
    const seen = j => { const x = find(e, j.id); return !x || sees(x, 'power'); };
    const rowsMax = Math.max(...[...w.enemies, ...out, ...w.allies].filter(seen).map(j => j.power), 1e-9);
    const stations = w.enemies.reduce((t, j) => { const x = find(e, j.id); return t + (x && sees(x, 'bases') ? x.station_power || 0 : 0); }, 0);
    const someBases = w.enemies.some(j => { const x = find(e, j.id); return x && !sees(x, 'bases'); });
    // with your intel only, their side is only as exact as your intel on each of them
    const unk = w.enemies.filter(j => !seen(j)), ks = w.enemies.filter(seen).reduce((t, j) => t + (j.power || 0), 0);
    const them = unk.length ? `${ks ? '≥ ' + A.short(ks) : '?'}<small class="punk">${unk.length} UNKNOWN</small>` : pw(sure);
    const verdict = unk.length ? `<span class="punk2">${H.g('intel')}${unk.length} of ${w.enemies.length} on their side are beyond your intel; their total could be higher</span>`
      : sure > mine ? `They outgun you <b>${ratioText(sure, mine)}</b>` : `You outgun them <b>${ratioText(mine, sure)}</b>`;
    const shown = unk.length ? ks : sure;
    // the bar is scaled to what you can see; the unknown part fills the rest of their half
    const max = Math.max(shown, mine, 1e-9);
    return `<section class="box dbl ewar">${H.ttl('War check: if you declare war on ' + nameOf(c), w.blocked.length ? "CAN'T DECLARE NOW" : 'DECLARABLE')}
      ${w.blocked.length ? `<div class="wblk"><span class="stamp">BLOCKED</span><span>${w.blocked.map(b => esc(scrub(b))).join(' · ')}</span></div>` : ''}
      <div class="wbal">
        <div class="wside mine"><span>YOUR SIDE</span><b>${pw(mine)}</b></div>
        <div class="wbar" aria-hidden="true"><i class="m" style="width:${(mine / max * 50).toFixed(2)}%"></i><i class="s" style="width:${(shown / max * 50).toFixed(2)}%"></i>${unk.length ? `<i class="fogbar" style="left:${(50 + shown / max * 50).toFixed(2)}%;right:0"></i>` : ''}</div>
        <div class="wside them"><span>THEIR SIDE</span><b>${them}</b></div>
      </div>
      <div class="wvd">${verdict}${(w.notes || []).map(n => `<span class="sep">·</span>${esc(scrub(n))}`).join('')}</div>
      <div class="wcols">
        <div><div class="sub">THEY FIGHT<span class="r">${w.enemies.length}</span></div>${w.enemies.map(j => joinerRow(j, rowsMax, '', e)).join('')}</div>
        <div><div class="sub">STAY OUT<span class="r">${out.length}</span></div>${out.length ? out.map(j => joinerRow(j, rowsMax, 'out', e)).join('') : '<div class="empty">Nobody else is tied to them</div>'}</div>
        <div><div class="sub">WITH YOU<span class="r">${w.allies.length}</span></div>${w.allies.map(j => joinerRow(j, rowsMax, 'mine', e)).join('')}</div>
      </div>
      <div class="wnote">Warships only, as the game counts fleet power${w.enemies.concat(w.allies).some(j => { const x = find(e, j.id); return x && sees(x, 'power') && x.special_power > 0; }) ? ', and special ships such as Behemoths, which it leaves out' : ''}. Their starbases and defence platforms add ${someBases ? 'at least ' : ''}<b>${pw(stations)}</b> on defence.</div>
    </section>`;
  }

  // ------------------------------------------------------------------ side: wars and federations
  function warsBox(e) {
    // with your intel only, the order doesn't give away the fleets you can't see
    const intel = imode() === 'intel';
    const wars = [...shownWars(e)].sort((a, b) => (b.involves_you - a.involves_you) || (intel ? a.name.localeCompare(b.name) : (b.attacker_power + b.defender_power) - (a.attacker_power + a.defender_power)));
    const side = ps => ps.map(p => { const x = find(e, p.id); return `<span class="wp" data-emp="${p.id}" role="button" tabindex="0" title="${esc(x ? nameOf(x) : p.name)}${p.call && p.call !== 'Main party' ? ' · ' + esc(p.call) : ''}${!x || sees(x, 'power') ? ' · ' + A.num(p.power, 0) : ''}">${flag(x && x.you ? x : !x || known(x) ? {id: p.id, flag: true} : null, 20)}</span>`; }).join('');
    // a side's total is shown only when your intel reaches every fleet in it
    const hid = ps => ps.map(p => find(e, p.id)).find(x => x && !sees(x, 'power'));
    const tot = (ps, v) => { const h = hid(ps); return h ? lockI(h, 'power') : pw(v); };
    return `<section class="box ewrs">${H.ttl('Wars now', `${wars.length}`)}
      ${wars.length ? wars.map(w => {
        const t = Math.max(w.attacker_power + w.defender_power, 1e-9);
        return `<div class="wr${w.involves_you ? ' you' : ''}">
          <div class="wrt"><b>${esc(scrub(w.name))}</b><span>${esc(w.goal || '')}${w.start_date ? ` · since ${esc(w.start_date)}` : ''}</span></div>
          <div class="wrf"><span class="wfl">${side(w.attackers)}</span><span class="v b1">${tot(w.attackers, w.attacker_power)}</span><span class="wvs">VS</span><span class="v b1">${tot(w.defenders, w.defender_power)}</span><span class="wfl r">${side(w.defenders)}</span></div>
          <div class="wbb${hid(w.attackers) || hid(w.defenders) ? ' fog' : ''}" aria-hidden="true"><i style="width:${(w.attacker_power / t * 100).toFixed(1)}%"></i></div>
        </div>`;
      }).join('') : '<div class="empty">The galaxy is at peace</div>'}
    </section>`;
  }
  function fedBox(e) {
    const feds = shownFeds(e);
    return `<section class="box efed">${H.ttl('Federations', `${feds.length}`)}
      ${feds.length ? feds.map(f => {
        const mf = m => { const x = find(e, m.id); return `${flag(x && x.you ? x : !x || known(x) ? {id: m.id, flag: true} : null, 18)}<span>${esc(x ? nameOf(x) : m.name)}</span>`; };
        const hidden = f.members.map(m => find(e, m.id)).find(x => x && !sees(x, 'power'));
        return `<div class="fd">
        <div class="ft"><b>${esc(f.name)}</b><span class="v b1">${hidden ? lockI(hidden, 'power') : pw(f.total_power)}</span></div>
        <div class="fm">${f.members.map(m => `<span class="fmm${f.president && f.president.id === m.id ? ' pres' : ''}" data-emp="${m.id}" role="button" tabindex="0" title="${f.president && f.president.id === m.id ? 'President' : 'Member'}">${mf(m)}</span>`).join('')}
        ${f.associates.map(m => `<span class="fmm asc" data-emp="${m.id}" role="button" tabindex="0" title="Associate: a non-aggression pact with every member. They don't fight for the federation, and it doesn't fight for them">${mf(m)}<i>ASSOC.</i></span>`).join('')}</div>
      </div>`;
      }).join('') : '<div class="empty">No federations</div>'}
    </section>`;
  }

  // ------------------------------------------------------------------ view
  function render(el, st) {
    const e = data(st);
    if (!e) { el.innerHTML = '<div class="temp">NO EMPIRE DATA IN THIS SAVE.</div>'; return; }
    EMP = e;
    const c = pick(e);
    if (S.emp == null) S.emp = c.id;
    if (!c.war) S.ewar = false;
    const strongest = (e.groups.find(g => g.key === 'regular') || {empires: []}).empires[0];
    const atWar = e.wars.filter(w => w.involves_you).length;
    const off = imode() === 'off';
    const sp = (c.species || []).length ? (sees(c, 'species') ? speciesBox(c) : lockedBox('esp', 'Species', c, 'species')) : '';
    el.innerHTML = `<div class="emv${off ? ' off' : ''}">
      <header class="vh"><h1><span>EMPIRES</span></h1><span class="vs">Met <b>${e.met}</b> of ${e.listed} · <b>${esc(st.report.header.date || '–')}</b></span><span class="vr"></span>
        <div class="vx"><div class="tots">
          <div class="ro key"><b title="${A.num(e.you.power || 0, 0)}">${pw(e.you.power)}</b><span>Your fleet · #${e.you.power_rank || '–'}</span></div>
          ${strongest && !off ? `<div class="ro"><b>${sees(strongest, 'power') ? pw(strongest.power) : lockV(strongest, 'power')}</b><span>Strongest empire</span></div>` : ''}
          ${off ? '' : `<div class="ro"><b>${shownWars(e).length}</b><span>Wars in the galaxy</span></div>`}
          <div class="ro"><b class="${atWar ? 'hot' : ''}">${atWar}</b><span>Your wars</span></div>
        </div></div></header>
      ${list(e)}
      <div class="edos">${header(c, e.you)}${S.ewar && c.war ? warBox(c, e) : ''}
        <div class="egr${imode() === 'intel' && !c.you ? ' intel' : ''}">${sees(c, 'ships') ? fleetBox(c) + designBox(c) : lockedBox('ehul', 'Fleet', c, 'ships') + lockedBox('edes', 'Ship designs in service', c, 'ships')}${sp}${planetBox(c)}${sees(c, 'res') ? resBox(c) : lockedBox('eres', 'Resources', c, 'res')}</div>
      </div>
      ${off ? '' : `<div class="eside">${warsBox(e)}${fedBox(e)}</div>`}
    </div>`;
    wire(el);
  }
  // the find field reaches every tab; with your intel only, it knows the empires you have met
  const kindOf = c => { const g = EMP.groups.find(x => x.empires.some(y => y.id === c.id)); return c.you ? 'You' : g ? g.name.replace(/s$/i, '') : c.kind; };
  function wire(el) {
    const q = $('#eq', el);
    if (q) MF.wireFind(q, {
      none: 'NO EMPIRE MATCHES',
      search: v => MF.match(allCards(EMP).filter(known), v, c => c.name),
      row: c => `${flag(c, 26)}<span class="nm">${esc(c.name)}</span><small>${esc(kindOf(c))}${sees(c, 'power') ? ` · ${pw(c.power)}` : ''}</small>`,
      pick: c => select(c.id, false)
    });
    el.querySelectorAll('[data-emp]').forEach(r => {
      const go = () => select(+r.dataset.emp, false);
      r.addEventListener('click', ev => { ev.preventDefault(); go(); });
      r.addEventListener('keydown', ev => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); go(); } });
    });
    const t = $('.etabs', el);
    if (t) t.addEventListener('click', ev => {
      const b = ev.target.closest('button[data-eg]'); if (!b) return;
      S.egrp = b.dataset.eg; LS.egrp = S.egrp;
      const g = data(S.st).groups.find(x => x.key === S.egrp);
      const first = g && (g.empires.find(x => x.met) || g.empires[0]);
      if (first) { S.emp = first.id; LS.emp = first.id; }
      S.ewar = false; MF.saveLS();
      MF.renderView('empires', false); MF.writeHash();
    });
    const w = $('[data-ewar]', el);
    if (w) w.addEventListener('click', () => { S.ewar = !S.ewar; MF.renderView('empires', false); MF.writeHash(); if (S.ewar) { const b = $('.ewar', el); if (b) b.scrollIntoView({block: 'nearest'}); } });
  }

  MF.views.empires = {render};
})();
