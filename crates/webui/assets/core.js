/* STATE WIRE core: state, routing + deep links, the top bar and live status, overlay windows
 * (Copy brief, save archive, manual) and the keyboard. Starts when the first save arrives. */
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
  const S = MF.S = {
    view: null, st: null, status: A.status(),
    res: LS.res || 'energy', planet: null, overlay: null, ptab: LS.ptab === 'new' ? 'new' : 'colonies',
    // a saved pick keeps its choices; sections added since then start ticked
    copySel: new Set(Array.isArray(LS.copySel)
      ? LS.copySel.concat(A.SECTIONS.map(s => s.key).filter(k => !(LS.copyKnown || ['economy', 'research', 'planets', 'fleets', 'starbases']).includes(k)))
      : A.SECTIONS.map(s => s.key)),
    copyFmt: LS.copyFmt === 'json' ? 'json' : 'md',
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
    check: '<path d="M4 12.5l5 5L20.5 6l-2.4-2.4-9.1 9.1-2.6-2.6z"/>'
  };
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
    if (S.overlay === 'copy' || S.overlay === 'saves' || S.overlay === 'galaxy') h = S.overlay;
    else if (S.view === 'economy') h = 'economy/' + S.res;
    else if (S.view === 'planets' && S.planet != null) h = 'planets/' + S.planet;
    else if (S.view === 'planets' && S.ptab === 'new') h = 'planets/new';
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
    if (a === 'copy' || a === 'saves' || a === 'galaxy') { if (initial || !S.view) go('overview', {noHash: true}); openOverlay(a); return; }
    if (S.overlay && S.overlay !== 'help') closeOverlay(true);
    if (a === 'economy') { if (b && resList().some(r => r.key === b)) { S.res = b; LS.res = b; saveLS(); S.stale.add('economy'); } go('economy'); return; }
    if (a === 'planets') {
      go('planets', {noHash: true});
      if (b === 'new' || (b === '' && S.ptab === 'new')) { closePlanet(true); MF.setPtab('new', true); writeHash(); }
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
  function applyAccent() {
    const {acc, hi, lt} = empireAccent(A.flagColors());
    const rs = document.documentElement.style, rgb = c => `rgb(${c.join(',')})`;
    rs.setProperty('--acc', rgb(acc)); rs.setProperty('--acc-hi', rgb(hi)); rs.setProperty('--acc-lt', rgb(lt));
    rs.setProperty('--acc-rgb', acc.join(',')); rs.setProperty('--acc-wash', `rgba(${acc.join(',')},.075)`);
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
      return `<a href="#${k}" data-v="${k}" data-act="view:${k}" class="${S.view === k ? 'on' : ''}"><span class="k">${i + 1}</span><span class="l">${esc(n)}</span>${c}</a>`;
    }).join('') + `<span class="mr"><span><kbd>1</kbd>–<kbd>${VIEWS.length}</kbd> views</span><span class="opt"><kbd>/</kbd> find</span><span><kbd>?</kbd> manual</span></span>`;
  }

  function renderStatus() {
    const s = S.status, st = S.st;
    const mode = s.loading ? 'load' : s.error ? 'err' : s.pinned ? 'pin' : 'ok';
    document.body.dataset.status = mode;
    $('#linkBtn').className = 'link ' + mode;
    $('#lampTxt').textContent = {load: 'Receiving', err: 'No signal', pin: 'Fixed', ok: 'Live'}[mode];
    $('#lkText').textContent = s.loading ? s.loading : s.error ? 'Problem loading the save' : s.pinned ? 'Showing a chosen save' : 'Following the newest save';
    $('#lkSave').innerHTML = `<b>${esc(H.fileOf(st.save.name))}</b> · ${esc(st.save.modified)}`;
    $('#lkSave').title = st.save.name;
    const b = $('#banner');
    b.classList.toggle('show', !!s.error && !s.loading);
    b.innerHTML = s.error && !s.loading ? `<b class="bn-tag">${H.g('critical')}NO SIGNAL</b><span class="bn-msg">${esc(s.error)}</span><span class="bn-note">Showing the last data received</span>` : '';
    const busy = $('#busy');
    busy.classList.toggle('show', !!s.loading);
    $('#views').classList.toggle('busy-on', !!s.loading);
    busy.innerHTML = s.loading ? `<span class="bz-k">RECEIVING</span><b>${esc(up(s.loading))}</b><span class="marq" aria-hidden="true"></span>` : '';
  }

  let toastT = null;
  MF.toast = function (msg, lv) {
    const t = $('#toast');
    t.innerHTML = `<span class="ts-tag">${H.lv(lv || 'good')}WIRE</span><span class="ts-msg">${esc(msg)}</span>`;
    t.classList.add('show');
    clearTimeout(toastT);
    toastT = setTimeout(() => t.classList.remove('show'), 3600);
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
    if (S.overlay === 'saves') renderSaves();
    MF.toast('Updated from ' + H.fileOf(st.save.name));
  });

  // ------------------------------------------------------------------ windows
  const scrim = () => $('#scrim');
  function syncScrim() { scrim().classList.toggle('show', S.planet != null || !!S.overlay); }
  function showWin(id) {
    const w = $('#w-' + id);
    if (!w.classList.contains('open')) { w.classList.add('open'); }
    syncScrim();
    const f = w.querySelector('[data-autofocus]') || w.querySelector('button, [tabindex="0"], input');
    if (f) setTimeout(() => f.focus({preventScroll: true}), 30);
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
    else if (name === 'saves') renderSaves();
    else if (name === 'help') renderHelp();
    else if (name === 'galaxy') MF.renderGalaxy();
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

  // ---- Copy brief
  let copyText = '', copyReq = 0;
  const GO_IDLE = `${H.g('copy')}COPY <kbd>ENTER</kbd>`;
  function renderCopy() {
    const w = $('#w-copy');
    w.innerHTML = `${winTitle('TRANSMIT', 'COPY BRIEF', 'EMPIRE STATUS → CLIPBOARD')}
      <div class="wb">
        <div class="sub">INCLUDE<span class="r"><kbd>1</kbd>–<kbd>${A.SECTIONS.length}</kbd> toggle</span></div>
        <div class="secs" id="cpSecs"></div>
        <div class="fmt"><span class="lab">FORMAT</span><div class="seg" id="cpFmt"><button data-fmt="md"><kbd>M</kbd> MARKDOWN</button><button data-fmt="json"><kbd>J</kbd> JSON</button></div></div>
        <div class="sizeln" id="cpSize"></div>
        <details class="prev" id="cpPrev"><summary>PREVIEW <kbd>P</kbd></summary><pre class="pv" id="cpPre"></pre></details>
      </div>
      <div class="wf"><p class="note">${esc(A.exportNote)}</p><button class="go-btn" id="cpGo" data-autofocus>${GO_IDLE}</button></div>`;
    paintCopyControls();
    w.querySelector('#cpSecs').addEventListener('click', e => { const b = e.target.closest('[data-sec]'); if (b) toggleSec(b.dataset.sec); });
    w.querySelector('#cpFmt').addEventListener('click', e => { const b = e.target.closest('[data-fmt]'); if (b) setFmt(b.dataset.fmt); });
    w.querySelector('#cpGo').addEventListener('click', doCopy);
  }
  function paintCopyControls() {
    const w = $('#w-copy');
    w.querySelector('#cpSecs').innerHTML = A.SECTIONS.map((s, i) => {
      const on = S.copySel.has(s.key);
      return `<button class="sec ${on ? '' : 'off'}" data-sec="${s.key}" role="checkbox" aria-checked="${on}"><kbd>${i + 1}</kbd><span class="bx">${on ? H.g('check') : ''}</span><b>${esc(s.name.toUpperCase())}</b><span>${esc(s.desc)}</span></button>`;
    }).join('');
    $$('#cpFmt button', w).forEach(b => { const on = b.dataset.fmt === S.copyFmt; b.classList.toggle('on', on); b.setAttribute('aria-pressed', on); });
  }
  function toggleSec(k) { S.copySel.has(k) ? S.copySel.delete(k) : S.copySel.add(k); LS.copySel = [...S.copySel]; LS.copyKnown = A.SECTIONS.map(s => s.key); saveLS(); paintCopyControls(); refreshCopy(); }
  function setFmt(f) { S.copyFmt = f; LS.copyFmt = f; saveLS(); paintCopyControls(); refreshCopy(); }
  async function refreshCopy() {
    const sel = A.SECTIONS.map(s => s.key).filter(k => S.copySel.has(k));
    const go = $('#cpGo'), size = $('#cpSize'), pre = $('#cpPre');
    if (!go) return;
    go.classList.remove('done'); go.innerHTML = GO_IDLE;
    if (!sel.length) { copyText = ''; go.disabled = true; size.innerHTML = `${H.lv('warning')}<span>PICK AT LEAST ONE SECTION</span>`; pre.textContent = ''; return; }
    const id = ++copyReq;
    go.disabled = true; size.innerHTML = `<span>SETTING TYPE…</span>`;
    try {
      const text = await A.exportText(sel, S.copyFmt);
      if (id !== copyReq) return;
      copyText = text; go.disabled = false;
      size.innerHTML = `<b>${text.length.toLocaleString('en-US')}</b><span class="lab">CHARACTERS<br>READY</span><span class="r">${S.copyFmt === 'md' ? 'MARKDOWN' : 'JSON'} · ${sel.length} OF ${A.SECTIONS.length} SECTIONS<br>+ EMPIRE SUMMARY</span>`;
      pre.textContent = text.length > 8000 ? text.slice(0, 8000) + '\n…' : text;
    } catch (err) {
      if (id !== copyReq) return;
      size.innerHTML = `${H.lv('critical')}<span>${esc('COULD NOT PREPARE THE EXPORT: ' + err.message)}</span>`;
    }
  }
  async function doCopy() {
    if (!copyText) return;
    await A.copyText(copyText);
    const go = $('#cpGo');
    if (go) { go.classList.add('done'); go.innerHTML = `${H.g('check')}COPIED ${copyText.length.toLocaleString('en-US')} CHARACTERS`; }
    MF.toast(`Brief copied · ${copyText.length.toLocaleString('en-US')} characters · paste it into any AI chat`);
  }

  // ---- save archive
  let saveHi = 0, saveRows = [];
  async function renderSaves() {
    const w = $('#w-saves');
    const d = await A.saves();
    const cur = S.st.save.path;
    saveRows = [null].concat(d.saves.map(s => s.path));
    if (!w.innerHTML) saveHi = 0;
    const rows = [`<button class="sv follow ${saveHi === 0 ? 'hi' : ''}" data-path="" data-i="0"><span class="mk">${d.pinned ? '○' : '●'}</span><span class="n"><b>FOLLOW THE NEWEST SAVE</b><span>Switches when the game writes a save or an autosave</span></span><span class="tags">${d.pinned ? '' : '<i class="stamp mini red">FOLLOWING</i>'}</span><span class="d"></span></button>`];
    let dir = null;
    d.saves.forEach((s, i) => {
      const shown = s.path === cur, pin = d.pinned === s.path, dd = H.dirOf(s.name);
      if (dd !== dir) { dir = dd; rows.push(`<div class="svdir">${esc(dd || 'save games')}</div>`); }
      rows.push(`<button class="sv ${saveHi === i + 1 ? 'hi' : ''} ${shown ? 'shown' : ''}" data-path="${esc(s.path)}" data-i="${i + 1}" title="${esc(s.path)}"><span class="mk">${shown ? '▶' : ''}</span><span class="n"><b>${esc(H.fileOf(s.name))}</b></span><span class="tags">${shown ? '<i class="stamp mini ink">SHOWN NOW</i>' : ''}${pin ? '<i class="stamp mini">PINNED</i>' : ''}</span><span class="d">${esc(s.modified)}<small>${(s.size / 1048576).toFixed(1)} MB</small></span></button>`);
    });
    w.innerHTML = `${winTitle('ARCHIVE', 'SAVE ARCHIVE', `${d.saves.length} SAVES · ↑↓ ENTER`)}
      <div class="wb" id="svList">${rows.join('')}${d.saves.length ? '' : '<div class="empty">No saves found.</div>'}</div>
      <div class="wf"><p class="note"><b>▶</b> the save shown now · <b>PINNED</b> the save you chose · <kbd>F</kbd> follow the newest · picking one reloads the data</p></div>`;
    w.querySelector('#svList').addEventListener('click', e => { const b = e.target.closest('.sv'); if (b) chooseSave(b.dataset.path || null); });
    if (S.overlay === 'saves') { const hi = w.querySelector('.sv.hi'); if (hi) setTimeout(() => hi.focus({preventScroll: false}), 30); }
  }
  function chooseSave(path) {
    closeOverlay();
    A.selectSave(path);
  }
  function moveSave(d) {
    saveHi = (saveHi + d + saveRows.length) % saveRows.length;
    $$('#w-saves .sv').forEach(b => b.classList.toggle('hi', +b.dataset.i === saveHi));
    const hi = $('#w-saves .sv.hi'); if (hi) { hi.focus({preventScroll: true}); hi.scrollIntoView({block: 'nearest'}); }
  }

  // ---- manual: keys and marks only
  function renderHelp() {
    const states = Object.keys(MF.SG || {}).map(k => `<dt><span class="sgl s-${k}">${MF.SG[k]}</span></dt><dd>${esc(window.TT && TT.STATES[k] ? TT.STATES[k].label : k)}</dd>`).join('');
    $('#w-help').innerHTML = `${winTitle('MANUAL', 'WIRE OPERATOR MANUAL', 'KEYS AND MARKS')}
      <div class="wb" data-autofocus tabindex="-1"><div class="hlp">
        <div><div class="sub">KEYS</div><dl>
          <dt><kbd>1</kbd>–<kbd>${VIEWS.length}</kbd></dt><dd>switch view: ${VIEWS.map(v => v[1].toLowerCase()).join(' · ')}</dd>
          <dt><kbd>G</kbd></dt><dd>game setup: the galaxy settings of this save</dd>
          <dt><kbd>/</kbd></dt><dd>find: the planet filter on Planets, the tech search everywhere else</dd>
          <dt><kbd>ESC</kbd></dt><dd>close the top window · clear the tech selection</dd>
          <dt><kbd>←</kbd> <kbd>→</kbd></dt><dd>previous / next planet in a planet record</dd>
          <dt><kbd>?</kbd></dt><dd>this manual</dd>
          <dt><kbd>CTRL</kbd>+wheel</dt><dd>zoom the tech tree · drag to pan</dd>
          <dt><kbd>1</kbd>–<kbd>8</kbd> <kbd>M</kbd> <kbd>J</kbd> <kbd>P</kbd></dt><dd>in Copy brief: sections · markdown · JSON · preview; <kbd>ENTER</kbd> copies</dd>
          <dt><kbd>↑</kbd> <kbd>↓</kbd> <kbd>F</kbd></dt><dd>in the save archive: pick a save · follow the newest</dd>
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
    if (S.planet != null) { closePlanet(); return true; }
    if (S.view === 'techtree' && MF.treeEsc && MF.treeEsc()) return true;
    return false;
  }
  // "/" finds: the planet filter on Planets, the tech search everywhere else
  function find() {
    if (S.view === 'planets' && S.planet == null && !S.overlay) { const q = $('#pq'); if (q) { q.focus(); q.select(); return; } }
    closeOverlay(true); closePlanet(true);
    if (S.view !== 'techtree') go('techtree');
    if (MF.treeFocusSearch) MF.treeFocusSearch();
  }
  document.addEventListener('keydown', e => {
    const t = e.target, inField = t && t.matches && t.matches('input, textarea, select');
    if (e.key === 'Escape') { if (inField) { if (!t.value) { t.blur(); e.preventDefault(); } return; } if (escChain()) e.preventDefault(); return; }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    // overlay keys
    if (S.overlay === 'copy' && !inField) {
      if (/^[1-9]$/.test(e.key) && A.SECTIONS[+e.key - 1]) { e.preventDefault(); toggleSec(A.SECTIONS[+e.key - 1].key); return; }
      if (e.key === 'm' || e.key === 'M') { e.preventDefault(); setFmt('md'); return; }
      if (e.key === 'j' || e.key === 'J') { e.preventDefault(); setFmt('json'); return; }
      if (e.key === 'p' || e.key === 'P') { e.preventDefault(); const d = $('#cpPrev'); d.open = !d.open; return; }
      if (e.key === 'Enter' && !t.closest('button:not(#cpGo)')) { e.preventDefault(); doCopy(); return; }
      if (e.key.length === 1) { e.preventDefault(); return; }
      return;
    }
    if (S.overlay === 'saves' && !inField) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); moveSave(e.key === 'ArrowDown' ? 1 : -1); return; }
      if (e.key === 'f' || e.key === 'F') { e.preventDefault(); chooseSave(null); return; }
      if (e.key.length === 1) { e.preventDefault(); return; }
      return;
    }
    if (inField) return;
    if (/^[1-9]$/.test(e.key) && VIEWS[+e.key - 1]) { e.preventDefault(); closeOverlay(true); go(VIEWS[+e.key - 1][0]); return; }
    if (e.key === 'g' || e.key === 'G') { e.preventDefault(); openOverlay('galaxy'); return; }
    if (S.planet != null && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); MF.views.planetStep(e.key === 'ArrowRight' ? 1 : -1); return; }
    if (e.key === '?') { e.preventDefault(); openOverlay('help'); return; }
    if (e.key === '/') { e.preventDefault(); find(); return; }
  });

  // ------------------------------------------------------------------ start (on the first save)
  MF.start = function () {
    document.body.classList.remove('booting');
    renderHeader();
    renderStatus();
    applyHash(true);
  };
})();
