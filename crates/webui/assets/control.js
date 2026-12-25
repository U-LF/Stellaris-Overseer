/* STATE WIRE wire control: the small table in the masthead's corner (which save, whose empire, how
 * things are shown), the band it folds down under the section menu, which empire is yours in a
 * multiplayer save, and the display settings (durations, the paper, other empires).
 *
 * Picking an empire asks the server to rebuild everything from that empire's side, so the header,
 * flag, colours and every view follow it. Which empire is yours (multiplayer only) and the display
 * settings are kept in this browser; the empire being shown is kept by the server. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, H = MF.H, S = MF.S, LS = MF.LS;
  const $ = MF.$, $$ = MF.$$, esc = A.esc;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const gi = k => `<span class="gi" aria-hidden="true">${H.g(k)}</span>`;

  // ------------------------------------------------------------------ display settings
  const PREF = {time: ['ym', 'dec'], paper: ['day', 'blackout'], intel: ['all', 'intel', 'off']};
  const pref = k => (PREF[k].includes(LS[k]) ? LS[k] : PREF[k][0]);
  MF.pref = pref;
  // [long, short] words for the masthead table
  const DW = {ym: ['Years + months', '3 yr 4 mo'], dec: ['Decimal years', '3.3 yr'], all: ['All empires', 'All'], intel: ['Your intel only', 'Intel'], off: ['Others hidden', 'Hidden']};
  const SAID = {
    ym: 'Durations in years and months', dec: 'Durations in decimal years', day: 'Day paper', blackout: 'Blackout: the dark paper',
    all: 'Showing everything the save knows about other empires', intel: 'Showing only what your intel would show in-game', off: 'Other empires hidden'
  };
  function setPref(k, v) {
    if (!PREF[k].includes(v) || pref(k) === v) return;
    LS[k] = v; MF.saveLS();
    if (k === 'paper') applyPaper();
    else {
      MF.VIEWS.forEach(x => S.stale.add(x[0]));
      if (S.view) MF.renderView(S.view, false);
      if (S.planet != null && MF.views.planetWin) MF.views.planetWin(S.planet, true);
    }
    paint();
    MF.toast(SAID[v]);
  }
  // the paper is only colours, so it needs no redraw; index.html sets it before the first paint as well
  function applyPaper() {
    if (pref('paper') === 'blackout') document.documentElement.dataset.paper = 'blackout';
    else delete document.documentElement.dataset.paper;
  }
  applyPaper();

  // ------------------------------------------------------------------ empires and players
  const E = () => S.st && S.st.report.empires;
  const V = () => S.st.viewing || {};
  const shown = () => (E() && E().you) || {id: V().country, name: S.st.report.header.empire_name, you: true};
  const cards = () => { const e = E(); return e ? [e.you, ...e.groups.flatMap(g => g.empires)] : []; };
  const byId = id => (id == null ? null : cards().find(c => c.id === id) || null);
  const players = () => (S.st.players || []).map(p => ({name: p.name, c: byId(p.country)})).filter(p => p.c);
  const isMP = () => (S.st.players || []).length > 1;
  // a choice of empire holds for one campaign: the save's folder
  const campaign = () => String(S.st.save.path || '').replace(/[\\/][^\\/]*$/, '');
  // whose empire is yours: single player knows; in multiplayer you say so once per campaign
  function meId() {
    if (!isMP()) return V().default;
    const m = (LS.me || {})[campaign()];
    return players().some(p => p.c.id === m) ? m : null;
  }
  const asking = () => isMP() && meId() == null;
  const homeId = () => { const m = meId(); return m != null ? m : V().default; };
  const viewAsId = () => (V().country !== homeId() ? V().country : null);
  const isMine = c => !!c && meId() != null && c.id === meId();
  const artV = () => encodeURIComponent(((S.st && S.st.art) || {}).fv || '');
  function flagImg(c, px) {
    const u = c && c.you ? A.flag() : c && c.flag !== false && c.id != null ? `/gfx/flags/${c.id}.png?v=${artV()}` : null;
    return u ? `<img class="wcf" src="${u}" style="width:${px}px;height:${px}px" alt="" draggable="false" loading="lazy">`
      : `<span class="wcf none" style="width:${px}px;height:${px}px" aria-hidden="true">?</span>`;
  }
  // ask the server for an empire; null = the save's own player
  function show(id, label) {
    const v = V();
    const send = id === v.default && (meId() == null || meId() === v.default) ? null : id;
    if (id === v.country && (send == null) === !v.chosen) return;
    A.selectEmpire(send, label);
  }
  function setViewAs(id) {
    const c = byId(id);
    if (id == null || id === homeId()) { const h = byId(homeId()); show(homeId(), `Back to ${h ? h.name : 'your empire'}`); return; }
    show(id, `Viewing as ${c ? c.name : 'that empire'}`);
  }
  function setMe(id) {
    const all = LS.me = LS.me || {};
    if (id == null) { delete all[campaign()]; MF.saveLS(); paint(); MF.toast('Pick your empire'); return; }
    all[campaign()] = id; MF.saveLS();
    const c = byId(id);
    if (id !== V().country) show(id, `Switching to ${c ? c.name : 'your empire'}`);
    else { paint(); MF.toast(`Your empire: ${c ? c.name : id}`); }
    close();
  }

  // ------------------------------------------------------------------ the masthead table
  const cell = (k, cls, title, inner) => `<span class="${cls}" data-cell="${k}" role="button" tabindex="0" title="${esc(title)}">${inner}</span>`;
  const two = ([lg, sh]) => `<span class="lg">${esc(lg)}</span><span class="sh">${esc(sh)}</span>`;
  let mode = 'ok';
  const LAMP = {ok: 'LIVE', pin: 'PINNED', load: 'RECEIVING', err: 'NO SIGNAL'};
  function earHtml() {
    const st = S.st, file = H.fileOf(st.save.name), ext = /\.sav$/i.test(file) ? file.slice(-4) : '', stem = ext ? file.slice(0, -4) : file;
    const row = (k, title, word, val, tail) => cell(k, 'ear-r', title, `<span class="ear-l">${word}</span><span class="ear-v">${val}</span>${tail || ''}`);
    const c = shown(), as = viewAsId() != null;
    const rSave = row('save', `Save: ${file} · ${st.save.modified}. Choose which save to read`, 'SAVE', `<b class="ear-f">${esc(stem)}<span class="x">${esc(ext)}</span></b>`,
      `<span class="elamp ${mode}"><i></i><span>${LAMP[mode]}</span></span>`);
    const rEmp = asking()
      ? row('emp', 'Several players in this save: pick yours', 'EMPIRE', '<b class="ask">Select your empire</b>', '<span class="ear-x ask">▸</span>')
      : row('emp', as ? 'Viewing as another empire: change or go back' : 'Empire: whose side to see', 'EMPIRE', `${flagImg(c, 14)}<b>${esc(c.name)}</b>`,
        `<span class="ear-x${as ? ' as' : ''}">${as ? 'VIEWING' : 'YOURS'}</span>`);
    const rDisp = row('disp', 'Display: durations, the paper and other empires', 'DISPLAY', `<b>${two(DW[pref('time')])}</b><i>·</i><b>${two(DW[pref('intel')])}</b>`);
    return `<span class="ear-rows">${rSave}${rEmp}${rDisp}</span>${cell('all', 'ear-c', 'Open wire control (O)', '▾')}`;
  }

  // ------------------------------------------------------------------ the band under the menu
  let on = false, sec = 'save', saveAll = false;
  const SEC = {save: ['save', 'SAVE'], emp: ['empire', 'EMPIRE'], disp: ['display', 'DISPLAY']};
  function secVal(k) {
    if (k === 'save') return H.fileOf(S.st.save.name);
    if (k === 'emp') return asking() ? 'Select your empire' : shown().name;
    return `${DW[pref('time')][0]} · ${DW[pref('intel')][0]}`;
  }
  const secHead = k => `<div class="wc-h">${gi(SEC[k][0])}<b>${SEC[k][1]}</b><span class="wc-hv">${k === 'emp' && !asking() ? flagImg(shown(), 18) : ''}<span title="${esc(secVal(k))}">${esc(secVal(k))}</span></span></div>`;

  // save: the one shown, follow the newest, and the saves as a ledger by day
  function saveCol() {
    const s = S.status || {}, st = S.st;
    return `<div class="wc-cur">${H.g(s.pinned ? 'pin' : 'save')}<span><b>${esc(H.fileOf(st.save.name))}</b><small>${esc(st.save.modified)}</small></span></div>
      <div class="wc-row"><button class="chipb${s.pinned ? '' : ' on'}" data-follow title="Switch with each new save or autosave">${H.g('live')}<span>FOLLOW NEWEST</span></button>
        <button class="chipb${saveAll ? ' on' : ''}" data-all title="${saveAll ? 'Show only the latest saves' : 'Show every save'}">${H.g('archive')}<span>${saveAll ? 'FEWER SAVES' : 'ALL SAVES'}</span></button></div>
      <div class="slg${saveAll ? ' all' : ''}" data-ledger="${saveAll ? 9999 : 3}"><div class="wc-wait">Reading the save folders…</div></div>`;
  }
  const DSH = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'];
  const MON = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
  const isAuto = nm => /^autosave/i.test(nm);
  const autoDate = nm => (nm.match(/^autosave_?(.*?)(\.sav)?$/i) || [])[1] || nm;
  function ledgerHtml(sv, n) {
    const cur = S.st.save.path, rows = sv.saves.slice(0, n);
    if (!rows.length) return '<div class="wc-wait">No saves found.</div>';
    let day = null;
    return rows.map(x => {
      const ymd = String(x.modified).slice(0, 10), out = [];
      if (ymd !== day) {
        day = ymd;
        const [y, m, d] = ymd.split('-').map(Number), cnt = sv.saves.filter(z => String(z.modified).startsWith(ymd)).length;
        const when = y && m && d ? `${DSH[new Date(y, m - 1, d).getDay()]} · ${d} ${MON[m - 1]} ${y}` : ymd;
        out.push(`<div class="slg-d"><b>${when}</b><span>${cnt} ${cnt === 1 ? 'SAVE' : 'SAVES'}</span></div>`);
      }
      const now = x.path === cur, pin = sv.pinned === x.path, nm = H.fileOf(x.name), au = isAuto(nm);
      out.push(`<button class="slg-r${au ? ' au' : ''}${now ? ' now' : ''}" data-path="${esc(x.path)}" title="${esc(x.name)} · ${esc(x.modified)}"><span class="t">${esc(String(x.modified).slice(11, 16))}</span><span class="mk">${now ? '▶' : pin ? H.g('pin') : ''}</span><span class="n">${au ? `<span class="ak">AUTO</span><b>${esc(autoDate(nm))}</b>` : `<b>${esc(nm.replace(/\.sav$/i, ''))}</b>`}</span><small class="sz">${(x.size / 1048576).toFixed(1)} MB</small></button>`);
      return out.join('');
    }).join('');
  }
  async function fillLedger(d) {
    const box = d.querySelector('[data-ledger]'); if (!box) return;
    let sv;
    try { sv = await A.saves(); } catch (e) { box.innerHTML = '<div class="wc-wait">Could not read the save folders.</div>'; return; }
    if (!box.isConnected) return;
    box.innerHTML = ledgerHtml(sv, +box.dataset.ledger);
    const all = d.querySelector('[data-all]');
    if (all && sv.saves.length <= 3 && !saveAll) all.disabled = true;
  }

  // empire: your empire (asked once in a multiplayer save), then every empire in the save
  const playedBy = p => (p.name ? `played by ${esc(p.name)}` : 'Your empire');
  const subOf = c => (isMine(c) || (!isMP() && c.id === V().default) ? 'Your empire'
    : [c.federation ? `${c.federation.role} · ${c.federation.name}` : '', c.overlord ? `Subject of ${c.overlord.name}` : '', c.kind].filter(Boolean)[0] || '');
  // with "your intel only", empires you haven't met stay unnamed here too
  const hush = c => pref('intel') === 'intel' && !c.you && c.met === false;
  const pickRow = (c, right, sub, attr) => {
    const cur = c.id === V().country, h = hush(c), nm = h ? 'Unidentified empire' : c.name;
    return `<button class="pick-r${cur ? ' now' : ''}" ${attr || `data-vas="${c.id}"`} data-q="${esc((nm + ' ' + (h ? '' : sub || '')).toLowerCase())}">${h ? flagImg(null, 24) : flagImg(c, 24)}<span class="pick-n"><b>${esc(nm)}</b><small>${h ? esc(c.kind || '') : sub == null ? esc(subOf(c)) : sub}</small></span>${right || ''}${cur && viewAsId() != null ? '<span class="pick-v">VIEWING</span>' : ''}</button>`;
  };
  const gh = (cls, label, right) => `<div class="pick-gh${cls ? ' ' + cls : ''}">${gi('players')}<span>${label}</span><span>${right}</span></div>`;
  const YOURS = '<span class="pick-tag me">YOURS</span>';
  function playerPart() {
    const pl = players();
    if (!isMP()) {
      const c = byId(V().default);
      return c ? `<div class="pick-g pls">${gh('', 'YOUR EMPIRE', '')}${pickRow(c, YOURS, 'Your empire')}</div>` : '';
    }
    const n = `${pl.length} PLAYERS`;
    if (asking()) {
      const q = p => `data-q="${esc((p.c.name + ' ' + (p.name || '')).toLowerCase())}"`;
      return `<div class="ask-q"><div class="ask-h">${gi('empire')}<b>WHICH EMPIRE IS YOURS?</b><span>${n} in this save · asked once per campaign</span></div>
        <div class="ask-t">${pl.map(p => `<button class="ask-b" data-me="${p.c.id}" ${q(p)}>${flagImg(p.c, 34)}<span><b>${esc(p.c.name)}</b><small>${playedBy(p)}</small></span></button>`).join('')}</div></div>`;
    }
    const mine = byId(meId()), others = pl.filter(p => !isMine(p.c));
    return `<div class="mine1">${gi('empire')}<span class="mine1-k">YOUR EMPIRE</span>${flagImg(mine, 20)}<b>${esc(mine.name)}</b><button class="mine1-c" data-me-reset title="Say which empire is yours again">CHANGE</button></div>
      ${others.length ? `<div class="pick-g pls">${gh('', 'OTHER PLAYERS', others.length)}${others.map(p => pickRow(p.c, '', playedBy(p))).join('')}</div>` : ''}`;
  }
  function empCol() {
    const e = E(), as = viewAsId() != null ? shown() : null;
    const groups = e ? e.groups.filter(g => g.empires.length).map(g => `<div class="pick-g"><div class="pick-gh"><span>${esc(up(g.name))}</span><span>${g.empires.length}</span></div>${g.empires.map(c => pickRow(c, c.met ? '' : '<span class="pick-nm">NOT MET</span>')).join('')}</div>`).join('') : '';
    return `<div class="pick">
      <label class="field pick-f"><span>${H.g('find')}FIND</span><input type="text" placeholder="Empire name" data-pkq autocomplete="off" spellcheck="false" aria-label="Find an empire"></label>
      <div class="pick-l">${playerPart()}${as ? `<div class="pick-g">${gh('', 'VIEWING AS', '')}${pickRow(as)}</div>` : ''}${groups}</div>
    </div>`;
  }

  // display: durations, the paper and other empires
  const dispCol = () => `<div class="wc-disp">
      <div class="wc-sw"><span class="wc-sub">${gi('time')}DURATIONS</span><span class="seg mini"><button data-pp="time:ym" title="3 years 4 months">3 YR 4 MO</button><button data-pp="time:dec" title="3.3 years">3.3 YR</button></span></div>
      <div class="wc-sw"><span class="wc-sub">${gi('paper')}PAPER</span><span class="seg mini"><button data-pp="paper:day" title="Day: today's light paper"><i class="paper-sw day" aria-hidden="true"></i>DAY</button><button data-pp="paper:blackout" title="Blackout: charcoal paper with bone ink, for the dark"><i class="paper-sw blackout" aria-hidden="true"></i>BLACKOUT</button></span></div>
      <div class="wc-sw"><span class="wc-sub">${gi('intel')}OTHER EMPIRES</span><span class="seg mini"><button data-pp="intel:all" title="Everything the save knows">${H.g('look')}ALL</button><button data-pp="intel:intel" title="Only what your intel would show in-game">${H.g('intel')}INTEL</button><button data-pp="intel:off" title="Hide other empires">${H.g('hidden')}OFF</button></span></div>
      <p class="wc-note">${pref('intel') === 'intel' ? 'Empires and the Map show other empires only as far as your intel reaches, as in the game. The Map leaves out systems you have not explored.' : pref('intel') === 'off' ? 'Empires shows only your own empire; the Map shows your explored space with every other empire unnamed. Viewing as another empire still works from the Empire list.' : 'Empires and the Map show everything the save records about other empires.'}</p>
    </div>`;

  function bandHtml() {
    const col = (k, body) => `<div class="wc-col" data-box="${k}">${secHead(k)}${body}</div>`;
    return `<div class="wc-cols">${col('save', saveCol())}${col('emp', empCol())}${col('disp', dispCol())}</div>${MF.ed ? MF.ed.strip() : ''}
      <button class="wc-fold" data-x title="Fold up (Esc)">▲ FOLD UP <kbd>ESC</kbd></button>`;
  }
  function place() {
    const d = $('#wc'), sc = $('#wcScrim'); if (!d) return;
    const ar = $('#app').getBoundingClientRect(), top = Math.round($('#menu').getBoundingClientRect().bottom + 3 - ar.top);
    d.style.top = `${top}px`; sc.style.top = `${top}px`;
  }
  function renderBand() {
    const d = $('#wc'); if (!d || !on || !S.st) return;
    const q = d.querySelector('[data-pkq]'), qv = q ? q.value : '', focused = q && document.activeElement === q;
    d.innerHTML = bandHtml();
    place();
    fillLedger(d);
    paintPrefs();
    const qi = d.querySelector('[data-pkq]');
    if (qi && qv) { qi.value = qv; filter(qi); }
    if (qi && focused) qi.focus({preventScroll: true});
  }
  function filter(qi) {
    const r = $('#wc'), v = qi.value.trim().toLowerCase();
    $$('.pick-r, .ask-b', r).forEach(x => { x.style.display = !v || (x.dataset.q || '').includes(v) ? '' : 'none'; });
    $$('.pick-g', r).forEach(g => { g.style.display = $$('.pick-r', g).some(x => x.style.display !== 'none') ? '' : 'none'; });
  }
  function open(k, flash) {
    if (!S.st) return;
    if (k) sec = k;
    const d = $('#wc');
    if (!on) { on = true; d.classList.add('open'); $('#wcScrim').classList.add('on'); }
    renderBand();
    paintEar();
    if (flash) {
      const b = d.querySelector(`[data-box="${sec}"]`);
      if (b) { b.classList.remove('flash'); void b.offsetWidth; b.classList.add('flash'); }
    }
    if (sec === 'emp') setTimeout(() => { const i = d.querySelector('[data-pkq]'); if (i && on) i.focus({preventScroll: true}); }, 30);
  }
  function close() {
    if (!on) return false;
    on = false; saveAll = false;
    $('#wc').classList.remove('open'); $('#wcScrim').classList.remove('on');
    const f = document.activeElement; if (f && $('#wc').contains(f)) f.blur();
    paintEar();
    return true;
  }

  // ------------------------------------------------------------------ painting
  function paintPrefs() {
    $$('[data-pp]').forEach(b => { const [k, v] = b.dataset.pp.split(':'); const x = pref(k) === v; b.classList.toggle('on', x); b.setAttribute('aria-pressed', x); });
  }
  function paintEar() {
    const box = $('#ctlEar'); if (!box || !S.st) return;
    box.innerHTML = earHtml();
    $$('[data-cell]', box).forEach(c => c.toggleAttribute('data-on', on && (c.dataset.cell === sec || c.dataset.cell === 'all')));
  }
  // the strip under the menu while you look at the save from another empire's side
  function paintStrip() {
    let strip = $('#vas');
    const id = viewAsId(), c = id != null ? shown() : null;
    if (!c) { if (strip) strip.remove(); return; }
    if (!strip) { strip = document.createElement('div'); strip.id = 'vas'; strip.className = 'vas'; $('#menu').insertAdjacentElement('afterend', strip); }
    const home = byId(homeId());
    strip.innerHTML = `<span class="vas-k">${H.g('empire')}VIEWING AS</span>${flagImg(c, 24)}<b>${esc(c.name)}</b><span class="vas-d">Everything below is from their side${pref('intel') === 'intel' ? ', with their intel' : ''}</span>
      <button class="vas-b" data-vasback>${H.g('back')}BACK TO ${esc(up(home ? home.name : 'your empire'))}</button>`;
  }
  function paint() {
    if (!S.st) return;
    paintEar(); paintStrip();
    if (on) renderBand(); else paintPrefs();
  }

  // ------------------------------------------------------------------ events
  document.addEventListener('click', ev => {
    const t = ev.target;
    const c = t.closest('[data-cell]');
    if (c) {
      ev.preventDefault();
      const all = c.dataset.cell === 'all', k = all ? sec : c.dataset.cell;
      if (on && (all || k === sec)) close(); else open(k, !all);
      return;
    }
    if (t.closest('#wcScrim')) { close(); return; }
    const p = t.closest('[data-pp]');
    if (p) { ev.preventDefault(); const [k, v] = p.dataset.pp.split(':'); setPref(k, v); return; }
    if (t.closest('[data-vasback]')) { setViewAs(null); return; }
    if (!t.closest('#wc')) return;
    let b;
    if (t.closest('[data-x]')) close();
    else if (t.closest('[data-follow]')) { close(); if ((S.status || {}).pinned) A.selectSave(null); }
    else if (t.closest('[data-all]')) { saveAll = !saveAll; renderBand(); }
    else if ((b = t.closest('[data-path]'))) { close(); if (b.dataset.path !== S.st.save.path || (S.status || {}).pinned !== b.dataset.path) A.selectSave(b.dataset.path); }
    else if ((b = t.closest('[data-me]'))) setMe(+b.dataset.me);
    else if (t.closest('[data-me-reset]')) setMe(null);
    else if ((b = t.closest('[data-vas]'))) { close(); setViewAs(+b.dataset.vas); }
  });
  document.addEventListener('input', ev => { if (ev.target.matches && ev.target.matches('#wc [data-pkq]')) filter(ev.target); });
  document.addEventListener('keydown', ev => {
    const c = ev.target.closest && ev.target.closest('span[data-cell]');
    if (c && (ev.key === 'Enter' || ev.key === ' ')) { ev.preventDefault(); c.click(); }
  });
  window.addEventListener('resize', () => { if (on) place(); });

  // ------------------------------------------------------------------ hooks for core.js
  let seen = null, noted = null, synced = null;
  const asked = new Set();
  MF.ctl = {
    mount() {
      if ($('#wc')) return;
      const d = document.createElement('section');
      d.id = 'wc'; d.className = 'wc'; d.setAttribute('role', 'dialog'); d.setAttribute('aria-label', 'Wire control');
      const sc = document.createElement('div'); sc.id = 'wcScrim'; sc.className = 'wc-scrim';
      $('#app').append(sc, d);
    },
    status(m) { if (m !== mode) { mode = m; paintEar(); } },
    // a new state: repaint, keep a remembered choice, say what changed. True when it said something.
    state() {
      if (!S.st) return false;
      paint();
      const v = V(), key = campaign(), m = meId();
      let said = false;
      if (v.note && noted !== S.st.gen) { noted = S.st.gen; MF.toast(v.note, 'warning'); said = true; }
      // the server forgets a choice when it restarts: ask once more for your remembered empire
      if (isMP() && m != null && m !== v.country && !v.chosen && !v.note && synced !== S.st.gen) {
        synced = S.st.gen; A.selectEmpire(m, `Switching to ${(byId(m) || {}).name || 'your empire'}`);
      }
      const now = {key, country: v.country};
      if (!said && seen && seen.key === now.key && seen.country !== now.country) {
        MF.toast(viewAsId() != null ? `Viewing as ${shown().name}` : `Showing ${shown().name}`); said = true;
      }
      seen = now;
      // a multiplayer save asks once which empire is yours
      if (asking() && !asked.has(key)) { asked.add(key); open('emp', true); }
      return said;
    },
    open(k) { open(k || 'save', true); },
    toggle() { if (on) close(); else open(sec, false); },
    esc() { return close(); },
    isOpen: () => on,
    // for the views: which empire is yours, and the one being shown
    meId, viewAsId, asking
  };
})();
