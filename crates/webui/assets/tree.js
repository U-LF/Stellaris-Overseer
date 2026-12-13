/* STATE WIRE tech tree: TT.layout geometry printed as a diagram: red square-cornered traces,
 * stamped-label nodes with full-colour icons, a docked TECH RECORD window (what the tech does,
 * what it costs, why it is dangerous), search, fold, pan and zoom. Rendered in one pass; hover
 * only redraws the few highlight paths. The data (TT) is replaced in place on every new save. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, H = MF.H, S = MF.S, $ = MF.$, $$ = MF.$$;
  const esc = A.esc, D = TT.data, byKey = TT.byKey;
  const NW = 236, NH = 52, GX = 60, VG = 10, FAM = 28, ICON = 38;
  const SG = MF.SG;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const fmt = v => v == null ? '–' : Math.round(v).toLocaleString('en-US');

  const saved = (() => { try { return JSON.parse(sessionStorage.getItem('statewire-tree') || '{}'); } catch (e) { return {}; } })();
  const T = {
    area: saved.area || null,
    hideRes: !!saved.hideRes, showUnav: !!saved.showUnav,
    folded: new Set(saved.folded || []), zoom: saved.zoom || 1,
    sel: saved.sel || null, hover: null, L: null, built: false
  };
  // the data arrives after this file runs, and changes with each save: keep the choices valid
  function settle() {
    if (!TT.areas.includes(T.area)) T.area = D.areas && D.areas[0] && TT.areas.includes(D.areas[0].area) ? D.areas[0].area : TT.areas[0];
    if (T.sel && !byKey.has(T.sel)) T.sel = null;
  }
  const persist = () => { try { sessionStorage.setItem('statewire-tree', JSON.stringify({area: T.area, hideRes: T.hideRes, showUnav: T.showUnav, folded: [...T.folded], zoom: T.zoom, sel: T.sel})); } catch (e) { /* ignore */ } };
  let el, canvas, wrap, dw;

  // ------------------------------------------------------------------ skeleton (built once)
  function build(root) {
    el = root;
    el.innerHTML = `
      <div class="tctl">
        <div class="atabs" id="tAreas" role="tablist" aria-label="Research area"></div>
        <button class="tg" id="tRes"></button>
        <button class="tg" id="tUnav"></button>
        <div class="rt">
          <div class="zoom" title="Zoom (Ctrl + mouse wheel)"><button id="zOut" aria-label="Zoom out">−</button><span id="zLbl" title="Back to 100%" role="button" tabindex="0">100%</span><button id="zIn" aria-label="Zoom in">+</button></div>
          <div class="tsearch"><label class="field"><span>FIND</span><input id="tq" placeholder="tech name  ( / )" autocomplete="off" spellcheck="false" aria-label="Find a tech"></label><div class="tres" id="tres" role="listbox"></div></div>
        </div>
      </div>
      <div class="legend" id="tLegend"></div>
      <div class="wnx" id="tNow" aria-label="What's next"></div>
      <div class="tbody">
        <div class="twrap" id="twrap"><div class="canvas" id="tcanvas"></div></div>
        <aside class="tdw" id="tdw" aria-label="Tech record"></aside>
      </div>`;
    canvas = $('#tcanvas', el); wrap = $('#twrap', el); dw = $('#tdw', el);
    $('#tLegend', el).innerHTML = ['researched', 'researching', 'option', 'available', 'locked', 'maybe_unavailable']
      .map(s => `<span title="${esc(TT.STATES[s].help)}"><span class="sgl s-${s}">${SG[s]}</span>${esc(TT.STATES[s].label)}</span>`).join('')
      + '<span><b class="rar">◊</b> Rare</span><span><b class="dng">‼</b> Dangerous</span><span><b class="also">&amp;2</b> Also needs 2 other techs</span>'
      + '<span class="lr">lines lead to what a tech unlocks · drag to pan · ctrl+wheel to zoom</span>';

    $('#tAreas', el).addEventListener('click', e => { const b = e.target.closest('[data-a]'); if (!b) return; setArea(b.dataset.a); });
    $('#tRes', el).addEventListener('click', () => { T.hideRes = !T.hideRes; renderAll(); });
    $('#tUnav', el).addEventListener('click', () => { T.showUnav = !T.showUnav; renderAll(); });
    $('#zIn', el).addEventListener('click', () => setZoom(T.zoom + 0.1));
    $('#zOut', el).addEventListener('click', () => setZoom(T.zoom - 0.1));
    $('#zLbl', el).addEventListener('click', () => setZoom(1));
    $('#zLbl', el).addEventListener('keydown', e => { if (e.key === 'Enter') setZoom(1); });
    wrap.addEventListener('wheel', e => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      const r = wrap.getBoundingClientRect();
      setZoom(T.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1), e.clientX - r.left, e.clientY - r.top);
    }, {passive: false});
    // pan by dragging the empty canvas; a click on empty space clears the selection
    let pan = null;
    wrap.addEventListener('mousedown', e => {
      if (e.button !== 0 || e.target.closest('.tn, .fold, button, input, a, [data-act]')) return;
      pan = {x: e.clientX, y: e.clientY, l: wrap.scrollLeft, t: wrap.scrollTop, moved: false};
    });
    window.addEventListener('mousemove', e => {
      if (!pan) return;
      const dx = e.clientX - pan.x, dy = e.clientY - pan.y;
      if (!pan.moved && Math.abs(dx) + Math.abs(dy) > 4) { pan.moved = true; wrap.classList.add('panning'); }
      if (pan.moved) { wrap.scrollLeft = pan.l - dx; wrap.scrollTop = pan.t - dy; }
    });
    window.addEventListener('mouseup', () => {
      if (pan && !pan.moved && T.sel) deselect();
      pan = null; wrap.classList.remove('panning');
    });
    canvas.addEventListener('click', e => {
      const f = e.target.closest('[data-fold]');
      if (f) { e.stopPropagation(); const k = f.dataset.fold; T.folded.has(k) ? T.folded.delete(k) : T.folded.add(k); renderBoard(); persist(); return; }
      const n = e.target.closest('.tn'); if (n) select(n.dataset.k, false);
    });
    canvas.addEventListener('keydown', e => { const n = e.target.closest('.tn'); if (n && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); select(n.dataset.k, false); } });
    canvas.addEventListener('mouseover', e => { const n = e.target.closest('.tn'); const k = n ? n.dataset.k : null; if (k !== T.hover) { T.hover = k; if (!T.sel) drawHighlight(); } });
    canvas.addEventListener('mouseleave', () => { T.hover = null; if (!T.sel) drawHighlight(); });
    dw.addEventListener('click', e => { if (e.target.closest('#tdx')) deselect(); });
    wireSearch();
    T.built = true;
  }

  // ------------------------------------------------------------------ toolbar
  function renderTabs() {
    $('#tAreas', el).innerHTML = TT.areas.map(a => {
      const all = TT.techs.filter(t => t.area === a && t.state !== 'maybe_unavailable' && !t.is_repeatable);
      const done = all.filter(t => t.state === 'researched').length;
      return `<button class="atab ${a === T.area ? 'on' : ''}" data-a="${a}" role="tab" aria-selected="${a === T.area}" title="${done} of ${all.length} researched">${H.img('resources', a + '_research', '')}${up(TT.AREA_NAME[a])}${D.has_save ? ` <small>${done}/${all.length}</small>` : ''}</button>`;
    }).join('');
    const nRes = TT.techs.filter(t => t.area === T.area && t.state === 'researched').length;
    const nUnav = TT.techs.filter(t => t.area === T.area && t.state === 'maybe_unavailable').length;
    const r = $('#tRes', el), u = $('#tUnav', el);
    r.innerHTML = `<span class="bx">${T.hideRes ? H.g('check') : ''}</span>HIDE RESEARCHED <span class="faint">${nRes}</span>`;
    r.classList.toggle('on', T.hideRes); r.setAttribute('aria-pressed', T.hideRes);
    r.style.display = D.has_save && nRes ? '' : 'none';
    u.innerHTML = `<span class="bx">${T.showUnav ? H.g('check') : ''}</span>SHOW UNAVAILABLE (${nUnav})`;
    u.classList.toggle('on', T.showUnav); u.setAttribute('aria-pressed', T.showUnav);
    u.style.display = nUnav ? '' : 'none';
    $('#zLbl', el).textContent = Math.round(T.zoom * 100) + '%';
  }
  function setArea(a) {
    if (!TT.areas.includes(a)) return;
    T.area = a; T.sel = null; closeDetails();
    renderAll(); wrap.scrollTo(0, 0);
    MF.writeHash();
  }
  function setZoom(z, cx, cy) {
    const old = T.zoom;
    z = Math.max(0.4, Math.min(1.6, Math.round(z * 20) / 20));
    if (z === old) return;
    const px = cx == null ? wrap.clientWidth / 2 : cx, py = cy == null ? wrap.clientHeight / 2 : cy;
    const x = (wrap.scrollLeft + px) / old, y = (wrap.scrollTop + py) / old;
    T.zoom = z; canvas.style.zoom = z; $('#zLbl', el).textContent = Math.round(z * 100) + '%';
    wrap.scrollLeft = x * z - px; wrap.scrollTop = y * z - py;
    persist();
  }

  // ------------------------------------------------------------------ what's next
  function renderNow() {
    const N = $('#tNow', el);
    const a = (D.areas || []).find(x => x.area === T.area);
    if (!D.has_save || !a) { N.style.display = 'none'; return; }
    N.style.display = '';
    const cur = a.researching && byKey.get(a.researching);
    let h = `<div><div class="lab">◐ RESEARCHING</div>${cur ? `<div class="cr" data-act="tech:${esc(cur.key)}" tabindex="0" role="button" title="Select in the tree">${H.ti(cur, 40)}<div style="min-width:0"><b>${esc(cur.name)}</b><span title="${esc(TT.costWhy(cur))}">${esc(TT.progressText(cur, A.researchNet(S.st, cur.area)))}</span></div></div>` : '<div class="cr"><span class="hot">NOTHING · pick one of the offered techs in the game</span></div>'}</div>`;
    const opts = a.options.filter(k => k !== a.researching).map(k => byKey.get(k)).filter(Boolean);
    h += `<div><div class="lab">◆ OFFERED NOW <em>${opts.length}${a.auto_research ? ' · auto-research on' : ''}</em></div><div class="chips">${opts.map(t => `<button class="chip" data-act="tech:${esc(t.key)}" title="${esc(t.name)} · Tier ${t.tier}${t.is_rare ? ' · rare' : ''}${t.is_dangerous ? ' · dangerous' : ''}">${H.ti(t, 24)}<span>${esc(t.name)}</span>${t.is_rare ? '<b class="rar">◊</b>' : ''}${t.is_dangerous ? '<b class="dng">‼</b>' : ''}</button>`).join('') || '<span class="faint">None recorded</span>'}</div></div>`;
    const nt = TT.nextTier(a);
    h += `<div class="nt"><div class="lab">▤ NEXT TIER</div>${nt ? `<b>TIER ${nt.tier}</b>${H.bar(nt.have / nt.need)}<span>${nt.have} of ${nt.need} Tier ${nt.tier - 1} techs researched</span>` : '<b>ALL TIERS OPEN</b>'}</div>`;
    N.innerHTML = h;
  }

  // ------------------------------------------------------------------ board
  function node(t, p) {
    const L = T.L, ch = L.kids.get(t.key) || [], folded = T.folded.has(t.key);
    const extra = TT.extraPrereqs(L, t);
    const meta = t.is_repeatable ? (t.level ? 'LV ' + t.level : 'REPEATABLE') : 'T' + t.tier;
    const extraTitle = extra.map(k => { const x = byKey.get(k); return x ? x.name + (x.area !== t.area ? ' (' + TT.AREA_NAME[x.area] + ')' : '') : k; }).join(', ');
    const n = L.desc(t.key);
    const fold = ch.length && p ? `<button class="fold ${folded ? 'closed' : ''}" data-fold="${esc(t.key)}" title="${folded ? 'Show' : 'Hide'} the ${n === 1 ? 'tech' : n + ' techs'} after this" aria-label="${folded ? 'Unfold' : 'Fold'} ${n} techs">${folded ? '+' + n : '−'}</button>` : '';
    const style = (p ? `left:${p.x}px;top:${p.y - NH / 2}px;` : '') + `width:${NW}px;height:${NH}px`;
    return `<div class="tn s-${t.state}" data-k="${esc(t.key)}" tabindex="0" role="button" style="${style}" title="${esc(t.name)} · ${esc(TT.STATES[t.state].label)}"><span class="tn-plate">${H.ti(t, ICON)}</span><span class="tx"><span class="nm">${esc(t.name)}</span><span class="mt"><span class="sg">${SG[t.state]}</span>${meta}${t.is_rare ? '<span class="rar" title="Rare tech">◊</span>' : ''}${t.is_dangerous ? '<span class="dng" title="Dangerous tech">‼</span>' : ''}${extra.length ? `<span class="also" title="Also needs: ${esc(extraTitle)}">&amp;${extra.length}</span>` : ''}</span></span>${fold}</div>`;
  }
  function renderBoard() {
    const L = T.L = TT.layout({area: T.area, hideResearched: T.hideRes, showUnavailable: T.showUnav, folded: T.folded, nodeW: NW, nodeH: NH, gapX: GX, gapY: VG, familyGap: FAM});
    const edges = [];
    for (const [k, p] of L.pos) {
      if (T.folded.has(k)) continue;
      for (const c of L.kids.get(k) || []) {
        const q = L.pos.get(c); if (!q) continue;
        const done = byKey.get(c).state === 'researched';
        edges.push([done ? 1 : 0, `<path${done ? ' class="done"' : ''} d="${TT.elbow(p, q, L, 0)}"/>`]);
      }
    }
    edges.sort((a, b) => a[0] - b[0]);
    let h = '';
    if (L.pos.size) h += `<div class="board" id="tboard" style="width:${L.width}px;height:${L.height}px"><svg class="links" width="${L.width}" height="${L.height}" aria-hidden="true"><g class="base">${edges.map(e => e[1]).join('')}</g><g class="hl" id="thl"></g></svg>${[...L.pos].map(([k, p]) => node(byKey.get(k), p)).join('')}</div>`;
    if (L.loose.length) h += `<div class="loose-h">STAND-ALONE TECHS <small>no requirements in this area, and nothing here builds on them · ${L.loose.length}</small></div><div class="loose" style="grid-template-columns:repeat(auto-fill, ${NW}px)">${L.loose.map(t => node(t, null)).join('')}</div>`;
    if (!h) h = '<div class="temp">No techs to show with these filters.</div>';
    canvas.innerHTML = h;
    canvas.style.zoom = T.zoom;
    markSelection();
  }
  const nodeEl = k => canvas.querySelector(`.tn[data-k="${CSS.escape(k)}"]`);
  function drawHighlight() {
    const g = $('#thl', el); if (!g) return;
    const L = T.L;
    const k = T.sel && L.pos.has(T.sel) ? T.sel : (!T.sel && T.hover && L.pos.has(T.hover) ? T.hover : null);
    const soft = k && k !== T.sel ? ' soft' : '';
    const anc = [], kid = [];
    if (k) {
      for (let c = k; L.parent.has(c) && L.pos.has(L.parent.get(c)); c = L.parent.get(c)) anc.push(TT.elbow(L.pos.get(L.parent.get(c)), L.pos.get(c), L, 0));
      if (!T.folded.has(k)) for (const c of L.kids.get(k) || []) if (L.pos.has(c)) kid.push(TT.elbow(L.pos.get(k), L.pos.get(c), L, 0));
    }
    g.innerHTML = anc.map(d => `<path class="g${soft}" d="${d}"/>`).join('') + anc.map(d => `<path class="anc${soft}" d="${d}"/>`).join('') + kid.map(d => `<path class="kid${soft}" d="${d}"/>`).join('');
  }
  function markSelection() {
    $$('.tn.sel, .tn.rel, .tn.pre', canvas).forEach(n => n.classList.remove('sel', 'rel', 'pre'));
    const t = T.sel && byKey.get(T.sel);
    const n = t && nodeEl(t.key);
    canvas.classList.toggle('focus', !!n);
    if (n) {
      n.classList.add('sel');
      const L = T.L;
      for (let c = t.key; L.parent.has(c); c = L.parent.get(c)) { const x = nodeEl(L.parent.get(c)); if (x) x.classList.add('rel'); }
      for (const c of L.kids.get(t.key) || []) { const x = nodeEl(c); if (x) x.classList.add('rel'); }
      for (const p of t.prerequisites) if (p !== L.parent.get(t.key)) { const x = nodeEl(p); if (x) x.classList.add('pre'); }
    }
    drawHighlight();
  }

  function select(k, center) {
    const t = byKey.get(k); if (!t) return;
    let again = false;
    if (t.area !== T.area) { T.area = t.area; again = true; }
    if (t.state === 'researched' && T.hideRes) { T.hideRes = false; again = true; }
    if (t.state === 'maybe_unavailable' && !T.showUnav) { T.showUnav = true; again = true; }
    T.sel = k;
    if (again || !T.L) renderAll();
    const upChain = TT.ancestors(T.L, k);
    if (upChain.some(a => T.folded.has(a))) { upChain.forEach(a => T.folded.delete(a)); renderBoard(); }
    persist(); markSelection(); openDetails(t);
    reveal(k, center);
    MF.writeHash();
  }
  function deselect() { T.sel = null; closeDetails(); markSelection(); persist(); MF.writeHash(); }
  function reveal(k, center) {
    const n = nodeEl(k); if (!n) return;
    const wr = wrap.getBoundingClientRect(), r = n.getBoundingClientRect();
    const free = wr.width - (dw.classList.contains('open') ? dw.offsetWidth : 0), m = 20;
    let dx = 0, dy = 0;
    if (center) { dx = r.left + r.width / 2 - (wr.left + free / 2); dy = r.top + r.height / 2 - (wr.top + wr.height / 2); }
    else {
      const more = (T.L.kids.get(k) || []).length && !T.folded.has(k) ? GX * T.zoom + 60 : 0;
      if (r.right + more > wr.left + free - m) dx = r.right + more - (wr.left + free - m);
      if (r.left - dx < wr.left + m) dx = r.left - wr.left - m;
      if (r.top < wr.top + m) dy = r.top - wr.top - m;
      else if (r.bottom > wr.bottom - m) dy = r.bottom - wr.bottom + m;
    }
    if (dx || dy) wrap.scrollBy({left: dx, top: dy, behavior: center || matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth'});
  }

  // ------------------------------------------------------------------ tech record
  function relRow(k) {
    const t = byKey.get(k);
    if (!t) return `<div class="row"><span></span><span class="nm">${esc(k)}</span><span></span></div>`;
    const other = t.area !== T.area ? `<small>${esc(TT.AREA_NAME[t.area])}</small>` : '';
    return `<div class="row" data-act="tech:${esc(k)}" tabindex="0" role="button">${H.ti(t, 26)}<span class="nm">${esc(t.name)}${other}</span><span class="mt"><span class="sg">${SG[t.state]}</span>${esc(TT.STATES[t.state].label)}</span></div>`;
  }
  function openDetails(t) {
    const st = TT.STATES[t.state];
    const h = [];
    h.push(`<div class="wt"><span class="kick">TECH RECORD</span><b>${esc(up(TT.AREA_NAME[t.area] || t.area))}</b><span class="wsub">${t.tier === 0 ? 'STARTING TECH' : 'TIER ' + t.tier}</span><span class="wx"><button id="tdx" title="Close (Esc)"><kbd>ESC</kbd> CLOSE</button></span></div><div class="wb">`);
    h.push(`<div class="tdh">${H.ti(t, 76)}<div><b>${esc(t.name)}</b><span>${esc(up((t.categories || []).join(' · ')))}</span></div></div>`);
    const rd = `${t.is_rare ? '<span class="rare"><b>◊</b>RARE</span>' : ''}${t.is_dangerous ? '<span class="dng"><b>‼</b>DANGEROUS</span>' : ''}`;
    if (D.has_save) h.push(`<div class="tstat"><span class="s-${t.state}"><b>${SG[t.state]}</b>${esc(up(t.state === 'maybe_unavailable' ? 'May not be available to this empire' : st.label))}</span>${rd}</div>`);
    else if (t.is_rare || t.is_dangerous) h.push(`<div class="tstat">${rd}</div>`);
    if (t.state === 'researching' || t.progress != null) h.push(`<div class="tprog" title="${esc(TT.costWhy(t))}">${esc(TT.progressText(t, A.researchNet(S.st, t.area)))}</div>`);
    if (t.stored_points && t.state !== 'researched') h.push(`<div class="tprog"><b>${fmt(t.stored_points)}</b> points already stored for this tech</div>`);
    h.push(doesBlock(t));
    h.push(costBlock(t));
    if (t.is_dangerous) h.push(dangerBlock(t));
    if (t.state === 'maybe_unavailable') {
      h.push(`<div class="why"><b>× ${t.gate.value === 'no' ? 'YOUR EMPIRE DOES NOT MEET' : 'COULD NOT CHECK FROM THE SAVE'}</b><ul>${(t.gate.reasons || []).map(r => `<li>${esc(r)}</li>`).join('') || '<li>No reason recorded</li>'}</ul></div>`);
    } else if (t.state === 'locked') {
      const items = (t.missing_prereqs || []).map(k => `<li data-act="tech:${esc(k)}" tabindex="0" role="button">Research ${esc(byKey.get(k) ? byKey.get(k).name : k)}</li>`);
      if (t.tier_locked && t.tier_gate) items.push(`<li>Research ${t.tier_gate.needed - t.tier_gate.have_in_area} more Tier ${t.tier - 1} ${esc(TT.AREA_NAME[t.area])} techs <span class="faint">(tier rule: ${t.tier_gate.have_in_area} of ${t.tier_gate.needed})</span></li>`);
      h.push(`<div class="why lock"><b>▤ TO UNLOCK</b><ul>${items.join('') || '<li>Nothing recorded</li>'}</ul></div>`);
    }
    if (t.prerequisites.length) h.push(`<div class="sub">REQUIRES<span class="r">${t.prerequisites.length}</span></div><div class="rlist">${t.prerequisites.map(relRow).join('')}</div>`);
    if (t.leads_to.length) h.push(`<div class="sub">LEADS TO<span class="r">${t.leads_to.length}</span></div><div class="rlist">${t.leads_to.map(relRow).join('')}</div>`);
    if (t.description && !(t.is_dangerous && !t.danger)) h.push(`<div class="desc">${esc(t.description)}</div>`);
    const more = [];
    if (t.tier_gate) more.push(`<dt>TIER RULE</dt><dd>Tier ${t.tier} techs need ${t.tier_gate.needed} Tier ${t.tier - 1} ${esc(TT.AREA_NAME[t.area])} techs first${D.has_save ? `; you have ${t.tier_gate.have_in_area}` : ''}</dd>`);
    if ((t.swaps || []).length) more.push(`<dt>OTHER VERSIONS</dt><dd>${t.swaps.map(s => esc(s[1])).filter((v, i, a) => a.indexOf(v) === i).join(', ')}: some empires get a different version of this tech</dd>`);
    if (t.reverse_engineerable != null) more.push(`<dt>SALVAGE</dt><dd>${t.reverse_engineerable ? 'Can also be learned by salvaging debris from battles' : 'Cannot be learned from battle debris'}</dd>`);
    if (more.length) h.push(`<div class="sub">ALSO</div><dl class="tkv">${more.join('')}</dl>`);
    h.push('</div>');
    dw.innerHTML = h.join('');
    dw.classList.add('open');
    el.classList.add('dopen');
    const b = $('.wb', dw); if (b) b.scrollTop = 0;
  }
  // what researching it does: its modifiers (named as in the game), what it unlocks, scripted effects
  // a modifier key without a game name: `dangerous_tech_draw_chance_mult` → "Dangerous tech draw chance"
  const readable = k => { const s = k.replace(/_(mult|add)$/, '').replace(/_/g, ' '); return s.charAt(0).toUpperCase() + s.slice(1); };
  const effVal = e => { const v = e.percent ? e.value * 100 : e.value; const r = Math.round(v * 100) / 100; return (r > 0 ? '+' : r < 0 ? '−' : '±') + Math.abs(r).toLocaleString('en-US') + (e.percent ? '%' : ''); };
  function doesBlock(t) {
    const eff = t.effects || [], un = (t.unlocks || []).filter(u => u.shown !== 'no'), notes = t.unlock_notes || [];
    const rows = [];
    for (const e of eff) rows.push(`<li class="eff"><small>BONUS</small><span><b class="ev">${effVal(e)}</b> ${esc(e.name)}</span></li>`);
    for (const u of un) rows.push(`<li><small>${esc(up(u.kind))}</small><span>${esc(u.name)}${u.shown === 'unknown' ? ' <em>(may not apply to this empire)</em>' : ''}</span></li>`);
    for (const n of notes) rows.push(`<li><small>EFFECT</small><span>${esc(n)}</span></li>`);
    if (t.is_repeatable) rows.push(`<li><small>REPEATABLE</small><span>${t.levels != null && t.levels > 1 ? `Can be researched ${t.levels} times` : 'Can be researched again and again'}; each level adds the modifiers again</span></li>`);
    if (t.is_insight) rows.push(`<li><small>INSIGHT</small><span>An insight tech: not drawn as a normal research option</span></li>`);
    return `<div class="sub">WHAT IT DOES<span class="r">${rows.length}</span></div>${rows.length ? `<ul class="unl">${rows.join('')}</ul>` : '<div class="empty">The game files list no modifiers or unlocks for this tech</div>'}`;
  }
  // in-game date `months` from the save's date ("2303.02.14" + 17 months → "2304.07")
  function dateIn(months) {
    const d = ((S.st && S.st.report && S.st.report.header.date) || '').split('.').map(Number);
    if (months == null || !d[0]) return null;
    const m = d[0] * 12 + (d[1] || 1) - 1 + Math.ceil(months);
    return `${Math.floor(m / 12)}.${String(m % 12 + 1).padStart(2, '0')}`;
  }
  // cost for this empire, how long it takes at its research rate, and the chance to be offered
  function costBlock(t) {
    const rn = A.researchNet(S.st, t.area), area = TT.AREA_NAME[t.area] || t.area;
    const c = TT.costFor(t), done = t.state === 'researched';
    const months = done ? null : TT.monthsFor(t, rn);
    const per = t.cost_per_level ? Math.round(t.cost_per_level * (D.cost_mult || 1)) : null;
    const blocked = (D.danger_rules || []).find(r => r.active && r.modifier === 'dangerous_tech_draw_chance_mult' && r.value <= -1);
    const odds = t.is_dangerous && blocked ? `Not offered: your empire has ${esc(blocked.name)}`
      : t.is_rare ? '<b class="rar">◊</b> Rare: comes up less often than other techs'
      : t.is_insight ? 'Not drawn as a normal option; it comes from an insight'
      : t.has_weight_modifiers ? 'Normal; the chance goes up or down with your empire\'s situation' : 'Normal';
    return `<div class="sub">COST FOR YOU</div>
      <div class="tnum">
        <div class="ro" title="${esc(TT.costWhy(t))}"><b>${fmt(c)}</b><span>${D.cost_mult ? 'Research points' : 'Base cost'}${per ? ` · +${fmt(per)} a level` : ''}</span></div>
        <div class="ro"><b>${done ? '✓' : months == null ? `<span class="na" title="${H.NF}">–</span>` : esc(TT.timeText(months))}</b><span>${done ? 'Researched' : `At your ${esc(area.toLowerCase())} rate`}</span></div>
        <div class="ro"><b>${done ? '–' : esc(dateIn(months) || '–')}</b><span>Done around</span></div>
      </div>
      <dl class="tkv">
        ${D.cost_mult ? `<dt>WHY THIS COST</dt><dd>${esc(TT.costWhy(t))}</dd>` : ''}
        ${!done && t.progress != null && c ? `<dt>PROGRESS</dt><dd><b>${fmt(Math.min(t.progress, c))}</b> of ${fmt(c)} (${Math.min(100, Math.round(t.progress / c * 100))}%)</dd>` : ''}
        ${rn != null ? `<dt>YOUR ${esc(up(area))}</dt><dd><b>${A.signed(rn)}</b> research a month</dd>` : ''}
        <dt>CHANCE TO BE OFFERED</dt><dd>${odds}</dd>
      </dl>
      ${!done && months != null ? `<div class="note">The time assumes all your ${esc(area.toLowerCase())} research goes into this tech, as it does once you pick it.</div>` : ''}`;
  }
  // dangerous: what the risk is (checked against the game files), what it means in this game,
  // and the policies that change how often dangerous techs come up
  function dangerBlock(t) {
    const rules = D.danger_rules || [], dg = t.danger;
    const val = r => { const pct = /_mult$/.test(r.modifier); const v = pct ? r.value * 100 : r.value; return (v > 0 ? '+' : v < 0 ? '−' : '±') + Math.abs(Math.round(v * 100) / 100) + (pct ? '%' : ''); };
    const mod = r => r.modifier === 'dangerous_tech_draw_chance_mult' ? 'Chance to be offered' : r.modifier_name || readable(r.modifier);
    const blocked = rules.find(r => r.active && r.modifier === 'dangerous_tech_draw_chance_mult' && r.value <= -1);
    const items = rules.map(r => `<li class="${r.active ? 'on' : ''}"><span class="rk">${esc(up(r.kind))}</span><b>${esc(r.name)}</b><span class="rv">${esc(mod(r))} ${r.value <= -1 && /_mult$/.test(r.modifier) ? 'none' : val(r)}</span>${r.active ? '<span class="stamp mini red">YOURS</span>' : ''}</li>`).join('');
    return `<div class="why dng-why"><b>‼ DANGEROUS · WHY</b>
      ${dg ? `<p class="risk">${esc(dg.risk)}</p><ul class="dd">${dg.details.map(x => `<li>${esc(x)}</li>`).join('')}</ul>
        ${dg.yours.length ? `<div class="sub">IN YOUR GAME</div><ul class="dd yours">${dg.yours.map(x => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}`
        : t.description ? `<div class="desc">${esc(t.description)}</div>` : ''}
      ${blocked ? `<p class="blk">Your empire has <b>${esc(blocked.name)}</b>: dangerous techs are not offered while it is in effect.</p>` : ''}
      ${items ? `<div class="sub">WHAT CHANGES HOW OFTEN DANGEROUS TECHS COME UP</div><ul class="drl">${items}</ul>` : ''}
      ${dg ? `<div class="note">Checked against the Stellaris ${esc(dg.checked)} game files.</div>` : ''}
    </div>`;
  }
  function closeDetails() { if (!dw) return; dw.classList.remove('open'); el.classList.remove('dopen'); }

  // ------------------------------------------------------------------ search
  let hits = [], hi = 0;
  function wireSearch() {
    const q = $('#tq', el), box = $('#tres', el);
    const hide = () => box.classList.remove('show');
    const paint = () => { $$('.sr', box).forEach((r, i) => r.classList.toggle('on', i === hi)); };
    const run = () => {
      hits = TT.search(q.value, 8); hi = 0;
      if (!q.value.trim()) { hide(); return; }
      box.innerHTML = hits.length ? hits.map((t, i) => `<div class="sr ${i === hi ? 'on' : ''}" data-i="${i}" role="option">${H.ti(t, 28)}<span class="nm">${esc(t.name)}</span><small>${esc(TT.AREA_NAME[t.area])} · ${SG[t.state]} ${esc(D.has_save ? TT.STATES[t.state].label : 'Tier ' + t.tier)}</small></div>`).join('') : '<div class="sr"><span></span><span class="nm faint">NO TECH MATCHES</span><span></span></div>';
      box.classList.add('show');
    };
    const pick = t => { hide(); q.value = ''; q.blur(); select(t.key, true); };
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
  }

  function renderAll() { settle(); renderTabs(); renderNow(); renderBoard(); persist(); }

  // ------------------------------------------------------------------ hooks for the core
  MF.views.techtree = {
    render(root, st, enter) {
      if (!T.built) {
        build(root);
        renderAll();
        if (T.sel) { const t = byKey.get(T.sel); if (t && t.area === T.area && nodeEl(t.key)) { openDetails(t); requestAnimationFrame(() => reveal(t.key, true)); } else { T.sel = null; markSelection(); } }
      } else if (!enter) renderAll();
    }
  };
  MF.openTech = k => {
    if (!byKey.has(k)) return;
    if (S.view !== 'techtree') MF.go('techtree', {noHash: true});
    select(k, true);
  };
  MF.treeRoute = b => {
    if (TT.areas.includes(b)) { if (b !== T.area || T.sel) setArea(b); }
    else if (byKey.has(b)) select(b, true);
  };
  MF.treeHash = () => T.sel ? 'techtree/' + T.sel : 'techtree/' + T.area;
  MF.treeEsc = () => {
    const box = el && $('#tres', el);
    if (box && box.classList.contains('show')) { box.classList.remove('show'); return true; }
    if (T.sel) { deselect(); return true; }
    return false;
  };
  MF.treeFocusSearch = () => { const q = el && $('#tq', el); if (q) q.focus(); };
})();
