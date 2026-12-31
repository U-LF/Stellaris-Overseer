/* STATE WIRE core: state, routing + deep links, the top bar and live status, overlay windows
 * (Copy brief, game setup, manual) and the keyboard. Starts when the first save arrives. */
(function () {
  'use strict';
  const A = window.Overseer;
  const MF = window.MF = {};
  const $ = (s, r) => (r || document).querySelector(s);
  const $$ = (s, r) => [...(r || document).querySelectorAll(s)];
  const esc = A.esc, NF = A.NOT_FOUND;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const reduced = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  MF.$ = $; MF.$$ = $$;

  // ------------------------------------------------------------------ persistence
  const LS = (() => { try { return JSON.parse(localStorage.getItem('statewire') || '{}'); } catch (e) { return {}; } })();
  const saveLS = () => { try { localStorage.setItem('statewire', JSON.stringify(LS)); } catch (e) { /* private mode */ } };
  MF.LS = LS; MF.saveLS = saveLS;

  const VIEWS = [['overview', 'OVERVIEW'], ['economy', 'ECONOMY'], ['planets', 'PLANETS'], ['megastructures', 'MEGASTRUCTURES'], ['military', 'MILITARY'], ['empires', 'EMPIRES'], ['research', 'RESEARCH'], ['techtree', 'TECH TREE']];
  MF.VIEWS = VIEWS;
  // the key that opens each: 1 to 9, then 0
  const keyOf = i => (i + 1) % 10;
  const S = MF.S = {
    view: null, st: null, status: A.status(),
    res: LS.res || 'energy', planet: null, overlay: null, ptab: LS.ptab === 'new' || LS.ptab === 'people' ? LS.ptab : 'colonies',
    stale: new Set(VIEWS.map(v => v[0]))
  };

  // ------------------------------------------------------------------ html helpers shared by the views
  // alert levels: the War Ministry's poster-cut glyphs (solid octagon / triangle for the serious ones,
  // the boxed outline triangle for warnings, the ring for notices)
  const LVG = {critical: 'Critical', serious: 'Serious', warning: 'Warning', info: 'Notice', good: 'All clear'};
  const BARCLS = {'█': '', '▓': 'mid', '▒': 'low'};
  const G = {
    critical: '<path d="M8 2h8l6 6v8l-6 6H8l-6-6V8z"/><path class="k" d="M10.6 6.5h2.8l-.5 8h-1.8zM12 16.6a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3z"/>',
    serious: '<path d="M12 2l11 19.5H1z"/><path class="k" d="M10.7 8.5h2.6l-.4 7h-1.8zM12 16.8a1.4 1.4 0 1 1 0 2.8 1.4 1.4 0 0 1 0-2.8z"/>',
    warning: '<path d="M12 2.5l10.5 18.5h-21z" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linejoin="round"/><path d="M10.8 9h2.4l-.4 6h-1.6zM12 16.4a1.3 1.3 0 1 1 0 2.6 1.3 1.3 0 0 1 0-2.6z"/>',
    info: '<circle cx="12" cy="12" r="9.5" fill="none" stroke="currentColor" stroke-width="2.6"/><path d="M10.8 10.2h2.4v7.3h-2.4zM12 5.8a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3z"/>',
    good: '<circle cx="12" cy="12" r="10"/><path class="k" d="M7 12.4l3.3 3.3L17.2 8.8l-1.7-1.7-5.2 5.2-1.6-1.6z"/>',
    copy: '<path d="M3 11.5L21 4l-5.5 16-4.2-6.3z"/>',
    check: '<path d="M4 12.5l5 5L20.5 6l-2.4-2.4-9.1 9.1-2.6-2.6z"/>',
    // wire control: the save being read (a dispatch sheet), follow the newest (a mast), a chosen save (a pin), every save (a cabinet)
    save: '<path fill-rule="evenodd" d="M5 2h9.6L20 7.4V22H5zM14 3.6V8h4.4zM8 11.4h8.4v1.8H8zM8 14.8h8.4v1.8H8zM8 18.2h5.4V20H8z"/>',
    live: '<path d="M12 7.25a2.1 2.1 0 1 1 0 4.2 2.1 2.1 0 0 1 0-4.2zM11 11.6h2l3.2 10.4h-2.5L12 16.6 10.3 22H7.8zM7.3 4.6l1.7 1.7a4.3 4.3 0 0 0 0 6.1l-1.7 1.7a6.7 6.7 0 0 1 0-9.5zM16.7 4.6a6.7 6.7 0 0 1 0 9.5l-1.7-1.7a4.3 4.3 0 0 0 0-6.1zM4.4 1.8l1.7 1.7a8.3 8.3 0 0 0 0 11.7l-1.7 1.7a10.7 10.7 0 0 1 0-15.1zM19.6 1.8a10.7 10.7 0 0 1 0 15.1l-1.7-1.7a8.3 8.3 0 0 0 0-11.7z"/>',
    pin: '<path d="M8 2h8v2.2h-1.4v5l3.4 3.4V15h-4.8v7h-2.4v-7H6v-2.4l3.4-3.4v-5H8z"/>',
    archive: '<path fill-rule="evenodd" d="M3 2.5h18V11H3zM3 13h18v8.5H3zM8.5 5.6h7v2.2h-7zM8.5 16.1h7v2.2h-7z"/>',
    // whose empire (a pennant), human players (two busts), how things are shown (sliders), durations (an hourglass)
    empire: '<path d="M4 2h2.4v20H4zM7.8 3.2H20l-3.4 4.6 3.4 4.6H7.8z"/>',
    players: '<path d="M8 11a3.6 3.6 0 1 0 0-7.2A3.6 3.6 0 0 0 8 11zm8.5 0a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM1.5 20c0-3.6 2.9-6.6 6.5-6.6s6.5 3 6.5 6.6zm14 0c0-2.2-.8-4.2-2.2-5.6.9-.4 1.9-.6 3.2-.6 3 0 5.5 2.6 5.5 6.2z"/>',
    display: '<path d="M3 6h9v2.4H3zM16.6 6H21v2.4h-4.4zM3 15.6h4.4V18H3zM12 15.6h9V18h-9zM12.2 3.6h4.2v7.2h-4.2zM7.6 13.2h4.2v7.2H7.6z"/>',
    time: '<path d="M5 2h14v3.2c0 2.8-1.8 4.9-4.6 6.8 2.8 1.9 4.6 4 4.6 6.8V22H5v-3.2c0-2.8 1.8-4.9 4.6-6.8C6.8 10.1 5 8 5 5.2zm2.6 2.4v.8c0 1.8 1.5 3.4 4.4 5.2 2.9-1.8 4.4-3.4 4.4-5.2v-.8zm4.4 9.7c-2.4 1.5-3.7 2.8-4.2 4.3h8.4c-.5-1.5-1.8-2.8-4.2-4.3z"/>',
    paper: '<path fill-rule="evenodd" d="M3 3h18v18H3zm2 2v14h14V5z"/><path d="M5 5h7v14H5zM14 8h3.5v1.6H14zm0 3.2h3.5v1.6H14zm0 3.2h3.5v1.6H14z"/>',
    // intel (a telescope), everything the save knows (an eye), other empires off (a struck eye), needs more intel (a padlock)
    intel: '<path d="M2.6 13.4l13-7.5 2.2 3.8-13 7.5zM15.66 5.4l3.46-2 2.6 4.5-3.46 2zM2.93 14.36l-1.73 1 1.2 2.08 1.73-1zM9.8 13h1.8l3.8 9h-2.3l-2.4-5.6L8.3 22H6z"/>',
    look: '<path d="M12 5C6.6 5 3 9.6 1.6 12 3 14.4 6.6 19 12 19s9-4.6 10.4-7C21 9.6 17.4 5 12 5zm0 11.2a4.2 4.2 0 1 1 0-8.4 4.2 4.2 0 0 1 0 8.4zm0-2.4a1.8 1.8 0 1 0 0-3.6 1.8 1.8 0 0 0 0 3.6z"/>',
    hidden: '<path d="M3.3 1.6L22.4 20.7l-1.7 1.7-3.6-3.6c-1.5.7-3.2 1.2-5.1 1.2-5.4 0-9-4.6-10.4-7 .9-1.5 2.5-3.8 4.9-5.4L1.6 3.3zM12 5c5.4 0 9 4.6 10.4 7-.7 1.2-1.8 2.8-3.3 4.2L16 13.1c.1-.4.2-.7.2-1.1A4.2 4.2 0 0 0 12 7.8c-.4 0-.8.1-1.1.2L8.6 5.7C9.7 5.3 10.8 5 12 5z"/>',
    lock: '<path d="M6 10V7.5a6 6 0 0 1 12 0V10h1.5v12h-15V10zm2.6 0h6.8V7.5a3.4 3.4 0 0 0-6.8 0zM11 14.2v4h2v-4z"/>',
    // search a list (a magnifier), back to your own empire (a return arrow)
    find: '<path fill-rule="evenodd" d="M10 2.5a7.5 7.5 0 0 1 6 12l5.7 5.7-1.8 1.8-5.7-5.7A7.5 7.5 0 1 1 10 2.5zm0 2.6a4.9 4.9 0 1 0 0 9.8 4.9 4.9 0 0 0 0-9.8z"/>',
    back: '<path d="M10 4L2 12l8 8v-5.2c5.4 0 9 1.6 12 5.2-1.2-5.6-4.8-10.4-12-11.2z"/>',
    // a folded newspaper: the program's version ("edition")
    edition: '<path fill-rule="evenodd" d="M2 3.5h16v15.3a1.2 1.2 0 0 0 2.4 0V8H22v10.8a3.7 3.7 0 0 1-3.7 3.7H5.6A3.6 3.6 0 0 1 2 18.9zM5 6.6h10v4.6H5zM5 13.2h10V15H5zM5 16.6h7V18.4H5z"/>',
    // an arrow into a tray: download and install
    update: '<path d="M10.8 2h2.4v10.4l3.7-3.7 1.7 1.7L12 17 5.4 10.4l1.7-1.7 3.7 3.7zM2.5 15h2.6v4.4h13.8V15h2.6v7h-19z"/>',
    // a box with an arrow out: opens a page in the browser
    ext: '<path d="M13.5 2.5h8v8h-2.6V6.9l-7.6 7.6-1.8-1.8 7.6-7.6h-3.6zM2.5 5.5h8.6v2.6h-6v11.3h11.3v-6h2.6v8.6H2.5z"/>'
  };
  const FIT_SHORT = {weapon: 'WPN', missile: 'MSL', point_defence: 'PD', strike_craft: 'CRAFT', shield: 'SHD', armor: 'ARM', hull: 'HULL'};
  const SIZE_TAG = {small: 'S', medium: 'M', large: 'L', extra_large: 'XL', titanic: 'T', point_defence: 'PD', torpedo: 'G'};
  const H = MF.H = {
    esc, NF, LVG,
    g: (k, cls) => `<svg class="g ${cls || ''}" viewBox="0 0 24 24" aria-hidden="true">${G[k] || ''}</svg>`,
    na: () => `<span class="na" title="${NF}">–</span>`,
    n: (v, d) => v == null ? H.na() : A.num(v, d == null ? 0 : d),
    sh: v => v == null ? H.na() : A.short(v),
    // signed number with a direction glyph; the glyph carries the meaning, colour only repeats it
    sg: (v, f) => v == null ? H.na() : `<span class="num ${v > 0 ? 'up' : v < 0 ? 'dn' : 'zero'}">${A.signed(v, f)}</span>`,
    // printed bar: a halftone track with an ink fill (red = expense / short, hatched = critical)
    bar(frac, cls, ch) {
      const f = Math.max(0, Math.min(1, frac || 0));
      return `<span class="bb ${BARCLS[ch || '█'] || ''} ${cls || ''}" aria-hidden="true"><i style="width:${(f * 100).toFixed(2)}%"></i></span>`;
    },
    // diverging bar: negatives grow left from the axis in red, positives right in ink
    dv(v, max) {
      const w = max ? Math.min(1, Math.abs(v || 0) / max) * 50 : 0;
      return `<span class="bb dv" aria-hidden="true"><i class="${v < 0 ? 'neg' : 'pos'}" style="width:${w.toFixed(2)}%"></i></span>`;
    },
    cells: (k, n) => `<span class="cells" aria-hidden="true">${'<b></b>'.repeat(Math.max(0, Math.min(k, n)))}${'<i></i>'.repeat(Math.max(0, n - k))}</span>`,
    url: (cat, key) => key ? A.gfx(cat, key) : null,
    img(cat, key, cls, title) {
      const u = key ? A.gfx(cat, key) : null;
      return u ? `<img class="${cls || 'ico'}" src="${u}" alt=""${title ? ` title="${esc(title)}"` : ''} draggable="false">` : '';
    },
    /* a resource's picture, or a plain dot of the same size for one that has none (a mod's), so rows keep their columns */
    res(key, cls) {
      cls = cls || 'ico s';
      return H.img('resources', key, cls) || `<i class="${cls} none"></i>`;
    },
    // tech icon from the game files (full colour), or a lettered plate
    ti(t, px, cls) {
      if (!t) return `<span class="ti none ${cls || ''}" style="width:${px}px;height:${px}px">?</span>`;
      const u = A.techIcon(t);
      return u ? `<img class="ti ${cls || ''}" src="${u}" style="width:${px}px;height:${px}px" alt="" draggable="false">`
        : `<span class="ti none ${cls || ''}" style="width:${px}px;height:${px}px" aria-hidden="true">${esc((t.area || '?')[0].toUpperCase())}</span>`;
    },
    // panel title: a red tab set into the top rule, with an optional paper chip on the right
    ttl(text, right) {
      return `<div class="ttl"><span>${esc(String(text).toUpperCase())}</span></div>${right ? `<div class="ttr">${right}</div>` : ''}`;
    },
    // a ship design's loadout in one line: how many modules of each kind
    loadout(fit) {
      const n = {};
      for (const g of fit) for (const it of g.items) if (FIT_SHORT[it.role]) n[it.role] = (n[it.role] || 0) + it.count;
      return Object.keys(FIT_SHORT).filter(k => n[k]).map(k => `<span class="lo lo-${k}" title="${n[k]} ${esc(k.replace('_', ' '))} module${n[k] > 1 ? 's' : ''}"><b>${n[k]}</b>${FIT_SHORT[k]}</span>`).join('');
    },
    // ... and every module it carries, by the part of the ship it fills
    fit(fit) {
      return fit.map(g => `<div class="fg"><span class="fgn">${esc(g.name.toUpperCase())}</span><span class="fgi">${g.items.map(it => `<span class="fi fi-${it.role}"><b>${it.count}×</b>${esc(it.name)}${it.size && SIZE_TAG[it.size] && g.key !== 'core' ? `<i title="${esc(it.size.replace('_', ' '))} slot">${SIZE_TAG[it.size]}</i>` : ''}${it.damage ? `<small>${esc(it.damage)}</small>` : ''}</span>`).join('')}</span></div>`).join('') || '<div class="empty">No modules recorded</div>';
    },
    // level icon: the glyph carries the level (red box for the serious ones, red outline for warnings, ink ring for notices)
    lv: lv => `<span class="lv ${lv}" title="${LVG[lv] || lv}" aria-label="${LVG[lv] || lv}">${H.g(lv)}</span>`,
    fileOf: name => String(name || '').split(/[\\/]/).pop(),
    dirOf: name => { const p = String(name || '').split(/[\\/]/); p.pop(); return p.join('/'); }
  };

  // ------------------------------------------------------------------ views + routing
  MF.views = {};
  function renderView(v, enter) {
    const el = $('#v-' + v);
    if (!el || !MF.views[v]) return;
    const keep = enter ? 0 : el.scrollTop;
    MF.views[v].render(el, S.st, !!enter);
    if (!enter && v !== 'techtree') el.scrollTop = keep;
    S.stale.delete(v);
    if (v === S.view) paintFind();
  }
  MF.renderView = renderView;
  MF.rerender = () => renderView(S.view, false);

  // a new page feeds off the teleprinter: a short stepped line-feed reveal
  function feed(el) {
    if (reduced()) return;
    el.classList.remove('enter'); void el.offsetWidth; el.classList.add('enter');
    clearTimeout(feed.t);
    feed.t = setTimeout(() => el.classList.remove('enter'), 320);
  }

  function go(v, o) {
    o = o || {};
    if (!MF.views[v]) v = 'overview';
    const changed = v !== S.view;
    if (changed && S.planet != null) closePlanet(true);
    S.view = v;
    $$('.view').forEach(x => x.classList.toggle('on', x.dataset.v === v));
    $$('#menu a').forEach(a => { a.classList.toggle('on', a.dataset.v === v); a.setAttribute('aria-current', a.dataset.v === v ? 'page' : 'false'); });
    if (changed || S.stale.has(v)) renderView(v, changed);
    if (changed) { feed($('#v-' + v)); if (v !== 'techtree') $('#v-' + v).scrollTop = 0; }
    if (!o.noHash) writeHash();
  }
  MF.go = go;

  let lastHash = null;
  function writeHash() {
    let h;
    if (S.overlay === 'copy' || S.overlay === 'galaxy' || S.overlay === 'naval') h = S.overlay;
    else if (S.view === 'economy') h = 'economy/' + S.res;
    else if (S.view === 'planets' && S.planet != null) h = 'planets/' + S.planet;
    else if (S.view === 'planets' && (S.ptab === 'new' || S.ptab === 'people')) h = 'planets/' + S.ptab;
    else if (S.view === 'techtree') h = MF.treeHash ? MF.treeHash() : 'techtree';
    else if (S.view === 'empires') h = MF.empHash ? MF.empHash() : 'empires';
    else h = S.view || 'overview';
    lastHash = h;
    if (decodeURIComponent(location.hash.slice(1)) !== h) history.replaceState(null, '', '#' + h);
  }
  MF.writeHash = writeHash;

  function applyHash(initial) {
    const h = decodeURIComponent(location.hash.slice(1));
    const i = h.indexOf('/');
    const a = (i < 0 ? h : h.slice(0, i)).toLowerCase(), b = i < 0 ? '' : h.slice(i + 1);
    if (a === 'copy' || a === 'galaxy' || a === 'naval') { if (initial || !S.view) go('overview', {noHash: true}); openOverlay(a); return; }
    if (a === 'saves') { go(S.view || 'overview'); if (MF.ctl) MF.ctl.open('save'); return; }
    if (S.overlay && S.overlay !== 'help') closeOverlay(true);
    if (a === 'economy') { if (b && resList().some(r => r.key === b)) { S.res = b; LS.res = b; saveLS(); S.stale.add('economy'); } go('economy'); return; }
    if (a === 'planets') {
      go('planets', {noHash: true});
      if (b === 'new' || b === 'people' || (b === '' && (S.ptab === 'new' || S.ptab === 'people'))) { closePlanet(true); MF.setPtab(b || S.ptab, true); writeHash(); }
      else if (b !== '' && !isNaN(+b) && (S.st.report.planets || [])[+b]) { MF.setPtab('colonies', true); openPlanet(+b); }
      else { closePlanet(true); MF.setPtab('colonies', true); writeHash(); }
      return;
    }
    if (a === 'techtree') { go('techtree', {noHash: true}); if (b && MF.treeRoute) MF.treeRoute(b); writeHash(); return; }
    if (a === 'fleets' || a === 'starbases') { go('military'); return; }
    if (a === 'empires') { if (MF.empRoute) MF.empRoute(b); S.stale.add('empires'); go('empires', {noHash: true}); writeHash(); return; }
    go(MF.views[a] ? a : 'overview');
  }
  window.addEventListener('hashchange', () => { const h = decodeURIComponent(location.hash.slice(1)); if (h !== lastHash) applyHash(false); });
  // Gestalt empires have no use for consumer goods, and machine intelligences none for food: the game's
  // own top bar leaves them out, so a frozen stockpile of either is hidden while nothing flows in or out.
  function unusedRes(x) {
    const h = S.st.report.header || {}, ks = (h.ethics || []).map(e => e.key);
    const unused = ks.includes('ethic_gestalt_consciousness') && x.key === 'consumer_goods'
      || (h.authority || {}).key === 'auth_machine_intelligence' && x.key === 'food';
    const flow = v => v != null && Math.abs(v) >= 0.05;
    return unused && !flow(x.income) && !flow(x.expense) && !flow(x.net);
  }
  MF.unusedRes = unusedRes;
  const resList = () => ((S.st.report.economy || {}).resources || []).filter(x => (x.stockpile != null || x.net != null) && !unusedRes(x));
  MF.resList = resList;

  // ------------------------------------------------------------------ actions (anything that leads somewhere)
  MF.act = function (s, el) {
    const i = s.indexOf(':'), k = i < 0 ? s : s.slice(0, i), a = i < 0 ? '' : s.slice(i + 1);
    if (k === 'view') go(a);
    else if (k === 'res') { S.res = a; LS.res = a; saveLS(); if (S.view === 'economy') { renderView('economy', false); writeHash(); } else { S.stale.add('economy'); go('economy'); } }
    else if (k === 'planet') openPlanet(+a);
    else if (k === 'tech') MF.openTech && MF.openTech(a);
    else if (k === 'overlay') openOverlay(a);
    else if (k === 'fleet') showFleet(a);
    else if (k === 'people' || k === 'colonies') { closePlanet(true); MF.setPtab(k, true); S.stale.add('planets'); go('planets'); }
  };
  document.addEventListener('click', e => {
    const el = e.target.closest('[data-act]');
    if (!el || el.closest('[data-noact]')) return;
    e.preventDefault();
    MF.act(el.dataset.act, el);
  });
  document.addEventListener('keydown', e => {
    if ((e.key === 'Enter' || e.key === ' ') && e.target.matches && e.target.matches('[data-act]:not(button):not(a)')) { e.preventDefault(); MF.act(e.target.dataset.act, e.target); }
  });
  function showFleet(id) {
    go('military');
    const row = $(`#v-military [data-fid="${CSS.escape(String(id))}"]`);
    if (!row) return;
    row.scrollIntoView({block: 'center', behavior: reduced() ? 'auto' : 'smooth'});
    row.classList.remove('flash'); void row.offsetWidth; row.classList.add('flash');
  }

  // ------------------------------------------------------------------ the empire's colour
  // The paper prints in the empire's own colour: the flag colour that needs the least change to read
  // well on the newsprint (dark enough for bone text on it, light enough to tell from the ink),
  // with the primary colour preferred. Grey, black and white flags keep the State Wire red.
  const lin = c => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
  const gam = c => 255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
  function toLch([r, g, b]) {
    const [R, G2, B] = [lin(r), lin(g), lin(b)];
    const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G2 + 0.0514459929 * B);
    const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G2 + 0.1073969566 * B);
    const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G2 + 0.6299787005 * B);
    const L = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    const a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    const bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    return [L, Math.hypot(a, bb), Math.atan2(bb, a)];
  }
  function fromLch(L, C, h) {
    const a = C * Math.cos(h), b = C * Math.sin(h);
    const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3;
    const R = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
    const G2 = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
    const B = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
    return [R, G2, B];
  }
  // the most chroma the colour keeps at this lightness while staying inside sRGB
  function inGamut(L, C, h) {
    const ok = c => fromLch(L, c, h).every(v => v >= -1e-4 && v <= 1.0001);
    if (ok(C)) return fromLch(L, C, h).map(v => Math.round(gam(Math.min(1, Math.max(0, v)))));
    let lo = 0, hi = C;
    for (let i = 0; i < 18; i++) { const mid = (lo + hi) / 2; if (ok(mid)) lo = mid; else hi = mid; }
    return fromLch(L, lo, h).map(v => Math.round(gam(Math.min(1, Math.max(0, v)))));
  }
  const lum = ([r, g, b]) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
  const contrast = (x, y) => { const a = lum(x), b = lum(y); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); };
  const BONE = [239, 230, 214], INK = [18, 17, 16];
  const ACC_DEFAULT = {acc: [158, 22, 22], hi: [184, 29, 29], lt: [255, 138, 118]};
  function empireAccent(colors) {
    const cands = (colors || []).map((c, i) => c && {c, i, lch: toLch(c)}).filter(x => x && x.lch[1] >= 0.055);
    if (!cands.length) return ACC_DEFAULT;
    const band = L => Math.min(0.54, Math.max(0.34, L));
    cands.sort((a, b) => (Math.abs(a.lch[0] - band(a.lch[0])) + a.i * 0.1) - (Math.abs(b.lch[0] - band(b.lch[0])) + b.i * 0.1));
    // a flag in (nearly) the State Wire red keeps the paper exactly as designed
    if (cands[0].c.every((v, k) => Math.abs(v - ACC_DEFAULT.acc[k]) <= 6)) return ACC_DEFAULT;
    const [L0, C, h] = cands[0].lch;
    let L = band(L0), acc = inGamut(L, C, h);
    while (contrast(acc, BONE) < 5 && L > 0.2) { L -= 0.01; acc = inGamut(L, C, h); }
    let Lh = L + 0.05, hi = inGamut(Lh, C, h);
    while (contrast(hi, BONE) < 4.5 && Lh > L) { Lh -= 0.01; hi = inGamut(Lh, C, h); }
    let Ll = 0.8, lt = inGamut(Ll, Math.min(C, 0.14), h);
    while (contrast(lt, INK) < 7 && Ll < 0.95) { Ll += 0.01; lt = inGamut(Ll, Math.min(C, 0.14), h); }
    return {acc, hi, lt};
  }
  MF.empireAccent = empireAccent;
  MF.colour = {toLch, inGamut};   // for the history's lines, in the empires' own colours
  // the accent made lighter, keeping its hue, until it has this contrast with a dark colour
  function lightenTo(acc, dark, need) {
    let [L, C, h] = toLch(acc), c = acc;
    for (let i = 0; i < 80 && contrast(c, dark) < need; i++) {
      L += 0.01;
      c = fromLch(L, Math.min(C, 0.16), h).map(v => Math.round(gam(Math.min(1, Math.max(0, v)))));
    }
    return c;
  }
  // on the Blackout paper (wire.css) the accent as text reads on the charcoal card, and as bars and pips
  // stands out from their lighter track
  const BLACKOUT_CARD = [51, 48, 42], BLACKOUT_TRACK = [74, 70, 61];
  function applyAccent() {
    const {acc, hi, lt} = empireAccent(A.flagColors());
    const rs = document.documentElement.style, rgb = c => `rgb(${c.join(',')})`;
    rs.setProperty('--acc', rgb(acc)); rs.setProperty('--acc-hi', rgb(hi)); rs.setProperty('--acc-lt', rgb(lt));
    rs.setProperty('--acc-rgb', acc.join(',')); rs.setProperty('--acc-wash', `rgba(${acc.join(',')},.075)`);
    rs.setProperty('--acc-tx-a', rgb(lightenTo(acc, BLACKOUT_CARD, 4.8)));
    rs.setProperty('--acc-mark-a', rgb(lightenTo(acc, BLACKOUT_TRACK, 3.2)));
  }

  // ------------------------------------------------------------------ top bar, section bar, status
  function renderHeader() {
    applyAccent();
    const h = S.st.report.header;
    $('#empName').textContent = h.empire_name || '–';
    $('#empMeta').innerHTML = `<span>State Wire</span><span title="In-game date of this save"><b>${esc(h.date || '–')}</b></span><span title="Game version of this save">${esc(h.game_version || '–')}</span>`;
    $('#verWarn').innerHTML = h.version_mismatch ? `<span class="vwarn" title="This save is from ${esc(h.game_version)}; names and costs come from the installed game files (${esc(h.installed_game_version || '?')})">${H.g('warning')}<span>Save ${esc(h.game_version)} · game files ${esc(h.installed_game_version || '?')}</span></span>` : '';
    document.title = `${h.empire_name} (${h.date}) · State Wire · Stellaris Overseer`;
    const f = A.flag();
    const fi = $('#flagImg');
    fi.closest('.flagbox').style.display = f ? '' : 'none';
    if (f) { fi.src = f; $('#favicon').href = f; }
    renderMenu();
  }
  function renderMenu() {
    const al = A.alerts(S.st).filter(a => a.lv !== 'info');
    const worst = al[0];
    $('#menu').innerHTML = VIEWS.map(([k, n], i) => {
      const c = k === 'overview' && al.length ? `<span class="c ${worst.lv}" title="${al.length} need attention">${H.g(worst.lv)}${al.length}</span>` : '';
      return `<a href="#${k}" data-v="${k}" data-act="view:${k}" class="${S.view === k ? 'on' : ''}"><span class="k">${keyOf(i)}</span><span class="l">${esc(n)}</span>${c}</a>`;
    }).join('') + `<span class="mr"><span><kbd>1</kbd>–<kbd>${keyOf(VIEWS.length - 1)}</kbd> views</span><span class="opt" id="kFind"><kbd>/</kbd> find</span><span><kbd>?</kbd> manual</span></span>`;
    paintFind();
  }

  function renderStatus() {
    const s = S.status, st = S.st;
    const mode = s.loading ? 'load' : s.error ? 'err' : s.pinned ? 'pin' : 'ok';
    document.body.dataset.status = mode;
    if (MF.ctl) MF.ctl.status(mode);
    const b = $('#banner');
    b.classList.toggle('show', !!s.error && !s.loading);
    b.innerHTML = s.error && !s.loading ? `<b class="bn-tag">${H.g('critical')}NO SIGNAL</b><span class="bn-msg">${esc(s.error)}</span><span class="bn-note">Showing the last data received</span>` : '';
    const busy = $('#busy');
    busy.classList.toggle('show', !!s.loading);
    $('#views').classList.toggle('busy-on', !!s.loading);
    busy.innerHTML = s.loading ? `<span class="bz-k">RECEIVING</span><b>${esc(up(s.loading))}</b><span class="marq" aria-hidden="true"></span>` : '';
  }

  let toastT = null;
  // note: a second line, as HTML
  MF.toast = function (msg, lv, note) {
    const t = $('#toast');
    t.innerHTML = `<span class="ts-tag">${H.lv(lv || 'good')}WIRE</span><span class="ts-msg">${note ? `<span class="ts-two"><b>${esc(msg)}</b><small>${note}</small></span>` : esc(msg)}</span>`;
    t.classList.add('show');
    clearTimeout(toastT);
    toastT = setTimeout(() => t.classList.remove('show'), note ? 5200 : 3600);
  };

  // before the first save arrives, the boot card says what is happening
  let started = false;
  function renderBoot() {
    const s = S.status, m = $('#bootMsg');
    if (!m) return;
    m.className = 'boot-msg' + (s.error && !s.loading ? ' err' : '');
    m.innerHTML = s.error && !s.loading
      ? `<span class="bz-k">${H.g('critical')}NO SIGNAL</span><b>${esc(s.error)}</b><span class="bn-note">Retrying every 2 seconds</span>`
      : `<span class="bz-k">RECEIVING</span><b>${esc(s.loading ? 'Loading ' + s.loading : 'Connecting to Stellaris Overseer')}</b><span class="marq" aria-hidden="true"></span>`;
  }
  A.on('status', s => { S.status = s; if (started) renderStatus(); else renderBoot(); });
  A.on('state', st => {
    S.st = st;
    if (!started) { started = true; MF.start(); return; }
    VIEWS.forEach(v => S.stale.add(v[0]));
    renderHeader();
    renderStatus();
    renderView(S.view, false);
    if (S.planet != null) MF.views.planetWin && MF.views.planetWin(S.planet, true);
    if (S.overlay === 'copy') refreshCopy();
    else if (S.overlay === 'galaxy') redrawWin('galaxy', MF.renderGalaxy);
    else if (S.overlay === 'naval') redrawWin('naval', MF.renderNaval);
    if (!MF.ctl || !MF.ctl.state()) MF.toast('Updated from ' + H.fileOf(st.save.name));
  });

  // ------------------------------------------------------------------ windows
  const scrim = () => $('#scrim');
  function syncScrim() { scrim().classList.toggle('show', S.planet != null || !!S.overlay); }
  function showWin(id) {
    const w = $('#w-' + id);
    if (!w.classList.contains('open')) { w.classList.add('open'); }
    syncScrim();
    let f = w.querySelector('[data-autofocus]') || w.querySelector('button, [tabindex="0"], input');
    if (f && f.disabled) { w.tabIndex = -1; f = w; }   // not ready yet: the window takes the keys, not the button behind it
    if (f) setTimeout(() => f.focus({preventScroll: true}), 30);
  }
  // an open window on a new save: the same window with the new numbers, scrolled where it was
  function redrawWin(id, draw) {
    const w = $('#w-' + id), at = q => (q = w.querySelector('.wb')) ? q.scrollTop : 0, y = at(), had = w.contains(document.activeElement);
    draw();
    const b = w.querySelector('.wb');
    if (b) { b.scrollTop = y; if (had) b.focus({preventScroll: true}); }
  }
  function hideWin(id) { $('#w-' + id).classList.remove('open'); syncScrim(); }

  function openPlanet(i) {
    const pl = S.st.report.planets || [];
    if (!pl[i]) return;
    if (S.view !== 'planets') go('planets', {noHash: true});
    S.planet = i;
    MF.views.planetWin(i);
    showWin('planet');
    writeHash();
  }
  function closePlanet(silent) {
    if (S.planet == null) return;
    S.planet = null; hideWin('planet');
    if (!silent) writeHash();
  }
  MF.openPlanet = openPlanet; MF.closePlanet = closePlanet;
  scrim().addEventListener('click', () => { if (S.overlay) closeOverlay(); else closePlanet(); });
  document.addEventListener('click', e => {
    const c = e.target.closest('[data-close]');
    if (!c) return;
    const w = c.closest('.win');
    if (!w) return;
    if (w.id === 'w-planet') closePlanet(); else closeOverlay();
  });

  function openOverlay(name) {
    if (S.overlay && S.overlay !== name) hideWin(S.overlay);
    S.overlay = name;
    if (name === 'copy') { renderCopy(); refreshCopy(); }
    else if (name === 'help') renderHelp();
    else if (name === 'galaxy') MF.renderGalaxy();
    else if (name === 'naval') MF.renderNaval();
    else if (name === 'ed') MF.ed.render();
    showWin(name);
    writeHash();
  }
  function closeOverlay(silent) {
    if (!S.overlay) return;
    const was = S.overlay; S.overlay = null; hideWin(was);
    if (!silent) writeHash();
  }
  MF.openOverlay = openOverlay; MF.closeOverlay = closeOverlay;
  const winTitle = (kick, title, sub, extra) => `<div class="wt"><span class="kick">${esc(kick)}</span><b>${title}</b>${sub ? `<span class="wsub">${sub}</span>` : ''}<span class="wx">${extra || ''}<button data-close title="Close (Esc)"><kbd>ESC</kbd> CLOSE</button></span></div>`;
  MF.winTitle = winTitle;

  // ---- Copy brief: the window lives in brief.js
  const renderCopy = () => MF.brief && MF.brief.render();
  const refreshCopy = () => MF.brief && MF.brief.refresh();

  // ---- manual: keys and marks only
  function renderHelp() {
    const states = Object.keys(MF.SG || {}).map(k => `<dt>${MF.techMark(k)}</dt><dd>${esc(window.TT && TT.STATES[k] ? TT.STATES[k].label : k)}</dd>`).join('');
    $('#w-help').innerHTML = `${winTitle('MANUAL', 'WIRE OPERATOR MANUAL', 'KEYS AND MARKS')}
      <div class="wb" data-autofocus tabindex="-1"><div class="hlp">
        <div><div class="sub">KEYS</div><dl>
          <dt><kbd>1</kbd>–<kbd>${keyOf(VIEWS.length - 1)}</kbd></dt><dd>switch view: ${VIEWS.map(v => v[1].toLowerCase()).join(' · ')}</dd>
          <dt><kbd>O</kbd></dt><dd>wire control: which save, whose empire, how things are shown, Day or Blackout paper</dd>
          <dt><kbd>G</kbd></dt><dd>game setup: the galaxy settings of this save</dd>
          <dt><kbd>E</kbd></dt><dd>edition: this program's version, what's new and how it updates</dd>
          <dt><kbd>/</kbd></dt><dd>find: colonies on Planets, empires on Empires, techs on the Tech tree, systems and empires on the Map</dd>
          <dt><kbd>ESC</kbd></dt><dd>close the top window · clear the tech selection</dd>
          <dt><kbd>←</kbd> <kbd>→</kbd></dt><dd>previous / next planet in a planet record</dd>
          <dt><kbd>?</kbd></dt><dd>this manual</dd>
          <dt><kbd>SPACE</kbd> <kbd>,</kbd> <kbd>.</kbd></dt><dd>on History: play or pause · slower · faster</dd>
          <dt><kbd>CTRL</kbd>+wheel</dt><dd>zoom the tech tree · drag to pan. The chart and map on History zoom without <kbd>CTRL</kbd></dd>
          <dt><kbd>1</kbd>–<kbd>9</kbd> <kbd>M</kbd> <kbd>J</kbd> <kbd>P</kbd></dt><dd>in Copy brief: sections · markdown · JSON · preview; <kbd>ENTER</kbd> copies</dd>
        </dl></div>
        <div><div class="sub">ALERTS</div><dl>
          <dt class="lvs">${H.lv('critical')}${H.lv('serious')}</dt><dd>critical · serious</dd>
          <dt class="lvs">${H.lv('warning')}</dt><dd>warning</dd>
          <dt class="lvs">${H.lv('info')}</dt><dd>notice</dd>
        </dl>
        <div class="sub">TECH STATES</div><dl class="sts">${states}
          <dt><b class="rar">◊</b> <b class="dng">‼</b> <b>&amp;2</b></dt><dd>rare · dangerous · also needs 2 other techs</dd>
        </dl>
        <div class="sub">MARKS</div><dl>
          <dt>▲ ▼</dt><dd>monthly gain · monthly loss (losses print in red)</dd>
          <dt><span class="lgd"><i class="k"></i><i class="r"></i></span></dt><dd>ink bars: income, filled · red bars: expenses, shortfalls</dd>
          <dt>–</dt><dd>${esc(NF)}</dd>
        </dl></div>
      </div></div>`;
  }

  // ------------------------------------------------------------------ keyboard
  function escChain() {
    if (S.overlay) { closeOverlay(); return true; }
    if (MF.ctl && MF.ctl.esc()) return true;
    if (S.planet != null) { closePlanet(); return true; }
    if (S.view === 'techtree' && MF.treeEsc && MF.treeEsc()) return true;
    return false;
  }
  // ---- find: one field with its list of matches, the same on the tech tree, Empires and the Map
  MF.findBox = (id, hint, label, cls) => `<div class="tsearch ${cls || ''}"><label class="field"><span>FIND</span><input id="${id}" data-find placeholder="${esc(hint)}  ( / )" autocomplete="off" spellcheck="false" aria-label="${esc(label)}"></label><div class="tres" role="listbox"></div></div>`;
  // every word somewhere in the name; names that start with the first word come first
  MF.match = (list, q, name, n) => {
    const words = String(q || '').trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    const first = x => name(x).toLowerCase().startsWith(words[0]) ? 0 : 1;
    return list.filter(x => { const t = String(name(x) || '').toLowerCase(); return words.every(w => t.includes(w)); })
      .sort((a, b) => first(a) - first(b) || name(a).localeCompare(name(b))).slice(0, n || 8);
  };
  // o: search(text) → matches · row(match) → its three cells · none: what an empty list says · pick(match)
  MF.wireFind = (q, o) => {
    const box = q.closest('.tsearch').querySelector('.tres');
    let hits = [], hi = 0;
    const hide = () => box.classList.remove('show');
    const paint = () => $$('.sr', box).forEach((r, i) => r.classList.toggle('on', i === hi));
    const run = () => {
      hits = o.search(q.value); hi = 0;
      if (!q.value.trim()) { hide(); return; }
      box.innerHTML = hits.length ? hits.map((x, i) => `<div class="sr ${i === hi ? 'on' : ''}" data-i="${i}" role="option">${o.row(x)}</div>`).join('') : `<div class="sr"><span></span><span class="nm faint">${esc(o.none)}</span><span></span></div>`;
      box.classList.add('show');
    };
    const pick = x => { hide(); q.value = ''; q.blur(); o.pick(x); };
    q.addEventListener('input', run);
    q.addEventListener('focus', run);
    q.addEventListener('blur', () => setTimeout(hide, 140));
    q.addEventListener('keydown', e => {
      if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); if (q.value) { q.value = ''; hide(); } else q.blur(); return; }
      if (!hits.length) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); hi = (hi + (e.key === 'ArrowDown' ? 1 : hits.length - 1)) % hits.length; paint(); }
      if (e.key === 'Enter') { e.preventDefault(); pick(hits[hi]); }
    });
    box.addEventListener('mousedown', e => { const r = e.target.closest('.sr[data-i]'); if (r) { e.preventDefault(); pick(hits[+r.dataset.i]); } });
  };
  // what "/" finds on the page you are on: `what`, or `no` when there is nothing there to search
  const pageName = v => { const n = (VIEWS.find(x => x[0] === v) || ['', ''])[1]; return n.slice(0, 1) + n.slice(1).toLowerCase(); };
  function findHere() {
    const v = S.view;
    if (v === 'planets') {
      if (S.ptab !== 'colonies') return {no: `Find isn't available in ${S.ptab === 'new' ? 'New worlds' : 'People'}`};
      return S.st && !S.st.report.planets.length ? {no: 'This save has no colonies to find'} : {what: 'one of your colonies'};
    }
    if (v === 'empires') return MF.pref('intel') === 'off' ? {no: 'Other empires are hidden, so there are none to find', how: 'Show them again under Display in wire control <kbd>O</kbd>'} : {what: 'an empire'};
    if (v === 'techtree') return {what: 'a tech'};
    if (v === 'map') return {what: 'a system, colony or empire'};
    return {no: `Find isn't available on ${pageName(v)}`};
  }
  // the pages it does work on, each with its key
  const findPages = () => 'It works on ' + (S.view === 'planets' ? '<span>Your colonies</span>' : '') + ['planets', 'empires', 'techtree', 'map'].filter(v => v !== S.view)
    .map(v => [VIEWS.findIndex(x => x[0] === v), v]).filter(([i]) => i >= 0).map(([i, v]) => `<span><kbd>${keyOf(i)}</kbd> ${pageName(v)}</span>`).join('');
  // the hint beside the menu fades where there is nothing to find
  function paintFind() {
    const el = $('#kFind'); if (!el) return;
    const f = findHere();
    el.classList.toggle('off', !!f.no);
    el.title = f.no ? `${f.no}` : `Find ${f.what}`;
  }
  function find() {
    const f = findHere();
    if (f.no) { MF.toast(f.no, 'info', f.how || findPages()); return; }
    closeOverlay(true); closePlanet(true);
    if (MF.ctl && MF.ctl.isOpen()) MF.ctl.esc();
    writeHash();
    const q = $(`#v-${S.view} [data-find]`);
    if (!q) { MF.toast(`${pageName(S.view)} is still loading`, 'info', 'Find works as soon as it is ready'); return; }
    q.focus({preventScroll: true}); q.select();
    q.closest('.field').scrollIntoView({block: 'nearest'});
  }
  document.addEventListener('keydown', e => {
    const t = e.target, inField = t && t.matches && t.matches('input, textarea, select');
    if (e.key === 'Escape') {
      // in wire control's find field Esc folds the band up, as the band says
      if (inField && t.closest('#wc') && MF.ctl && MF.ctl.esc()) { e.preventDefault(); return; }
      if (inField) { if (!t.value) { t.blur(); e.preventDefault(); } return; }
      if (escChain()) e.preventDefault();
      return;
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    // overlay keys
    if (S.overlay === 'copy' && !inField) {
      if (MF.brief && MF.brief.key(e, t)) { e.preventDefault(); return; }
      if (e.key.length === 1) { e.preventDefault(); return; }
      return;
    }
    if (inField) return;
    if (/^[0-9]$/.test(e.key) && VIEWS[(+e.key + 9) % 10]) { e.preventDefault(); closeOverlay(true); go(VIEWS[(+e.key + 9) % 10][0]); return; }
    if (e.key === 'g' || e.key === 'G') { e.preventDefault(); openOverlay('galaxy'); return; }
    if ((e.key === 'e' || e.key === 'E') && MF.ed) { e.preventDefault(); if (MF.ctl && MF.ctl.isOpen()) MF.ctl.esc(); openOverlay('ed'); return; }
    if ((e.key === 'o' || e.key === 'O') && MF.ctl) { e.preventDefault(); closeOverlay(true); MF.ctl.toggle(); return; }
    if (S.planet != null && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); MF.views.planetStep(e.key === 'ArrowRight' ? 1 : -1); return; }
    if (e.key === '?') { e.preventDefault(); openOverlay('help'); return; }
    if (e.key === '/') { e.preventDefault(); find(); return; }
  });

  // ------------------------------------------------------------------ start (on the first save)
  MF.start = function () {
    document.body.classList.remove('booting');
    if (MF.ctl) MF.ctl.mount();
    renderHeader();
    renderStatus();
    applyHash(true);
    if (MF.ctl) MF.ctl.state();
  };
})();
