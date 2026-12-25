/* History, part two: the page. One big stage and two small ones: the race (a chart that zooms and drags),
 * the galaxy (its borders at any date) and the story (one empire's chapters). While it plays, whatever
 * matters most takes the stage; a war takes it whole. Facts and words come from history.js.
 *
 * The map follows the Map page: its System names switch is the same one, and wire control's
 * "Other empires" hides here what it hides there. */
(function () {
  'use strict';
  const MF = window.MF, A = window.Overseer, H = MF.H, N = MF.hist, esc = A.esc;
  const $ = (q, e) => (e || document).querySelector(q), $$ = (q, e) => [...(e || document).querySelectorAll(q)];
  const n1 = v => Math.round(v * 10) / 10, cl = (v, a, b) => Math.max(a, Math.min(b, v)), up = s => String(s || '').toUpperCase();
  const NS = 'http://www.w3.org/2000/svg', SPEEDS = [0.25, 0.5, 1, 2, 4];
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ------------------------------------------------------------------ what the page remembers
  // k measure · n how many · peak ranked by their best · fe sleeping fallen empires · me always you ·
  // sp speed · cam follow · sc scale. y (the date, null = now), pick and war last until the page is left.
  const was = MF.LS.history || {};
  const S = {
    k: N.K.some(q => q[0] === was.k) ? was.k : 'pops', n: was.n || 10, peak: !!was.peak, fe: !!was.fe, me: was.me !== false,
    sp: SPEEDS.includes(was.sp) ? was.sp : 1, cam: was.cam !== false, sc: ['lin', 'log', 'pct'].includes(was.sc) ? was.sc : 'lin', y: null, pick: null, war: null
  };
  const keep = () => { MF.LS.history = {k: S.k, n: S.n, peak: S.peak, fe: S.fe, me: S.me, sp: S.sp, cam: S.cam, sc: S.sc}; MF.saveLS(); };
  const end = () => N.d.y1, brim = () => N.d.wide, now = () => (S.y == null ? end() : S.y);
  const others = () => N.mode() !== 'off';

  // ------------------------------------------------------------------ empire colours as lines
  /* The map prints them as flat ground; a 2 px line needs more contrast. The hue stays, the lightness moves to where it
     reads on the paper. Empires of (nearly) one colour get dashes, in their second flag colour when that helps. */
  let ink = {};
  const DASH = ['', '9 6', '2.5 5', '14 4 2.5 4', '5 3'];
  function colours() {
    const {toLch, inGamut} = MF.colour, E = N.d.E, seen = [];
    const fit = (c, dark) => {
      const [L, C, h] = toLch(c), grey = C < 0.025, u = cl((L - 0.2) / 0.55, 0, 1), k = grey ? C : cl(C * 1.2, 0.085, 0.19);
      const l = dark ? (grey ? 0.66 + u * 0.26 : 0.69 + u * 0.15) : grey ? 0.3 + u * 0.34 : 0.4 + u * 0.22;
      return {rgb: `rgb(${inGamut(l, k, h).join(',')})`, at: [l, k * Math.cos(h), k * Math.sin(h)]};
    };
    const far = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) * 100, size = i => Math.max(0, ...(E[i].pops || []).map(v => v || 0));
    ink = {};
    Object.keys(E).sort((a, b) => (b === N.d.me) - (a === N.d.me) || E[b].regular - E[a].regular || size(b) - size(a)).forEach(i => {
      const d = fit(E[i].color, false), k = fit(E[i].color, true), same = seen.filter(s => far(s, d.at) < 8).length, o = ink[i] = {d: d.rgb, k: k.rgb, dash: ''};
      if (same) {
        o.dash = DASH[1 + (same - 1) % 4];
        const two = E[i].color2 && fit(E[i].color2, false);
        if (two && far(two.at, d.at) > 11) { o.d2 = two.rgb; o.k2 = fit(E[i].color2, true).rgb; }
      }
      seen.push(d.at);
    });
  }
  const tint = i => { const c = ink[i]; return c ? `--lc:${c.d};--lk:${c.k};--l2:${c.d2 || 'var(--card)'};--k2:${c.k2 || 'var(--card)'}` : ''; };
  const you = i => (i === N.d.me ? 'You' : N.name(i));
  const short = (s, n) => (s.length > n ? s.slice(0, n - 1).trimEnd() + '…' : s);

  // ------------------------------------------------------------------ who is on the chart
  const order = (y, k) => N.order(k || S.k, y == null ? end() : y, {asleep: S.fe});
  const place = (i, y) => { const n = order(y).findIndex(q => q.i === i); return n < 0 ? null : n + 1; };
  function shown() {
    const l = N.order(S.k, end(), {asleep: S.fe, peak: S.peak}).slice(0, S.n === 'all' ? 999 : S.n).map(q => q.i);
    if ((S.me || !others()) && !l.includes(N.d.me) && N.series(S.k, N.d.me).length) l.push(N.d.me);
    return l;
  }

  // ------------------------------------------------------------------ the hover card (the app's own)
  let tipEl = null, tipBy = null;
  function tip(html, x, y, by) {
    tipBy = by || null;
    if (!tipEl) { tipEl = document.createElement('div'); tipEl.className = 'pc-tip hy-tip'; document.body.appendChild(tipEl); }
    if (html != null) tipEl.innerHTML = html;
    tipEl.classList.add('on');
    const r = tipEl.getBoundingClientRect();
    const l = x + 16 + r.width > innerWidth - 8 ? x - r.width - 14 : x + 16, t = y + 16 + r.height > innerHeight - 8 ? y - r.height - 14 : y + 16;
    tipEl.style.transform = `translate(${Math.max(8, l)}px,${Math.max(8, t)}px)`;
  }
  const untip = () => { tipBy = null; if (tipEl) tipEl.classList.remove('on'); };
  document.addEventListener('pointermove', () => { if (tipBy && !(tipBy.isConnected && (tipBy.matches(':hover') || tipBy === document.activeElement))) untip(); }, {passive: true});
  const row = (a, b) => `<div class="tq"><span>${a}</span><em>${b}</em><small></small></div>`;
  function eventTip(e) {
    const [h, b] = N.headline(e), p = N.place(e);
    return `<b>${N.mark(e)}<span>${esc(N.plain(h))}</span></b><p>${esc(N.date(e.d))}${p ? ` · ${esc(p[0])}` : ''}</p>${b ? `<p class="s">${esc(N.plain(b))}</p>` : ''}`;
  }
  document.addEventListener('pointerover', e => { const t = e.target.closest && e.target.closest('#v-history [data-ev]'); if (t && N.d) tip(eventTip(N.d.ev[+t.dataset.ev]), e.clientX, e.clientY, t); });
  document.addEventListener('pointerout', e => { const t = e.target.closest && e.target.closest('#v-history [data-ev]'); if (t && !(e.relatedTarget && t.contains(e.relatedTarget))) untip(); });

  // ------------------------------------------------------------------ the folded options: one tag, no room taken
  const kshort = {power: 'FLEET', size: 'SIZE', score: 'SCORE'};
  const tag = () => `<button class="hy-tag" data-opt aria-haspopup="true" aria-expanded="false" title="What the chart shows, and for how many empires"><b>${esc(kshort[S.k] || up(N.kname(S.k)))}</b>
    <i>${!others() ? 'YOU' : S.n === 'all' ? `ALL ${N.order(S.k, end(), {asleep: S.fe, peak: S.peak}).length}` : `TOP ${S.n}`}${others() && S.peak ? ' AT THEIR PEAK' : ''}</i><u>▾</u></button>`;
  function options() {
    const all = N.regular().length + (S.fe ? N.asleep().length : 0), intel = N.mode() === 'intel';
    const seg = (a, cur, l) => `<div class="seg mini">${l.map(q => `<button data-${a}="${q[0]}" class="${String(q[0]) === String(cur) ? 'on' : ''}" ${q[2] || ''}>${q[1]}</button>`).join('')}</div>`;
    const box = (a, on, t) => `<label><input type="checkbox" data-c="${a}" ${on ? 'checked' : ''}>${t}</label>`;
    return `<div class="hy-pop hy-opt" role="dialog" aria-label="What the chart shows">
      <div class="hy-ks">${N.K.map(q => `<button data-k="${q[0]}" class="${q[0] === S.k ? 'on' : ''}"${intel && N.need(q[0]) ? ` title="For other empires: needs intel ${N.need(q[0])}"` : ''}><b>${q[1]}</b><span>${N.f(N.at(q[0], N.d.me, end()))}</span></button>`).join('')}</div>
      ${others() ? `<div class="hy-or"><span>HOW MANY</span>${seg('n', S.n, [5, 10, 20, 50].map(n => [n, n, n > all ? `disabled title="${intel ? `You know ${all} empires` : `This galaxy has ${all} empires`}"` : '']).concat([['all', `ALL ${all}`]]))}</div>
      <div class="hy-or"><span>THE BIGGEST</span>${seg('by', S.peak ? 'peak' : 'now', [['now', 'TODAY'], ['peak', 'AT THEIR PEAK', 'title="The biggest they ever were, empires that are gone too"']])}</div>
      <div class="hy-oc">${box('me', S.me, 'Always show me')}${N.asleep().length ? box('fe', S.fe, 'Sleeping fallen empires') : ''}</div>` : ''}</div>`;
  }
  const shut = back => {
    let any = false;
    $$('.hy-pop').forEach(p => { p.remove(); any = true; });
    $$('.hy-page [data-opt]').forEach(b => b.setAttribute('aria-expanded', 'false'));
    if (any && back) focus1($('.hy-page .big [data-opt]') || $('.hy-page [data-opt]'));
    return any;
  };
  // whoever works the page by keyboard keeps their place when a control is drawn anew
  const keys = () => !!document.activeElement && document.activeElement.matches(':focus-visible');
  const focus1 = q => { if (q) q.focus({preventScroll: true}); };
  const same1 = q => { const a = q && ['data-k', 'data-n', 'data-by', 'data-c'].find(n => q.hasAttribute(n)); return a ? `[${a}="${q.getAttribute(a)}"]` : null; };
  document.addEventListener('pointerdown', e => { if (!e.target.closest('.hy-pop,[data-opt]')) shut(); }, true);
  function wireOptions(el, fn) {
    const make = html => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstChild; };
    el.addEventListener('click', e => {
      const b = e.target.closest('[data-opt]'), p = e.target.closest('.hy-opt');
      if (b) {
        const open = $('.hy-opt', el);
        shut();
        if (open) return;
        const byKey = keys(), q = make(options()), r = b.getBoundingClientRect(), h = el.getBoundingClientRect();
        el.appendChild(q);
        b.setAttribute('aria-expanded', 'true');
        q.style.left = `${cl(r.left - h.left, 0, h.width - q.offsetWidth - 6)}px`;
        q.style.top = `${r.bottom - h.top + 6 + q.offsetHeight > h.height ? Math.max(4, r.top - h.top - q.offsetHeight - 6) : r.bottom - h.top + 6}px`;
        if (byKey) focus1($('.hy-ks .on', q));
        return;
      }
      if (!p) return;
      const c = e.target.closest('button'), i = e.target.closest('input');
      if (i) S[i.dataset.c] = i.checked;
      else if (c && !c.disabled) {
        if (c.dataset.k) S.k = c.dataset.k;
        if (c.dataset.n) S.n = c.dataset.n === 'all' ? 'all' : +c.dataset.n;
        if (c.dataset.by) S.peak = c.dataset.by === 'peak';
      } else return;
      keep();
      const q = make(options()), held = same1(i || c), byKey = keys();
      q.style.left = p.style.left; q.style.top = p.style.top;
      p.replaceWith(q);
      if (byKey && held) focus1($(held, q));
      $$('.hy-tag', el).forEach(t => { const w = make(tag()); w.setAttribute('aria-expanded', 'true'); t.replaceWith(w); });
      fn();
    });
  }

  // the chart opens where its lines begin when that is well into the game
  const opens = () => {
    const y0 = N.d.y0, f = Math.min(...shown().map(i => N.series(S.k, i)).filter(p => p.length > 1).map(p => p[0].y));
    return Number.isFinite(f) && f - y0 > (brim() - y0) * 0.15 ? Math.max(y0, Math.min(f - (brim() - f) * 0.04, brim() - 10)) : y0;
  };

  // ------------------------------------------------------------------ things that redraw when their box changes size
  const RO = new ResizeObserver(es => es.forEach(e => { const c = e.target.hyPart; if (!c) return; if (!e.target.isConnected) return RO.unobserve(e.target); if (e.target.clientWidth) c.sized(); else untip(); }));
  const watch = (host, part) => { host.hyPart = part; RO.observe(host); };

  // ------------------------------------------------------------------ the chart
  const pen = document.createElement('canvas').getContext('2d'), wide = (t, font) => { pen.font = font; return pen.measureText(t).width; };
  function ticks(lo, hi, n) {
    const s = (hi - lo) / n || 1, p = 10 ** Math.floor(Math.log10(s)), q = s / p, k = (q > 5 ? 10 : q > 2.5 ? 5 : q > 2 ? 2.5 : q > 1 ? 2 : 1) * p, o = [];
    for (let v = Math.ceil(lo / k) * k; v <= hi + k * 1e-6; v += k) o.push(Math.abs(v) < k * 1e-6 ? 0 : v);
    return o;
  }
  const from = (p, y) => { let a = 0, b = p.length; while (a < b) { const m = (a + b) >> 1; if (p[m].y < y) a = m + 1; else b = m; } return a; };
  const MONTH = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

  /* o: onDate(y) · onPick(id) · onWar(i) · onUser() the hand took over · onView() · focus() -> ids to bring out · note() -> html */
  function Chart(host, o) {
    const c = {host, a: opens(), b: brim(), lo: 0, hi: 1, manual: false, still: false, playing: false, head: 0, hot: null, ids: []};
    host.classList.add('hy-ch'); host.tabIndex = 0; host.setAttribute('role', 'img');
    host.setAttribute('aria-label', 'Every empire over time. Scroll to zoom, drag to move, double-click to see it all.');
    host.innerHTML = `<svg class="hy-sv"><g class="hy-bk"></g><g class="hy-ln"></g><g class="hy-fr"></g><g class="hy-hs"></g><g class="hy-xh"></g></svg>
      <div class="hy-lg">${tag()}<span class="hy-rd"></span></div><div class="hy-note"></div><span class="hy-xt"></span><span class="hy-yt"></span>
      <div class="hy-sc"><button data-fit title="Fit the height to what is on screen">AUTO</button><button data-sc="log" title="Equal steps for equal growth: small empires become readable">LOG</button><button data-sc="pct" title="Growth since the left edge of the chart">%</button></div>`;
    const sv = $('.hy-sv', host), css = getComputedStyle(document.documentElement), cond = css.getPropertyValue('--cond'), mono = css.getPropertyValue('--mono');
    const heads = new Map(), clip = 'hyc' + Math.random().toString(36).slice(2, 8);
    let raf = 0, anim = 0, base = {};
    const scale = (v, i) => (S.sc === 'log' ? Math.log10(Math.max(1, v)) : S.sc === 'pct' ? (v / (base[i] || v || 1) - 1) * 100 : v);
    const label = v => (S.sc === 'pct' ? `${v > 0 ? '+' : ''}${Math.abs(v) >= 1000 ? N.f(v) : Math.round(v)}%`.replace('-', '−') : N.f(S.sc === 'log' ? 10 ** v : v));
    c.x = y => (y - c.a) / (c.b - c.a) * c.pr;
    c.yOf = v => c.pb - (v - c.lo) / (c.hi - c.lo || 1) * (c.pb - c.pt);
    c.t = px => c.a + px / c.pr * (c.b - c.a);

    const visible = p => p.slice(Math.max(0, from(p, c.a) - 1), Math.min(p.length, from(p, c.b) + 1));
    // the labels take only the room the empires on the chart need
    function layout(L) {
      const W = c.W = host.clientWidth, h = c.H = host.clientHeight, room = Math.max(1, Math.floor((h - 46) / 17));
      const figures = Math.max(20, ...L.map(i => wide(N.f(N.lineAt(S.k, i, c.e)), `600 12px ${mono}`)));
      c.named = W >= 700; c.max = W > 1150 ? 26 : 17;
      const names = c.named ? Math.max(20, ...L.slice(0, room).map(i => wide(short(you(i), c.max), `700 12.5px ${cond}`))) : 0;
      c.G = Math.ceil(50 + (c.named ? names + 12 : 0) + figures);
      Object.assign(c, {pr: W - c.G, pt: 14, pb: h - 43, room});
    }
    // the height that fits what is on screen, for the empires that are chosen
    function fitted(L, till) {
      let lo = Infinity, hi = -Infinity;
      const see = (i, v) => { const q = scale(v, i); lo = Math.min(lo, q); hi = Math.max(hi, q); };
      L.forEach(i => {
        visible(N.series(S.k, i)).forEach(q => { if (q.y >= c.a - 0.01 && q.y <= till + 0.01) see(i, q.v); });
        [c.a, till].forEach(y => { const v = N.lineAt(S.k, i, y); if (v != null) see(i, v); });
      });
      c.bare = hi < lo;
      if (c.bare) return [0, 1];
      if (S.sc === 'lin' && lo < hi * 0.3) lo = 0;
      const m = hi - lo || Math.abs(hi) || 1, a = lo === 0 && S.sc === 'lin' ? 0 : lo - m * 0.06, h = c.pb - c.pt, top = Math.min(h * 0.38, 40 + c.head + (c.noted && !c.head && c.W > 700 ? 26 : 0));
      return [a, a + (hi + m * 0.02 - a) * h / Math.max(1, h - top)];
    }
    // on LOG an even growth is a curve
    const bend = (a, q, i) => Array.from({length: 23}, (_, n) => (n + 1) / 24).map(u => `L${n1(c.x(a.y + (q.y - a.y) * u))} ${n1(c.yOf(scale(a.v + (q.v - a.v) * u, i)))}`).join('');
    // a line, and apart from it the stretches without a save
    function path(p, i) {
      let d = '', gaps = '', a = null;
      for (const q of p) {
        const X = n1(c.x(q.y)), Y = n1(c.yOf(scale(q.v, i)));
        if (!a) d += `M${X} ${Y}`;
        else if (q.y - a.y > N.NEAR) { if (a.y < c.b && q.y > c.a) c.gap = true; gaps += `M${a.X} ${a.Y}${S.sc === 'log' ? bend(a, q, i) : ''}L${X} ${Y}`; d += `M${X} ${Y}`; } else d += N.steps(S.k) ? `H${X}V${Y}` : `L${X} ${Y}`;
        a = {y: q.y, v: q.v, X, Y};
      }
      return [d, gaps];
    }
    function line(i) {
      const p = visible(N.series(S.k, i));
      if (!p.length) return '';
      const [d, gaps] = path(p, i), q = ink[i], x = N.d.E[i].x, l = p[p.length - 1], me = i === N.d.me;
      // the saves themselves, while there is room to tell them apart
      const dots = c.pr / Math.max(1, p.length) > 11 ? p.map(z => `<rect class="hy-pt" x="${n1(c.x(z.y)) - 2}" y="${n1(c.yOf(scale(z.v, i))) - 2}" width="4" height="4"/>`).join('') : '';
      const gone = x != null && x < c.b && x > c.a ? `<path class="hy-xx" d="M${n1(c.x(l.y)) - 4} ${n1(c.yOf(scale(l.v, i))) - 4}l8 8m0 -8l-8 8"/>` : '';
      return `<g class="hy-l${me ? ' me' : ''}" data-e="${i}" style="${tint(i)}"><path class="hy-cs" d="${d}"/>${me ? `<path class="hy-ik" d="${d}"/>` : ''}<path class="hy-mn" d="${d}"/>${q.dash ? `<path class="hy-l2" stroke-dasharray="${q.dash}" d="${d}"/>` : ''}${gaps ? `<path class="hy-dg" d="${gaps}"/>` : ''}${dots}${gone}</g>`;
    }
    // names and figures where each line leaves the chart; kept and moved, so flags don't blink
    function labels(L, at, pb) {
      const spread = 17, edge = at != null && (c.playing || at > c.b) ? Math.min(at, c.b) : Math.min(c.b, end()), focus = o.focus();
      let q = L.map(i => { const v = N.lineAt(S.k, i, edge); return v == null ? null : {i, w: N.reading(S.k, i, c.e), y: c.yOf(scale(v, i)), yy: 0}; })
        .filter(z => z && z.y > -30 && z.y < pb + 30).sort((a, b) => a.y - b.y);
      if (q.length > c.room) {
        const rank = order(edge).map(z => z.i), stay = [N.d.me, S.pick, ...focus];
        const drop = q.filter(z => !stay.includes(z.i)).sort((a, b) => rank.indexOf(b.i) - rank.indexOf(a.i)).slice(0, q.length - c.room);
        q = q.filter(z => !drop.includes(z));
      }
      q.forEach((z, n) => { z.yy = Math.max(9, n ? Math.max(z.y, q[n - 1].yy + spread) : z.y); });
      const over = q.length ? q[q.length - 1].yy - (pb - 4) : 0;
      if (over > 0) { q[q.length - 1].yy -= over; for (let n = q.length - 2; n >= 0; n--) q[n].yy = Math.min(q[n].yy, q[n + 1].yy - spread); }
      const xe = Math.min(c.pr, c.x(edge)), seen = new Set(), layer = $('.hy-hs', sv);
      const put = (n, k, v) => { if (n.getAttribute(k) !== String(v)) n.setAttribute(k, v); }, say = (n, t) => { if (n.textContent !== t) n.textContent = t; };
      q.forEach(z => {
        seen.add(z.i);
        let g = heads.get(z.i);
        if (!g) {
          g = document.createElementNS(NS, 'g');
          g.dataset.e = z.i;
          g.setAttribute('class', `hy-hd${z.i === N.d.me ? ' me' : ''}`); g.setAttribute('style', tint(z.i));
          g.innerHTML = `<path/>${N.hasFlag(z.i) ? `<image href="${N.flagSrc(z.i)}" width="16" height="16"/>` : '<rect class="hy-dd" width="16" height="16"/>'}<text></text><text class="v"></text><rect class="hit" height="17"/>`;
          heads.set(z.i, g); layer.appendChild(g);
        }
        const [lead, flag, nm, v, hit] = g.children, Y = n1(z.yy);
        put(lead, 'd', `M${n1(xe)} ${n1(z.y)}L${n1(c.pr + 9)} ${Y}H${n1(c.pr + 14)}`);
        put(flag, 'x', n1(c.pr + 15)); put(flag, 'y', n1(z.yy - 8));
        put(nm, 'x', n1(c.pr + 38)); put(nm, 'y', n1(z.yy + 4)); say(nm, c.named ? short(you(z.i), c.max) : '');
        put(v, 'x', n1(c.W - 6)); put(v, 'y', n1(z.yy + 4)); say(v, z.w || '–');
        put(hit, 'x', n1(c.pr + 4)); put(hit, 'y', n1(z.yy - 8.5)); put(hit, 'width', c.G - 6);
      });
      heads.forEach((g, i) => { if (!seen.has(i)) { g.remove(); heads.delete(i); } });
    }

    c.paint = () => {
      raf = 0;
      if (!host.isConnected || !host.clientWidth || host.clientHeight < 90) return;
      const at = S.y == null || S.y >= end() - 0.01 ? null : S.y;
      c.now = at; c.e = at == null ? Math.min(c.b, end()) : at;
      const L = c.ids = shown();
      c.gap = false;
      o.focus().forEach(i => { if (!L.includes(i) && N.series(S.k, i).length) L.push(i); });
      base = {};
      if (S.sc === 'pct') L.forEach(i => { const p = N.series(S.k, i); base[i] = N.lineAt(S.k, i, c.a) || (p.find(q => q.y >= c.a && q.v > 0) || {}).v || 1; });
      layout(L);
      if (!c.manual && !c.still) {
        const [lo, hi] = fitted(L, c.playing && at != null ? Math.min(c.b, at + 0.5) : c.b);
        if (c.jump) { c.lo = lo; c.hi = hi; c.jump = false; } else {
          c.lo += (lo - c.lo) * 0.26; c.hi += (hi - c.hi) * 0.26;
          if (Math.abs(hi - c.hi) + Math.abs(lo - c.lo) > (hi - lo) * 0.004) c.draw(); else { c.lo = lo; c.hi = hi; }
        }
      }
      const {pb, pr} = c, back = [], front = [];
      sv.setAttribute('width', c.W); sv.setAttribute('height', c.H);
      // wars behind everything: yours, and those of the empire you picked
      warsShown().forEach(w => {
        const a = cl(c.x(w.a0), 0, pr), b = cl(c.x(w.b0), 0, pr);
        if (b <= 0 || a >= pr) return;
        const W = Math.max(4, b - a), foe = w.a.includes(N.d.me) ? w.d[0] : w.a[0], t = W > 190 && N.mineIn(w) ? `WAR WITH ${up(short(N.name(foe), Math.floor(W / 9) - 8))}` : 'WAR';
        back.push(`<g class="hy-w${S.war === w.i ? ' on' : ''}" data-w="${w.i}"><rect class="hy-wa" x="${n1(a)}" y="0" width="${n1(W)}" height="${n1(pb)}"/><rect class="hy-wb" x="${n1(a)}" y="0" width="${n1(W)}" height="${W > 34 ? 15 : 5}"/>${W > 34 ? `<text x="${n1(a + W / 2)}" y="11.5">${esc(t)}</text>` : ''}</g>`);
      });
      let grid = c.bare || S.sc === 'log' ? [] : ticks(c.lo, c.hi, c.H > 360 ? 6 : 4);
      if (S.sc === 'log' && !c.bare) { for (let e = Math.floor(c.lo); e <= c.hi; e++) [1, 2, 5].forEach(m => { const v = Math.log10(m) + e; if (v >= c.lo && v <= c.hi) grid.push(v); }); if (grid.length > 9) grid = grid.filter((_, i) => i % 3 === 0); }
      grid.forEach(v => {
        const y = c.yOf(v);
        if (y < 8 || y > pb + 1) return;
        back.push(`<path class="hy-gr" d="M0 ${n1(y)}H${n1(pr)}"/>`);
        front.push(`<text class="hy-yl" x="6" y="${n1(y) - 4}">${label(v).replace(/\.0k$/, 'k')}</text>`);
      });
      const span = c.b - c.a, step = [1 / 12, 0.25, 0.5, 1, 2, 5, 10, 20, 25, 50, 100].find(s => s / span * pr >= (s < 1 ? 58 : 50)) || 100;
      for (let t = Math.ceil(c.a / step - 1e-6) * step; t <= c.b + 1e-6; t += step) {
        const X = c.x(t), y = Math.floor(t + 1e-4), m = Math.round((t - y) * 12);
        if (X >= 12 && X <= pr - 8) front.push(`<path class="hy-tk" d="M${n1(X)} ${pb}v4"/><text class="hy-xl${step < 1 && !m ? ' b' : ''}" x="${n1(X)}" y="${pb + 16}">${step < 1 && m ? MONTH[m] : y}</text>`);
      }
      front.push(`<path class="hy-ax" d="M0 ${n1(pb)}H${n1(pr)}"/>`);
      const X1 = at == null ? pr : cl(c.x(at), 0, pr), body = L.slice().reverse().map(line).join('');
      const inside = `<clipPath id="${clip}a"><rect x="0" y="0" width="${n1(X1)}" height="${n1(pb)}"/></clipPath><clipPath id="${clip}b"><rect x="${n1(X1)}" y="0" width="${n1(Math.max(0, pr - X1))}" height="${n1(pb)}"/></clipPath>
        ${at != null && !c.playing ? `<g class="hy-gh" clip-path="url(#${clip}b)">${body}</g>` : ''}<g clip-path="url(#${clip}a)">${body}</g>`;
      if (at != null) {
        front.push(`<path class="hy-nw" d="M${n1(X1)} 0V${n1(pb)}"/>`);
        if (at >= c.a && at <= c.b) L.forEach(i => { const v = N.lineAt(S.k, i, at), z = i === N.d.me ? 9 : 6; if (v != null) front.push(`<rect class="hy-dt" data-e="${i}" style="${tint(i)}" x="${n1(X1 - z / 2)}" y="${n1(c.yOf(scale(v, i)) - z / 2)}" width="${z}" height="${z}"/>`); });
      }
      // what happened, under the years: yours first, none on top of another
      const taken = [];
      railEvents().forEach(e => {
        const X = c.x(e.y);
        if (e.y < c.a || e.y > c.b || (c.playing && e.y > c.e) || X < 7 || X > pr - 7 || taken.some(q => Math.abs(q - X) < 15)) return;
        taken.push(X);
        front.push(`<g class="hy-ev${N.bad(e) ? ' bad' : ''}${N.mine(e) ? ' me' : ''}" data-ev="${e.i}" transform="translate(${n1(X - 7)} ${pb + 21})"><path class="hit" d="M-2 -3h18v20h-18z"/><path fill-rule="evenodd" transform="scale(.583)" d="${N.markPath(e)}"/></g>`);
      });
      labels(L, at, pb);
      $('.hy-bk', sv).innerHTML = back.join(''); $('.hy-ln', sv).innerHTML = inside; $('.hy-fr', sv).innerHTML = front.join('');
      $('[data-fit]', host).classList.toggle('on', !c.manual);
      $$('[data-sc]', host).forEach(b => b.classList.toggle('on', b.dataset.sc === S.sc));
      const note = o.note ? o.note(c) : '', el = $('.hy-note', host);
      if (c.noted !== note) { c.noted = note; el.innerHTML = note; c.draw(); }
      c.mark(); read();
    };
    c.draw = () => { c.still = false; if (!raf) raf = requestAnimationFrame(c.paint); };
    c.sized = () => { c.jump = true; c.draw(); };
    c.mark = () => { const out = new Set(o.focus()); host.classList.toggle('foc', !!c.hot || out.size > 0); $$('[data-e]', sv).forEach(g => g.classList.toggle('hot', c.hot ? g.dataset.e === c.hot : out.has(g.dataset.e))); };

    // the reading in the corner, the way trading charts do it
    let cursor = null;
    function read() {
      const y = cursor == null ? c.e : cursor, i = c.hot || S.pick || N.d.me, p = place(i, y), told = N.reading(S.k, i, y), grew = N.decade(S.k, i, y);
      $('.hy-rd', host).innerHTML = `<b>${up(N.monthOf(y))}</b><i style="${tint(i)}"></i><span>${esc(you(i))}</span><em>${told ? told : N.d.Y.some(q => Math.abs(q - y) < 1) ? '–' : 'no save'}</em>${p && others() ? `<small>${N.ord(p)}</small>` : ''}${grew ? `<small>${grew} in 10 years</small>` : ''}`;
    }
    const hide = () => { cursor = null; $('.hy-xh', sv).innerHTML = ''; $('.hy-xt', host).style.display = $('.hy-yt', host).style.display = 'none'; read(); };

    // the years on screen
    c.view = (a, b, ms) => {
      const E = brim(), full = E - N.d.y0, s = cl(b - a, 0.5, full * 1.04), m = (a + b) / 2;
      a = m - s / 2; b = m + s / 2;
      if (b > E + s * 0.06) { b = E + s * 0.06; a = b - s; }
      if (a < N.d.y0 - s * 0.02) { a = N.d.y0; b = Math.min(E + s * 0.06, a + s); }
      cancelAnimationFrame(anim);
      if (!ms || still()) { c.a = a; c.b = b; c.draw(); o.onView(); return; }
      const a0 = c.a, b0 = c.b, t0 = performance.now();
      const go = t => {
        const u = cl((t - t0) / ms, 0, 1), e = u < 0.5 ? 4 * u * u * u : 1 - (-2 * u + 2) ** 3 / 2;
        c.a = a0 + (a - a0) * e; c.b = b0 + (b - b0) * e;
        c.draw(); o.onView();
        if (u < 1 && host.isConnected) anim = requestAnimationFrame(go);
      };
      anim = requestAnimationFrame(go);
    };
    c.all = ms => { c.manual = false; c.view(N.d.y0, brim(), ms == null ? 420 : ms); };
    c.home = () => { c.manual = false; c.view(opens(), brim(), 420); };
    const user = () => { cancelAnimationFrame(anim); o.onUser(); };
    const stretch = k => { const m = (c.lo + c.hi) / 2, h = (c.hi - c.lo) / 2 * k; c.manual = true; c.lo = S.sc === 'lin' ? Math.max(0, m - h) : m - h; c.hi = m + h; c.draw(); };
    host.addEventListener('wheel', e => {
      e.preventDefault(); user();
      const px = e.clientX - host.getBoundingClientRect().left;
      if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) { const d = (e.deltaX || e.deltaY) / c.pr * (c.b - c.a); return c.view(c.a + d, c.b + d); }
      if (px > c.pr) return stretch(Math.exp(e.deltaY * 0.0016));
      const x = cl(px, 0, c.pr), t = c.t(x), s = cl((c.b - c.a) * Math.exp(cl(e.deltaY, -240, 240) * 0.0016), 0.5, (brim() - N.d.y0) * 1.04), a = t - x / c.pr * s;
      c.view(a, a + s);
    }, {passive: false});

    // drag the lines to move, the years or the figures to stretch them; two fingers pinch
    const fingers = new Map();
    let drag = null;
    const close = (px, py) => {
      const y = c.t(px);
      let b = null;
      if (c.playing && c.now != null && y > c.now) return null;
      c.ids.forEach(i => { const v = N.lineAt(S.k, i, y); if (v == null) return; const d = Math.abs(c.yOf(scale(v, i)) - py); if (d < 13 && (!b || d < b.d)) b = {i, d}; });
      return b && b.i;
    };
    host.addEventListener('pointerdown', e => {
      if (e.button || e.target.closest('button')) return;
      const r = host.getBoundingClientRect(), px = e.clientX - r.left, py = e.clientY - r.top;
      fingers.set(e.pointerId, [px, py]);
      if (fingers.size === 2) { const [p, q] = [...fingers.values()], m = (p[0] + q[0]) / 2; drag = {k: 'pinch', d: Math.abs(p[0] - q[0]) || 1, s: c.b - c.a, m: c.t(m), px: m}; return; }
      const hit = e.target.closest('[data-w],[data-ev]'), head = e.target.closest('.hy-hd');
      drag = {k: head ? 'none' : px > c.pr ? 'y' : py > c.pb ? 'x' : 'pan', px, py, a: c.a, b: c.b, lo: c.lo, hi: c.hi, hit: hit && (hit.dataset.w == null || py < 16) ? hit : null, head: head && head.dataset.e, moved: false};
      host.setPointerCapture(e.pointerId); host.focus({preventScroll: true});
    });
    host.addEventListener('pointermove', e => {
      const r = host.getBoundingClientRect(), px = e.clientX - r.left, py = e.clientY - r.top;
      if (fingers.has(e.pointerId)) fingers.set(e.pointerId, [px, py]);
      if (drag && drag.k === 'pinch') {
        if (fingers.size < 2) return;
        const [p, q] = [...fingers.values()], s = drag.s * drag.d / (Math.abs(p[0] - q[0]) || 1), a = drag.m - drag.px / c.pr * s;
        user(); return c.view(a, a + s);
      }
      if (drag && drag.k !== 'none') {
        const dx = px - drag.px, dy = py - drag.py;
        if (!drag.moved && Math.hypot(dx, dy) < 4) return;
        if (!drag.moved) { drag.moved = true; user(); host.classList.add('drag'); hide(); }
        if (drag.k === 'pan') {
          const d = -dx / c.pr * (drag.b - drag.a);
          c.view(drag.a + d, drag.b + d);
          if (c.manual) { const v = dy / (c.pb - c.pt) * (drag.hi - drag.lo); c.lo = drag.lo + v; c.hi = drag.hi + v; }
        } else if (drag.k === 'x') c.view(drag.b - (drag.b - drag.a) * Math.exp(-dx * 0.005), drag.b);
        else { c.lo = drag.lo; c.hi = drag.hi; stretch(Math.exp(dy * 0.005)); }
        return;
      }
      if (e.target.closest('[data-ev],button')) { if (c.hot) { c.hot = null; c.mark(); } return hide(); }
      const head = e.target.closest('.hy-hd'), hot = head ? head.dataset.e : px < c.pr && py < c.pb ? close(px, py) : null;
      if (hot !== c.hot) { c.hot = hot; c.mark(); }
      host.classList.toggle('pt', !!hot);
      if (px > c.pr || py > c.pb) return hide();
      // the cursor jumps from save to save where they are far enough apart to see
      let y = c.t(px);
      const save = N.d.Y.reduce((a, b) => (Math.abs(b - y) < Math.abs(a - y) ? b : a));
      if (Math.abs(c.x(save) - px) < 12) y = save;
      cursor = Math.min(y, end());
      const X = c.x(cursor), xt = $('.hy-xt', host), yt = $('.hy-yt', host);
      $('.hy-xh', sv).innerHTML = `<path d="M${n1(X)} 0V${n1(c.pb)}M0 ${n1(py)}H${n1(c.pr)}"/>`;
      xt.textContent = up(N.monthOf(cursor)); xt.style.cssText = `display:block;left:${n1(cl(X, 36, c.pr - 36))}px;top:${c.pb + 1}px`;
      yt.textContent = label(c.lo + (c.pb - py) / (c.pb - c.pt) * (c.hi - c.lo)); yt.style.cssText = `display:block;left:0;top:${n1(py)}px`;
      read();
    });
    const up1 = e => {
      fingers.delete(e.pointerId);
      const d = drag;
      drag = null; host.classList.remove('drag');
      if (!d || d.moved || d.k === 'pinch' || e.type === 'pointercancel') return;
      if (d.head) return o.onPick(d.head);
      if (d.hit) return d.hit.dataset.w != null ? o.onWar(+d.hit.dataset.w) : o.onDate(N.d.ev[+d.hit.dataset.ev].y + 0.02);
      if (d.k !== 'pan') return;
      // a second click makes it a double click, which only looks at everything: it takes the first one back
      if (!c.was || performance.now() - c.was.t > 600) c.was = {t: performance.now(), y: S.y, pick: S.pick};
      const i = close(d.px, d.py);
      if (i && i !== S.pick) o.onPick(i);
      let y = c.t(d.px);
      const save = N.d.Y.reduce((a, b) => (Math.abs(b - y) < Math.abs(a - y) ? b : a));
      if (Math.abs(c.x(save) - d.px) < 12) y = save;
      o.onDate(cl(y, N.d.y0, end()));
    };
    host.addEventListener('pointerup', up1); host.addEventListener('pointercancel', up1);
    host.addEventListener('pointerleave', () => { if (drag) return; c.hot = null; c.mark(); hide(); });
    host.addEventListener('dblclick', e => { if (e.target.closest('button')) return; user(); if (e.clientX - host.getBoundingClientRect().left > c.pr) { c.manual = false; return c.draw(); } if (c.was) { o.undo(c.was); c.was = null; } c.all(); });
    host.addEventListener('keydown', e => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const s = c.b - c.a, k = {ArrowLeft: [-s * 0.12, -s * 0.12], ArrowRight: [s * 0.12, s * 0.12], '+': [s * 0.12, -s * 0.12], '=': [s * 0.12, -s * 0.12], '-': [-s * 0.15, s * 0.15]}[e.key];
      if (!k && e.key !== 'Home') return;
      e.preventDefault(); e.stopPropagation(); user();
      if (k) c.view(c.a + k[0], c.b + k[1], 160); else c.all();
    });
    $('.hy-sc', host).addEventListener('click', e => {
      const b = e.target.closest('button');
      if (!b) return;
      if (b.dataset.sc) { S.sc = S.sc === b.dataset.sc ? 'lin' : b.dataset.sc; c.manual = false; keep(); c.sized(); } else { c.manual = !c.manual; c.draw(); }
    });
    c.jump = true; c.paint(); watch(host, c);
    return c;
  }
  const warsShown = () => N.wars().filter(w => N.mineIn(w) || (S.pick && N.sides(w).includes(S.pick)));
  const railEvents = () => N.events().filter(e => e.lv === 1 && (N.mine(e) || e.who.includes(S.pick) || !e.who.length)).sort((a, b) => N.mine(b) - N.mine(a) || N.weight(b) - N.weight(a));

  // ------------------------------------------------------------------ the whole game in a strip: drag the window, or its ends
  function Strip(host, c, o) {
    const n = {host}, x = y => (y - N.d.y0) / (brim() - N.d.y0) * host.clientWidth, years = px => px / host.clientWidth * (brim() - N.d.y0);
    host.classList.add('hy-nv');
    host.innerHTML = '<svg></svg><div class="hy-win"><i class="l"></i><i class="r"></i></div><span class="hy-now"></span>';
    n.draw = () => {
      const w = host.clientWidth, h = host.clientHeight, out = [], svg = $('svg', host);
      if (!w) return;
      const top = N.order(S.k, end(), {peak: true}).slice(0, 3).map(q => q.i).filter(i => i !== N.d.me).concat([N.d.me]);
      const hi = Math.max(1, ...top.flatMap(i => N.series(S.k, i).map(q => q.v))), Y = v => h - 15 - v / hi * (h - 20);
      warsShown().forEach(q => out.push(`<rect class="hy-nwr" x="${n1(x(q.a0))}" y="0" width="${n1(Math.max(2, x(q.b0) - x(q.a0)))}" height="${h - 14}"/>`));
      top.forEach(i => out.push(`<path class="${i === N.d.me ? 'me' : ''}" style="${tint(i)}" d="${N.series(S.k, i).map((q, m) => `${m ? 'L' : 'M'}${n1(x(q.y))} ${n1(Y(q.v))}`).join('')}"/>`));
      const span = brim() - N.d.y0, step = [1, 2, 5, 10, 20, 50, 100].find(s => s / span * w >= 46) || 100;
      for (let t = Math.ceil(N.d.y0 / step) * step; t <= brim(); t += step) out.push(`<text x="${n1(x(t)) + (x(t) < 14 ? 2 : 0)}" y="${h - 3}"${x(t) < 14 ? ' style="text-anchor:start"' : x(t) > w - 16 ? ' style="text-anchor:end"' : ''}>${t}</text>`);
      svg.setAttribute('width', w); svg.setAttribute('height', h); svg.innerHTML = out.join('');
      n.move();
    };
    n.sized = n.draw;
    n.move = () => {
      const a = Math.max(0, x(c.a)), b = Math.min(host.clientWidth, x(c.b)), w = $('.hy-win', host), q = $('.hy-now', host);
      w.style.left = `${n1(a)}px`; w.style.width = `${n1(Math.max(6, b - a))}px`;
      q.style.left = `${n1(x(Math.min(now(), end())))}px`; q.classList.toggle('on', S.y != null);
    };
    let d = null;
    host.addEventListener('pointerdown', e => {
      const px = e.clientX - host.getBoundingClientRect().left, t = e.target;
      o.onUser();
      if (!t.closest('.hy-win')) { const s = c.b - c.a, m = N.d.y0 + years(px); c.view(m - s / 2, m + s / 2); }
      d = {px, a: c.a, b: c.b, k: t.matches('.l') ? 'l' : t.matches('.r') ? 'r' : 'm'};
      host.setPointerCapture(e.pointerId);
    });
    host.addEventListener('pointermove', e => {
      if (!d) return;
      const dy = years(e.clientX - host.getBoundingClientRect().left - d.px);
      if (d.k === 'l') c.view(Math.min(d.a + dy, d.b - 0.5), d.b); else if (d.k === 'r') c.view(d.a, Math.max(d.b + dy, d.a + 0.5)); else c.view(d.a + dy, d.b + dy);
    });
    ['pointerup', 'pointercancel'].forEach(k => host.addEventListener(k, () => { d = null; }));
    host.addEventListener('wheel', e => { e.preventDefault(); o.onUser(); const m = (c.a + c.b) / 2, s = (c.b - c.a) * Math.exp(e.deltaY * 0.0016); c.view(m - s / 2, m + s / 2); }, {passive: false});
    n.draw(); watch(host, n);
    return n;
  }

  // ------------------------------------------------------------------ the galaxy at any date: zoom, move, fly
  // cells and gaps as path data, once per story
  let shape = null;
  function shapes() {
    if (shape && shape.d === N.d) return shape;
    const st = N.d.stars, ids = Object.keys(st), cell = {}, pts = p => 'M' + p.map(q => q.join(' ')).join('L') + 'Z';
    ids.forEach(i => { if (st[i][3]) cell[i] = pts(st[i][3]); });
    const gaps = N.d.gaps.map(t => [pts(t.map(i => [st[i][1], st[i][2]])), t]);
    const X = ids.map(i => st[i][1]), Z = ids.map(i => st[i][2]);
    shape = {d: N.d, ids, cell, gaps, home: ids.length ? [Math.min(...X) - 12, Math.min(...Z) - 12, Math.max(...X) + 12, Math.max(...Z) + 12] : [-100, -100, 100, 100], names: new Map()};
    return shape;
  }
  /* o: flags (no names) · quiet (no wars, events or buttons) · onPick(id) · onWar(i) · onUser() · onView(m) */
  function Galaxy(host, o) {
    const g = shapes(), st = N.d.stars, HOME = g.home, m = {host, s: 1, x: 0, z: 0, to: null, kept: null, box: HOME, pad: 0, home: HOME, hiS: null, t: 0, y: null};
    host.classList.add('hy-map'); host.tabIndex = 0; host.setAttribute('role', 'img'); host.setAttribute('aria-label', 'The galaxy’s borders at the date shown');
    host.innerHTML = `<svg><g class="hy-t"></g><g class="hy-nu"></g><path class="hy-st"/><g class="hy-hl"></g><g class="hy-wl"></g><g class="hy-sn"></g><g class="hy-nm"></g><g class="hy-ex"></g></svg>
      ${o.quiet ? '' : '<div class="hy-zb"><button data-z="in" title="Zoom in">+</button><button data-z="out" title="Zoom out">−</button><button data-z="home" title="The whole galaxy">⌂</button></div>'}`;
    const sv = $('svg', host), layer = k => $('.hy-' + k, host);
    let own = {}, by = {}, last = {}, tagKey = '', nameKey = '';
    const seenStars = g.ids.filter(N.knownSystem);
    layer('st').setAttribute('d', seenStars.map(i => `M${st[i][1]} ${st[i][2]}h.01`).join(''));

    // where to look for a box to fill what is free of the caption, beside or below it, whichever shows it larger
    const fit = (b, pad) => {
      const w = host.clientWidth || 1, h = host.clientHeight || 1, X = (b[0] + b[2]) / 2, Z = (b[1] + b[3]) / 2;
      const size = (W, V) => Math.max((b[2] - b[0] + pad) / W, (b[3] - b[1] + pad) / V, 0.1), whole = {x: X, z: Z, s: size(w, h)}, c = m.over && m.over();
      if (!c) return whole;
      const r = host.getBoundingClientRect(), l = c.right - r.left + 10, q = r.right - c.left + 10, d = c.bottom - r.top + 10;
      if (c.left > r.right || c.right < r.left || c.top > r.bottom || c.bottom < r.top) return whole;
      return [[l, 0, w - l, h], [0, 0, w - q, h], [0, d, w, h - d]].filter(a => a[2] > 70 && a[3] > 70)
        .map(a => { const s = size(a[2], a[3]); return {x: X - (a[0] + a[2] / 2 - w / 2) * s, z: Z - (a[1] + a[3] / 2 - h / 2) * s, s}; }).sort((a, b2) => a.s - b2.s)[0] || whole;
    };
    m.view = () => {
      const w = host.clientWidth, h = host.clientHeight;
      if (!w) return;
      sv.setAttribute('viewBox', `${n1(m.x - w * m.s / 2)} ${n1(m.z - h * m.s / 2)} ${(w * m.s).toFixed(2)} ${(h * m.s).toFixed(2)}`);
      $$('.hy-nm>*,.hy-ex>*,.hy-wm,.hy-sn>*', host).forEach(q => q.setAttribute('transform', `translate(${q.dataset.x} ${q.dataset.y}) scale(${m.s.toFixed(4)})`));
      empires(); systems();
      if (o.onView) o.onView(m);
    };
    function roll() {
      if (m.run) return;
      m.run = true;
      let t = performance.now();
      const step = n => {
        if (!m.to || !host.isConnected) { m.run = false; return; }
        const u = 1 - Math.exp(-(n - t) / (m.ms / 4));
        t = n;
        m.x += (m.to.x - m.x) * u; m.z += (m.to.z - m.z) * u; m.s *= (m.to.s / m.s) ** u;
        if (Math.abs(m.to.s / m.s - 1) < 0.002 && Math.hypot(m.to.x - m.x, m.to.z - m.z) < m.s) { Object.assign(m, m.to); m.to = null; }
        m.view();
        requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }
    m.go = (b, pad, ms) => {
      const q = fit(b, pad || 0);
      m.kept = null;
      if (!ms || still() || !host.clientWidth) { Object.assign(m, q); m.to = null; return m.view(); }
      m.to = q; m.ms = ms; roll();
    };
    m.fly = (b, pad, ms) => { m.box = b; m.pad = pad || 0; m.go(b, pad, ms == null ? 700 : ms); };
    m.freeze = () => { m.kept = m.to; m.to = null; };
    m.thaw = () => { if (m.kept) { m.to = m.kept; m.kept = null; roll(); } };
    // a panel that changes size: a flight goes on to the new fit, a view set by hand stays
    m.sized = () => {
      if (!m.box) return m.view();
      const q = m.kept ? 'kept' : m.to ? 'to' : '';
      if (!q) return m.go(m.box, m.pad);
      m[q] = fit(m.box, m.pad); m.view();
    };
    m.boxOf = ids => {
      const l = seenStars.filter(i => ids.includes(own[i]));
      if (!l.length) return null;
      const X = l.map(i => st[i][1]).sort((a, b) => a - b), Z = l.map(i => st[i][2]).sort((a, b) => a - b), at = (v, u) => v[Math.floor((v.length - 1) * u)];
      return [at(X, 0.02) - 14, at(Z, 0.02) - 14, at(X, 0.98) + 14, at(Z, 0.98) + 14];
    };
    // the system closest to the middle of an empire: its name stands there, and wars run between them
    const anchor = id => {
      const l = by[id];
      if (!l) return null;
      const x = l.reduce((a, i) => a + st[i][1], 0) / l.length, z = l.reduce((a, i) => a + st[i][2], 0) / l.length;
      return l.reduce((a, i) => ((st[i][1] - x) ** 2 + (st[i][2] - z) ** 2 < (st[a][1] - x) ** 2 + (st[a][2] - z) ** 2 ? i : a), l[0]);
    };

    // empire names, the biggest first, none on another; on a small map their flags
    const tags = new Map();
    let boxes = [];
    function empires() {
      const key = `${m.t}|${N.mode()}|${m.s.toFixed(2)}|${n1(m.x)}|${n1(m.z)}|${m.hiS ? [...m.hiS].join() : ''}|${host.clientWidth}`;
      if (key === tagKey) return;
      tagKey = key; boxes = [];
      const shade = m.shade ? m.shade() : [], under = (px, pz, W) => shade.find(r => px + W / 2 > r[0] && px - W / 2 < r[2] && pz + 9 > r[1] && pz - 9 < r[3]);
      const w = host.clientWidth * m.s / 2, h = host.clientHeight * m.s / 2, on = new Set(), small = (o.flags && m.s > 0.75) || host.clientWidth < 330;
      Object.keys(by).filter(N.known).map(e => ({e, n: by[e].length, at: st[anchors[e]]}))
        .sort((a, b) => (m.hiS ? m.hiS.has(b.e) - m.hiS.has(a.e) : 0) || (b.e === N.d.me) - (a.e === N.d.me) || b.n - a.n).forEach(q => {
          let [, x, z] = q.at, px = (x - m.x) / m.s;
          const W = small ? 20 : N.name(q.e).length * 6 + 22, pz = (z - m.z) / m.s, flag = N.hasFlag(q.e);
          if (Math.abs(x - m.x) > w || Math.abs(z - m.z) > h || (small && !flag)) return;
          // clear of the year, the switch and the buttons: who it is about moves beside them, others stay away
          const r = under(px, pz, W);
          if (r) {
            if (!m.hiS || !m.hiS.has(q.e)) return;
            px = r[0] < 0 ? r[2] + W / 2 + 4 : r[0] - W / 2 - 4;
            x = m.x + px * m.s;
          }
          if (boxes.some(b => Math.abs(b[0] - px) < (b[2] + W) / 2 + 2 && Math.abs(b[1] - pz) < 19)) return;
          boxes.push([px, pz, W]);
          const id = q.e + (small ? 's' : '');
          let t = tags.get(id);
          if (!t) {
            t = document.createElementNS(NS, 'g'); t.dataset.e = q.e;
            t.innerHTML = small ? `<image href="${N.flagSrc(q.e)}" x="-9" y="-9" width="18" height="18"/>`
              : `${flag ? `<image href="${N.flagSrc(q.e)}" x="${n1(-W / 2)}" y="-8" width="16" height="16"/>` : ''}<text x="${n1(-W / 2 + (flag ? 20 : 0))}" y="4">${esc(N.name(q.e))}</text>`;
            tags.set(id, t); layer('nm').appendChild(t);
          }
          t.dataset.x = x; t.dataset.y = z;
          t.setAttribute('class', m.hiS && !m.hiS.has(q.e) ? 'pale' : '');
          t.setAttribute('transform', `translate(${x} ${z}) scale(${m.s.toFixed(4)})`);
          on.add(id);
        });
      tags.forEach((t, k) => { if (!on.has(k)) { t.remove(); tags.delete(k); } });
    }

    /* System names, when the Map page's switch says so. Which ones fit is worked out for the whole galaxy at each half
       step of zoom, so none jumps while the map moves; names clear of the empires' are drawn. */
    const NAMES_FROM = 0.8;
    m.named = () => !o.quiet && MF.mapNames() && m.s < NAMES_FROM;
    function fitting(step) {
      if (g.names.has(step)) return g.names.get(step);
      const s = 2 ** (-step / 2), grid = new Map(), out = [], tall = 14 * s;
      g.ids.map(i => ({i, n: st[i][0], x: st[i][1], z: st[i][2]})).sort((a, b) => a.n.length - b.n.length || a.x - b.x).forEach(q => {
        const half = (q.n.length * 5.7 + 6) * s / 2, a = Math.floor((q.x - half) / 40), b = Math.floor((q.x + half) / 40), c = Math.floor(q.z / 40);
        for (let u = a - 1; u <= b + 1; u++) for (let v = c - 1; v <= c + 1; v++) if ((grid.get(`${u}|${v}`) || []).some(p => Math.abs(p.x - q.x) < p.half + half && Math.abs(p.z - q.z) < tall)) return;
        q.half = half;
        for (let u = a; u <= b; u++) { const k = `${u}|${c}`; if (!grid.has(k)) grid.set(k, []); grid.get(k).push(q); }
        out.push(q);
      });
      g.names.set(step, out);
      return out;
    }
    function systems() {
      const on = m.named(), step = Math.floor(-2 * Math.log2(m.s)), key = on ? `${step}|${n1(m.x)}|${n1(m.z)}|${m.s.toFixed(3)}|${host.clientWidth}|${boxes.length}|${N.mode()}` : '';
      if (key === nameKey) return;
      nameKey = key;
      if (!on) { layer('sn').innerHTML = ''; return; }
      const w = host.clientWidth * m.s / 2, h = host.clientHeight * m.s / 2;
      layer('sn').innerHTML = fitting(step).filter(q => Math.abs(q.x - m.x) < w && Math.abs(q.z - m.z) < h && N.knownSystem(q.i))
        .filter(q => { const px = (q.x - m.x) / m.s, pz = (q.z - m.z) / m.s + 10, half = q.n.length * 2.9; return !(m.shade && m.shade().some(r => px + half > r[0] && px - half < r[2] && pz + 7 > r[1] && pz - 7 < r[3])) && !boxes.some(b => Math.abs(b[0] - px) < b[2] / 2 + half && Math.abs(b[1] - pz) < 16); })
        .map(q => `<text data-x="${q.x}" data-y="${q.z}" y="13" transform="translate(${q.x} ${q.z}) scale(${m.s.toFixed(4)})">${esc(q.n)}</text>`).join('');
    }
    m.names = () => { nameKey = '-'; systems(); };

    let anchors = {};
    m.set = (y, t0) => {
      const t = t0 == null ? N.saveAt(y) : t0, key = `${t}|${Math.round(y * 12)}|${N.mode()}`;
      if (m.key === key) return;
      const fresh = m.t !== t || m.key == null || m.mode !== N.mode();
      m.key = key; m.t = t; m.y = y; m.mode = N.mode();
      if (fresh) {
        own = N.owners(t); by = {};
        for (const s in own) if (N.d.E[own[s]] && g.cell[s]) (by[own[s]] = by[own[s]] || []).push(s);
        anchors = {};
        for (const e in by) anchors[e] = anchor(e);
        const T = layer('t'), keys = {};
        for (const e in by) {
          keys[e] = by[e].join();
          if (last[e] === keys[e]) continue;
          const d = by[e].map(i => g.cell[i]).join('') + g.gaps.filter(([, c]) => c.every(i => own[i] === e)).map(f => f[0]).join('');
          let q = $(`[data-e="${e}"]`, T);
          if (!q) {
            q = document.createElementNS(NS, 'g'); q.dataset.e = e; q.innerHTML = '<path class="hy-e1"/><path class="hy-e2"/>';
            q.setAttribute('style', `--ec:${N.known(e) ? `rgb(${N.d.E[e].color.join(',')})` : 'var(--ink4)'}`);
            if (e === N.d.me) T.appendChild(q); else T.insertBefore(q, T.firstChild);
          }
          q.children[0].setAttribute('d', d); q.children[1].setAttribute('d', d);
        }
        for (const e in last) if (!by[e]) { const q = $(`[data-e="${e}"]`, T); if (q) q.remove(); }
        last = keys; paintHi();
      }
      // what changed hands since the save before
      const Y = N.d.Y, turned = t > 0 && Y[t] - Y[t - 1] <= N.NEAR && y - Y[t] <= 1.5 ? N.owners(t - 1) : null;
      layer('nu').innerHTML = turned ? Object.keys(own).filter(i => own[i] !== turned[i] && g.cell[i] && N.known(own[i])).map(i => `<path d="${g.cell[i]}" style="--ec:rgb(${N.d.E[own[i]].color.join(',')})"/>`).join('') : '';
      if (!o.quiet) {
        layer('wl').innerHTML = N.wars().filter(w => w.a0 <= y && w.b0 >= y).map(w => {
          const a = st[anchors[w.a[0]]], b = st[anchors[w.d[0]]];
          if (!a || !b) return '';
          const x = (a[1] + b[1]) / 2, z = (a[2] + b[2]) / 2, d = `M${a[1]} ${a[2]}L${b[1]} ${b[2]}`;
          return `<g class="${N.mineIn(w) ? 'me' : ''}" data-w="${w.i}"><path class="c" d="${d}"/><path class="l" d="${d}"/><g class="hy-wm" data-x="${x}" data-y="${z}" transform="translate(${x} ${z}) scale(${m.s.toFixed(4)})"><circle r="11"/><path transform="translate(-7 -7) scale(.583)" d="${N.iconPath('war')}"/></g></g>`;
        }).join('');
        layer('ex').innerHTML = N.events().filter(e => e.k !== 'war' && e.k !== 'warend' && y - e.y >= 0 && y - e.y <= 2 && N.place(e)).slice(-12).map(e => {
          const [, x, z] = N.place(e);
          return `<g class="${N.bad(e) ? 'bad' : ''}" data-ev="${e.i}" data-x="${x}" data-y="${z}" transform="translate(${x} ${z}) scale(${m.s.toFixed(4)})"><circle r="11"/><path fill-rule="evenodd" transform="translate(-7 -7) scale(.583)" d="${N.markPath(e)}"/></g>`;
        }).join('');
      }
      tagKey = ''; empires(); m.names();
    };
    function paintHi() { $$('.hy-t>g', host).forEach(q => { const e = q.dataset.e; q.setAttribute('class', `${e === N.d.me ? 'me' : ''}${m.hiS ? m.hiS.has(e) ? ' hot' : ' pale' : ''}`); }); }
    m.hi = ids => { m.hiS = ids && ids.length ? new Set(ids) : null; paintHi(); tagKey = ''; empires(); };
    // a ring where the eye should go
    m.spot = p => { layer('hl').innerHTML = p ? `<circle cx="${p[1]}" cy="${p[2]}" r="17"/><circle class="b" cx="${p[1]}" cy="${p[2]}" r="17"/>` : ''; };

    const user = () => { m.to = m.kept = null; m.box = null; if (o.onUser) o.onUser(); };
    const zoom = (k, px, py, ms) => {
      user();
      const w = host.clientWidth, h = host.clientHeight, s = cl(m.s * k, 0.1, fit(HOME, 0).s * 1.6), X = m.x + (px - w / 2) * m.s, Z = m.z + (py - h / 2) * m.s, q = {s, x: X - (px - w / 2) * s, z: Z - (py - h / 2) * s};
      if (ms && !still()) { m.to = q; m.ms = ms; roll(); } else { Object.assign(m, q); m.view(); }
    };
    host.addEventListener('wheel', e => { e.preventDefault(); const r = host.getBoundingClientRect(); zoom(Math.exp(cl(e.deltaY, -240, 240) * 0.0016), e.clientX - r.left, e.clientY - r.top); }, {passive: false});
    const fingers = new Map();
    let d = null;
    host.addEventListener('pointerdown', e => {
      if (e.button || e.target.closest('button,a')) return;
      fingers.set(e.pointerId, [e.clientX, e.clientY]);
      if (fingers.size === 2) { const [p, q] = [...fingers.values()]; d = {pinch: Math.hypot(p[0] - q[0], p[1] - q[1]), s: m.s}; return; }
      d = {x: e.clientX, y: e.clientY, mx: m.x, mz: m.z, moved: false, t: e.target};
      host.setPointerCapture(e.pointerId);
    });
    host.addEventListener('pointermove', e => {
      const r = host.getBoundingClientRect();
      if (fingers.has(e.pointerId)) fingers.set(e.pointerId, [e.clientX, e.clientY]);
      if (d && d.pinch) { if (fingers.size < 2) return; const [p, q] = [...fingers.values()]; return zoom(d.s * d.pinch / Math.hypot(p[0] - q[0], p[1] - q[1]) / m.s, (p[0] + q[0]) / 2 - r.left, (p[1] + q[1]) / 2 - r.top); }
      if (d) {
        if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) < 4) return;
        if (!d.moved) { d.moved = true; user(); host.classList.add('drag'); untip(); }
        m.x = d.mx - (e.clientX - d.x) * m.s; m.z = d.mz - (e.clientY - d.y) * m.s;
        return m.view();
      }
      if (e.target.closest('[data-ev]')) return;
      if (e.target.closest('button,a,.hy-set')) return untip();
      const war = e.target.closest('.hy-wl [data-w]');
      if (war) { const w = N.war(+war.dataset.w); return tip(`<b>${N.icon('war')}<span>${esc(N.warName(w))}</span></b><p>${N.date(w.s)} to ${w.e ? N.date(w.e) : w.res === 'on' ? 'now' : 'an unknown date'}</p>`, e.clientX, e.clientY); }
      // the star under the pointer has its name here, whether names are on or not
      const X = m.x + (e.clientX - r.left - r.width / 2) * m.s, Z = m.z + (e.clientY - r.top - r.height / 2) * m.s;
      let star = null, best = (11 * m.s) ** 2;
      for (const i of seenStars) { const q = (st[i][1] - X) ** 2 + (st[i][2] - Z) ** 2; if (q < best) { best = q; star = i; } }
      const t = e.target.closest('[data-e]'), i = star ? own[star] : t && t.dataset.e;
      if (!star && !i) return untip();
      const head = star ? `<b><span>${esc(st[star][0])}</span></b>` : '';
      if (!i || !N.d.E[i]) return tip(`${head}<p>${i ? 'Held by nobody you can name' : 'Held by nobody'}</p>`, e.clientX, e.clientY);
      const pops = N.at('pops', i, y1(m)), power = N.at('power', i, y1(m));
      tip(`${head || `<b><i class="hy-chip" style="${tint(i)}"></i><span>${esc(N.plain(`{${i}}`))}</span></b>`}<p>${head ? `${esc(N.plain(`{${i}}`))} · ` : ''}${up(N.monthOf(N.d.Y[m.t]))}</p>${N.known(i) ? row('Systems', (by[i] || []).length) : ''}${pops != null ? row('Pops', N.f(pops)) : ''}${power != null ? row('Fleet power', N.f(power)) : ''}`, e.clientX, e.clientY);
    });
    const y1 = q => N.d.Y[q.t];
    const up2 = e => {
      fingers.delete(e.pointerId);
      const q = d;
      d = null; host.classList.remove('drag');
      if (!q || q.moved || q.pinch || e.type === 'pointercancel') return;
      const w = q.t.closest('.hy-wl [data-w]'), t = q.t.closest('[data-e]');
      if (w) return o.onWar && o.onWar(+w.dataset.w);
      if (q.t.closest('[data-ev]')) return;
      if (t && o.onPick) o.onPick(t.dataset.e);
    };
    host.addEventListener('pointerup', up2); host.addEventListener('pointercancel', up2); host.addEventListener('pointerleave', untip);
    host.addEventListener('dblclick', e => { if (e.target.closest('button,a')) return; const r = host.getBoundingClientRect(); zoom(0.5, e.clientX - r.left, e.clientY - r.top, 260); });
    host.addEventListener('click', e => { const b = e.target.closest('[data-z]'); if (!b) return; if (b.dataset.z === 'home') { user(); m.fly(HOME); } else zoom(b.dataset.z === 'in' ? 0.62 : 1.6, host.clientWidth / 2, host.clientHeight / 2, 240); });
    host.addEventListener('keydown', e => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const p = 60 * m.s, k = {ArrowLeft: [-p, 0], ArrowRight: [p, 0], ArrowUp: [0, -p], ArrowDown: [0, p]}[e.key], z = {'+': 0.75, '=': 0.75, '-': 1.33}[e.key];
      if (!k && !z && e.key !== 'Home') return;
      e.preventDefault(); e.stopPropagation();
      if (z) return zoom(z, host.clientWidth / 2, host.clientHeight / 2, 160);
      user();
      if (k) { m.x += k[0]; m.z += k[1]; m.view(); } else m.fly(HOME);
    });
    m.go(HOME, 0); watch(host, m);
    return m;
  }

  // ------------------------------------------------------------------ what playback stops for
  function scenes() {
    const key = `${N.mode()}|${S.pick}`;
    if (scenes.key === key && scenes.d === N.d) return scenes.l;
    const l = [], most = cl(Math.round((end() - N.d.y0) / 4.6), 8, 70);
    N.events().filter(e => e.lv === 1 && e.y > N.d.y0 + 0.3).map(e => ({e, w: N.weight(e) + (N.mine(e) ? 60 : 0) + (S.pick && e.who.includes(S.pick) ? 40 : 0)})).sort((a, b) => b.w - a.w).forEach(q => {
      if (l.length < most && !l.some(z => Math.abs(z.y - q.e.y) < 2.6)) l.push({y: q.e.y, e: q.e, who: q.e.who.filter(N.known), w: q.e.war == null ? null : N.war(q.e.war), at: N.place(q.e)});
    });
    l.sort((a, b) => a.y - b.y);
    Object.assign(scenes, {key, d: N.d, l});
    return l;
  }
  const sceneAt = y => scenes().find(q => y >= q.y - 0.15 && y < q.y + 1.5) || null;
  const fig = (v, end1) => (v === undefined ? 'no save' : v === 'hid' ? H.g('lock') : v === 'na' ? '–' : v == null ? (end1 ? 'gone' : '–') : N.f(v));
  const worse = (a, b) => (b === undefined || typeof b === 'string' ? 'nos' : b == null || (typeof a === 'number' && b < a) ? 'less' : '');
  function caption(q) {
    const e = q.e, [h, b] = N.headline(e), head = `${N.mark(e)}${up(N.date(e.d))}`;
    if (e.k === 'warend' && q.w && N.around(q.w).every(t => t >= 0)) {
      const i = q.who.includes(N.d.me) ? N.d.me : q.who[0];
      return `<div class="hy-ck">${head}<span class="stamp mini">${esc(N.result(q.w))}</span></div><div class="hy-chd">${esc(N.plain(h))}</div>
        <div class="hy-ba">${['power', 'systems', 'pops'].map(k => { const [u, v] = N.warFig(k, i, q.w); return (v == null && u == null) || u === 'hid' || v === 'hid' ? '' : `<span>${N.kname(k)}<i>${fig(u)}</i><u>▸</u><b class="${worse(u, v)}">${fig(v, 1)}</b></span>`; }).join('')}</div>`;
    }
    return `<div class="hy-ck">${head}${q.at ? ` · ${esc(up(q.at[0]))}` : ''}</div><div class="hy-chd">${esc(N.plain(h))}</div>${b ? `<div class="hy-cb">${esc(N.plain(b))}</div>` : ''}`;
  }

  // ------------------------------------------------------------------ play, its speed, and whether the camera follows
  const controls = () => `<div class="hy-ctl"><button class="hy-play" title="Play or pause (Space)"></button>
    <div class="seg mini hy-sp" role="group" aria-label="Speed" title="Slower and faster: , and .">${SPEEDS.map(v => `<button data-sp="${v}" class="${v === S.sp ? 'on' : ''}">${v === 0.25 ? '¼' : v === 0.5 ? '½' : v}×</button>`).join('')}</div>
    <button class="hy-cam${S.cam ? ' on' : ''}" data-cam aria-pressed="${S.cam}" title="While playing, zoom to where something is happening"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zM1 9V1h8v2.600H3.600V9zM15 1h8v8h-2.600V3.600H15zM1 15h2.600v5.400H9V23H1zM20.400 15H23v8h-8v-2.600h5.400z"/></svg>FOLLOW</button></div>`;
  /* On, held (paused: everything stays exactly as it is), or off. */
  function Clock(D) {
    const k = {on: false, held: false, moved: false, hand: false, last: 0, raf: 0, sc: null};
    let frozen = [];
    const button = () => $$('.hy-play', D.el).forEach(b => { b.innerHTML = k.on ? '<i class="ps"></i>PAUSE' : '<i class="pl"></i>PLAY'; b.classList.toggle('on', k.on); });
    const tick = t => {
      if (!k.on) return;
      if (!D.el.isConnected || !D.el.closest('.view.on')) return k.stop();
      const dt = Math.min(0.1, (t - k.last) / 1000 || 0), y = now(), sc = sceneAt(y);
      k.last = t;
      if (sc !== k.sc) { k.sc = sc; D.scene(sc); }
      // about two years a second, a third of that while something is happening
      S.y = Math.min(end(), y + dt * 1.9 * S.sp * (sc ? 0.34 : 1));
      D.sync('play', dt);
      if (S.y >= end()) { S.y = null; return k.stop(); }
      k.raf = requestAnimationFrame(tick);
    };
    const free = () => { k.held = false; frozen.forEach(a => { if (a.playState === 'paused') a.play(); }); frozen = []; };
    k.play = () => {
      if (now() >= end() - 0.3) S.y = N.d.y0;
      Object.assign(k, {on: true, hand: false, last: performance.now(), sc: undefined});
      D.chart.playing = true; D.chart.manual = false;
      button(); D.playing(true);
      k.raf = requestAnimationFrame(tick);
    };
    // what was moving stops where it is; the controls themselves stay alive
    k.pause = () => {
      if (!k.on) return;
      Object.assign(k, {on: false, held: true, moved: false});
      cancelAnimationFrame(k.raf); button();
      D.chart.still = true; D.map.freeze(); D.book.freeze();
      frozen = D.el.getAnimations({subtree: true}).filter(a => a.playState === 'running' && a.effect && a.effect.target && !a.effect.target.closest('button,.hy-ctl,.hy-rg'));
      frozen.forEach(a => a.pause());
    };
    const resume = () => {
      free();
      Object.assign(k, {on: true, last: performance.now()});
      // after looking around, the camera comes back
      if (k.moved) { k.sc = undefined; D.chart.manual = false; } else D.map.thaw();
      D.book.n = -1; button();
      k.raf = requestAnimationFrame(tick);
    };
    k.toggle = () => (k.on ? k.pause() : k.held ? resume() : k.play());
    k.stop = () => {
      if (!k.on && !k.held) return;
      free(); k.on = false; cancelAnimationFrame(k.raf);
      D.chart.playing = false; button(); D.scene(null);
      D.map.to = D.map.kept = null;
      D.sync('stop'); D.playing(false);
    };
    D.el.addEventListener('click', e => {
      if (e.target.closest('.hy-play')) k.toggle();
      const s = e.target.closest('[data-sp]');
      if (s) speed(+s.dataset.sp, D.el);
      if (e.target.closest('[data-cam]')) {
        S.cam = !S.cam; k.hand = false; keep();
        $$('[data-cam]', D.el).forEach(q => { q.classList.toggle('on', S.cam); q.classList.remove('off'); q.setAttribute('aria-pressed', S.cam); });
        if (!S.cam) D.scene(null); else if (k.on || k.held) D.scene(k.sc);
      }
    });
    button();
    return k;
  }
  const speed = (v, el) => { S.sp = v; keep(); $$('[data-sp]', el).forEach(b => b.classList.toggle('on', +b.dataset.sp === v)); };

  // ------------------------------------------------------------------ the story: chapters that keep their place
  const ROMAN = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI', 'XII', 'XIII', 'XIV', 'XV', 'XVI', 'XVII', 'XVIII', 'XIX', 'XX'];
  function Book(host) {
    const b = {host, n: -1, C: [], rec: []}, side = host.parentNode.querySelector('.hy-rec');
    let at = -1;
    host.classList.add('hy-bk1');
    b.load = () => {
      const id = S.pick || N.d.me;
      b.C = N.chapters(id);
      host.innerHTML = b.C.map((q, i) => {
        // the war the chapter is about: the one that ended in it, or the one its title names
        const w = N.wars().filter(z => N.sides(z).includes(id) && z.e && z.b0 > q.a + 0.1 && z.b0 <= q.z + 0.2).pop() || (q.foe ? N.wars().find(z => N.sides(z).includes(id) && N.sides(z).includes(q.foe) && z.a0 < q.z && z.b0 > q.a) : null);
        return `<section class="hy-c"><div class="hy-cn">${ROMAN[i] || i + 1}</div><small>${Math.floor(q.a)}${Math.floor(q.z) > Math.floor(q.a) ? ` TO ${Math.floor(q.z)}` : ''}</small><h3>${esc(q.title)}</h3>${q.p.map(p => `<p>${N.rich(p)}</p>`).join('')}
          ${q.far.length ? `<p class="hy-far"><b>ELSEWHERE</b>${q.far.map(e => `${N.rich(N.headline(e)[0])} (${e.d.slice(0, 4)})`).join('. ')}.</p>` : ''}
          ${w ? `<button class="hy-wbn" data-war="${w.i}">${N.icon('war')}<span>What this war cost</span><b>${w.s.slice(0, 4)}${w.e ? ` – ${w.e.slice(0, 4)}` : ''}</b></button>` : ''}</section>`;
      }).join('') + '<div class="hy-tail"></div>';
      // beside it, on the big panel: everything on record about that empire, date by date
      b.rec = N.events().filter(e => e.lv < 3 && e.who.includes(id));
      side.innerHTML = `<h4>ON RECORD<small>${b.rec.length}</small></h4><div class="hy-rl">${b.rec.map(e => `<button data-at="${n1(e.y * 100) / 100}" class="${N.bad(e) ? 'bad' : ''}" title="Go to this date">${N.mark(e)}<small>${esc(N.date(e.d))}</small><span>${esc(N.plain(N.headline(e)[0]))}</span></button>`).join('')}</div>`;
      b.n = at = -1; host.scrollTop = 0;
    };
    // the last thing that had happened by then
    const mark = (y, how) => {
      let n = -1;
      b.rec.forEach((e, i) => { if (e.y <= y + 0.02) n = i; });
      if (n === at) return;
      at = n;
      const l = side.querySelector('.hy-rl'), on = l.children[n];
      [...l.children].forEach((q, i) => { q.classList.toggle('on', i === n); q.classList.toggle('yet', i > n); });
      if (l.clientHeight) l.scrollTo({top: on ? on.offsetTop - l.clientHeight / 2 : 0, behavior: how});
    };
    const go = how => {
      const s = $$('.hy-c', host)[Math.max(0, b.n)], h = host.clientHeight;
      if (!s || !h) return;
      let top = s.offsetTop - 6;
      // the big panel shows all of it: it only moves when the chapter would be out of sight
      if (host.closest('.big')) { const over = s.offsetTop + s.offsetHeight + 8 - h; if (host.scrollTop <= top && host.scrollTop >= over) return; if (host.scrollTop < over) top = Math.min(top, over); }
      host.scrollTo({top, behavior: how});
    };
    b.set = (y, calm) => {
      const n = Math.max(0, b.C.findIndex((q, i) => y < q.z || i === b.C.length - 1));
      mark(y, calm || still() ? 'instant' : 'smooth');
      if (n === b.n) return;
      b.n = n;
      $$('.hy-c', host).forEach((s, i) => s.classList.toggle('on', i === n));
      go(calm || still() ? 'instant' : 'smooth');
    };
    b.freeze = () => [host, side.querySelector('.hy-rl')].forEach(q => q.scrollTo({top: q.scrollTop, behavior: 'instant'}));
    b.sized = () => { go('instant'); at = -1; mark(now(), 'instant'); };
    watch(host, b); document.fonts.ready.then(b.sized);
    b.load();
    return b;
  }
  function picker() {
    const E = N.d.E, id = S.pick || N.d.me, busy = i => N.events().filter(e => e.lv < 3 && e.who.includes(i)).length, count = {};
    const l = (others() ? N.regular() : [N.d.me]).slice();
    l.forEach(i => { count[i] = busy(i); });
    l.sort((a, b) => (b === N.d.me) - (a === N.d.me) || E[b].here - E[a].here || count[b] - count[a]);
    return `<div class="hy-who"><button class="hy-wb0" aria-haspopup="listbox" title="Whose story to read">${N.flag(id, 26)}<b>${esc(N.name(id))}</b><i>▾</i></button>
      <div class="hy-wls" role="listbox" hidden>${l.map(i => `<button role="option" data-pick="${i}" class="${i === id ? 'on' : ''}">${N.flag(i, 20)}<b>${esc(N.name(i))}</b><small>${E[i].x != null ? `${Math.floor(E[i].b || N.d.y0)} – ${Math.floor(E[i].x)}` : E[i].b != null ? `since ${Math.floor(E[i].b)}` : ''}</small></button>`).join('')}</div></div>`;
  }

  // ------------------------------------------------------------------ a war on the stage: who, how it ended, before and after
  function warSheet(host, w) {
    const side = (l, cls, t) => {
      const [m, ...with1] = l.filter((i, n) => !n || N.known(i)), c = N.known(m) ? N.d.E[m].color.join(',') : '122,110,99';
      return `<div class="hy-sd ${cls}" style="--ec:rgb(${c})">${N.flag(m, 58, 'big')}<div><small>${t}</small><b>${esc(N.plain(`{${m}}`))}</b>${with1.length ? `<p><i>WITH</i>${with1.map(i => `<span>${N.flag(i, 17)}${esc(N.name(i))}</span>`).join('')}</p>` : ''}</div></div>`;
    };
    const [t0, t1] = N.around(w), any = t0 >= 0 || t1 >= 0, last = w.res === 'on' ? 'NOW' : 'AFTER';
    const map = (t, cls, name) => `<figure><div class="${cls}"></div>${t < 0 ? '<p class="hy-nomap">No save from around then</p>' : ''}<figcaption>${name}</figcaption></figure>`;
    const ids = [w.a[0], w.d[0]], keys = ['power', 'systems', 'colonies', 'pops', 'econ'];
    const table = keys.map(k => {
      const V = ids.map(i => N.warFig(k, i, w)), most = Math.max(1, ...V.flat().filter(v => typeof v === 'number')), long = v => (typeof v === 'number' ? n1(v / most * 100) : 0);
      if (V.flat().every(v => v == null)) return '';
      return `<div class="r"><span class="n">${N.kname(k)}</span>${ids.map((i, n) => { const [a, b] = V[n]; if ([a, b].every(v => v === 'hid' || v === undefined)) return `<span class="hy-lock">${others() ? `${H.g('lock')}${N.need(k) ? `Needs intel ${N.need(k)}` : 'Not met'}` : `${H.g('hidden')}Hidden`}</span>`; return `<span class="c" style="${tint(i)}"><span class="f"><i>${fig(a)}</i><em class="${worse(a, b)}">${fig(b, 1)}</em></span><span class="z"><u style="width:${long(a)}%"></u><s style="width:${long(b)}%"></s></span></span>`; }).join('')}</div>`;
    }).join('');
    host.innerHTML = `<div class="hy-sh"><header class="hy-sth"><button class="hy-back" data-back title="Back to the race (Esc)">◂ BACK</button><h2>${esc(N.warName(w))}</h2>
        <span>${N.date(w.s)}${w.e ? ` to ${N.date(w.e)}` : w.res === 'on' ? ' to now' : ''}</span></header>
      <div class="hy-vs">${side(w.a, 'l', 'ATTACKER')}<div class="hy-vd"><span class="stamp">${esc(N.result(w))}</span><p>${esc(N.plain(N.warText(w)))}</p></div>${side(w.d, 'r', 'DEFENDER')}</div>
      ${any ? `<div class="hy-2m">${map(t0, 'm0', 'BEFORE')}${map(t1, 'm1', last)}</div>
      <div class="hy-tb"><div class="hd"><span></span>${ids.map(i => `<span class="w">${N.flag(i, 20)}<b>${esc(N.plain(`{${i}}`))}</b></span>`).join('')}</div>${table}<div class="ky"><u></u>before<s></s>${last.toLowerCase()}</div></div>`
    : `<p class="hy-nosv">There is no save from around this war, so there is no before and after to show.</p>`}</div>`;
    if (!any) return;
    // two maps that move as one
    let busy = false, both = [];
    both = [[t0, '.m0', w.a0], [t1, '.m1', w.b0]].filter(q => q[0] >= 0).map(([t, q, y]) => {
      const m = Galaxy($(q, host), {flags: true, quiet: true, onView: v => { if (busy || !both.length) return; busy = true; both.forEach(z => { if (z !== v) { Object.assign(z, {x: v.x, z: v.z, s: v.s, to: null, box: v.box}); z.view(); } }); busy = false; }});
      m.set(y, t); m.hi(N.sides(w).filter(N.known));
      return m;
    });
    const look = both[0].boxOf(ids) || both[0].home;
    both.forEach(m => m.fly(look, 20, 0));
  }

  // ------------------------------------------------------------------ the page
  let cur = null;
  const swapper = what => `<div class="ttr hy-sw"><button class="hy-swp" title="Show the ${what} on the big panel">◂ SWAP IN</button></div>`;
  function Page(el, was) {
    RO.disconnect();
    el.innerHTML = `<div class="hy-page">
      <section class="box hy-p" data-p="chart"><div class="hy-k1"></div>${swapper('chart')}</section>
      <section class="box hy-p" data-p="map"><div class="hy-k2"></div><div class="hy-yr"></div><div class="hy-from"></div><div class="hy-set"></div>${swapper('map')}</section>
      <section class="box hy-p" data-p="book">${picker()}<div class="hy-k3"></div><aside class="hy-rec"></aside>${swapper('story')}</section>
      <section class="box hy-p" data-p="war" hidden><div class="hy-k4"></div>${swapper('war')}</section>
      <div class="hy-cap" aria-live="polite"></div>
      <section class="box hy-bar">${controls()}<div class="hy-k5"></div><div class="seg mini hy-rg" role="group" aria-label="Years shown">${[['10', '10Y'], ['25', '25Y'], ['50', '50Y'], ['all', 'ALL']].map(r => `<button data-rg="${r[0]}">${r[1]}</button>`).join('')}</div></section></div>`;
    const root = el.firstChild, D = {el: root, war: null, sc: null}, cap = $('.hy-cap', root), parts = Object.fromEntries($$('.hy-p', root).map(p => [p.dataset.p, p]));
    let main = was ? was.big : 'chart', chosen = main, byItself = false, shownScene = null;
    S.war = null;

    // the big slot and two small ones; a war takes the map's place, as it brings two maps of its own
    const arrange = () => {
      let n = 1;
      for (const k in parts) {
        const on = D.war ? k !== 'map' : k !== 'war';
        parts[k].hidden = !on; parts[k].dataset.slot = k === main ? 0 : on ? n++ : ''; parts[k].classList.toggle('big', k === main);
      }
      root.dataset.main = main;
      requestAnimationFrame(() => { D.map.sized(); D.chart.sized(); });
    };
    const put = k => { if (main === k) return; main = k; arrange(); };
    const hand = () => {
      if (D.ck.held) D.ck.moved = true;
      if (D.ck.on && S.cam) { D.ck.hand = true; $$('[data-cam]', root).forEach(b => b.classList.add('off')); }
    };
    const focus = () => (D.sc && S.cam ? D.sc.who : D.war ? N.sides(D.war).filter(N.known) : S.pick && S.pick !== N.d.me ? [S.pick] : []);

    D.map = Galaxy($('.hy-k2', root), {onPick: i => D.pick(i), onWar: i => D.warOpen(i), onUser: hand, onView: () => D.names && D.names()});
    // what lies on the map, from its middle: measured again when the panel changes size
    let laid = [], laidKey = '';
    D.map.shade = () => {
      const h = $('.hy-k2', root), k = `${h.clientWidth}|${h.clientHeight}|${$('.hy-set', root).offsetWidth}`;
      if (k !== laidKey) {
        const b = h.getBoundingClientRect(), X = b.left + b.width / 2, Z = b.top + b.height / 2;
        laidKey = k;
        laid = $$('.hy-yr,.hy-set,.hy-k2 [data-z]', root).map(e => e.getBoundingClientRect()).filter(r => r.width).map(r => [r.left - X - 3, r.top - Z - 2, r.right - X + 3, r.bottom - Z + 2]);
      }
      return laid;
    };
    D.chart = Chart($('.hy-k1', root), {onDate: y => D.go(y), undo: q => { if (q.pick !== S.pick) D.pick(q.pick || N.d.me); D.go(q.y == null ? end() : q.y); }, onPick: i => D.pick(i), onWar: i => D.warOpen(i), onUser: hand, onView: () => D.strip && D.strip.move(), focus, note});
    D.strip = Strip($('.hy-k5', root), D.chart, {onUser: hand});
    D.book = Book($('.hy-k3', root));

    D.sync = (how, dt) => {
      const y = now(), c = D.chart;
      D.map.set(y); D.book.set(D.war ? (D.war.a0 + D.war.b0) / 2 : y, how === 'load');
      $('.hy-yr', root).textContent = Math.floor(y);
      // borders are only known at the saves: say which one these are from when it isn't close
      const s = N.d.Y[D.map.t], off = Math.abs(s - y) > 1, from1 = $('.hy-from', root), t = off ? `BORDERS FROM YOUR ${Math.floor(s)} SAVE` : '';
      if (from1.textContent !== t) from1.textContent = t;
      if (how === 'play' && S.cam && !D.ck.hand) {
        const W = D.sc ? 9 : 21, a = Math.max(N.d.y0, y - W * 0.82), b = Math.max(a + W * 0.5, y + W * 0.18), u = 1 - Math.exp(-dt * 2.6);
        c.a += (a - c.a) * u; c.b += (b - c.b) * u;
      }
      D.strip.move(); c.draw();
    };
    // something is happening: the camera goes there and the rest steps back
    D.scene = sc => {
      D.sc = sc;
      const on = !!sc && S.cam, key = sc ? sc.e.i : null, m = D.map;
      root.classList.toggle('hy-sc1', on);
      if (key !== shownScene) {
        shownScene = key; cap.classList.remove('in');
        if (sc) { cap.innerHTML = caption(sc); void cap.offsetWidth; cap.classList.add('in'); }
      }
      if (sc && D.ck.on) { byItself = true; put(sc.at || sc.w || sc.who.length ? 'map' : 'chart'); } else if (byItself && D.ck.on) put(chosen);
      D.chart.head = sc && main === 'chart' ? cap.offsetHeight + 30 : 0;
      m.over = on ? () => (cap.classList.contains('in') ? cap.getBoundingClientRect() : null) : null;
      if (on && !D.ck.hand) {
        // borders of the save closest to it: an empire born that day may not be on the map yet
        m.set(now()); m.hi(sc.who);
        let b = m.boxOf(sc.who.slice(0, 2));
        if (sc.at && sc.e.k !== 'war' && sc.e.k !== 'warend') { const [, x, z] = sc.at; b = b ? [Math.min(b[0], x - 70), Math.min(b[1], z - 70), Math.max(b[2], x + 70), Math.max(b[3], z + 70)] : [x - 110, z - 110, x + 110, z + 110]; }
        m.fly(b || m.home, b ? 26 : 0, 1100 / Math.min(3, S.sp)); m.spot(sc.at);
      } else {
        m.hi(D.war ? N.sides(D.war).filter(N.known) : S.pick && S.pick !== N.d.me ? [S.pick] : null); m.spot(null);
        if (D.ck.on && !D.ck.hand) m.fly(m.home, 0, 1500 / Math.min(3, S.sp));
      }
    };
    D.playing = on => { if (on && D.war) D.warShut(); if (!on && byItself) { byItself = false; put(chosen); } };
    D.go = y => { D.ck.stop(); S.y = y >= end() - 0.02 ? null : y; D.sync('go'); };
    D.pick = i => {
      if (!N.known(i) || !(N.regular().includes(i) || N.asleep().includes(i))) return;
      if (D.ck.held) D.ck.stop();
      const told = N.regular().includes(i), byKey = keys() && !!document.activeElement.closest('.hy-who');
      S.pick = i === N.d.me ? null : i;
      if (D.war) D.warShut(true);
      if (told) { D.book.load(); const t = document.createElement('template'); t.innerHTML = picker(); $('.hy-who', root).replaceWith(t.content.firstChild); D.book.set(now(), true); if (byKey) focus1($('.hy-wb0', root)); }
      const b = S.pick && D.map.boxOf([i]);
      D.map.hi(S.pick ? [i] : null); D.map.fly(b || D.map.home, b ? 90 : 0);
      D.strip.draw(); D.sync('pick');
    };
    D.warOpen = i => {
      const w = N.war(i);
      if (!w) return;
      D.ck.stop(); shut();
      D.war = w; S.war = i; byItself = false;
      const L = Math.max(3, (w.b0 - w.a0) * 0.55);
      D.chart.manual = false; D.chart.view(w.a0 - L, w.b0 + L, 600);
      S.y = w.b0 + 0.1 >= end() - 0.05 ? null : w.b0 + 0.1;
      main = 'war'; arrange();
      warSheet($('.hy-k4', root), w);
      // the story's own button for this war would open what is open
      $$('.hy-wbn', root).forEach(b => { b.hidden = +b.dataset.war === i; });
      D.sync('war');
    };
    D.warShut = quiet => {
      const byKey = keys() && $('.hy-k4', root).contains(document.activeElement);
      D.war = null; S.war = null; main = chosen = 'chart'; arrange();
      $$('.hy-wbn', root).forEach(b => { b.hidden = false; });
      $('.hy-k4', root).innerHTML = '';
      if (byKey) focus1($('.hy-p.big .hy-tag', root));
      if (quiet) return;
      D.map.hi(S.pick ? [S.pick] : null); D.map.fly(D.map.home, 0); D.chart.home(); D.sync('war');
    };

    // the Map page's switch, here too: one setting, said in words
    D.names = () => {
      const on = MF.mapNames(), far = on && !D.map.named(), key = `${on}|${far}`, box = $('.hy-set', root);
      if (box.dataset.k === key) return;
      const byKey = keys() && box.contains(document.activeElement);
      box.dataset.k = key;
      box.innerHTML = `<button class="g-nsw${on ? ' on' : ''}" data-names aria-pressed="${on}" title="The same switch as on the Map page: change it here and it changes there">System names<i aria-hidden="true"></i></button>
        <span>${on ? 'On' : 'Off'}, as on the <a href="#map">Map</a> page.${far ? ' Zoom in to read them.' : on ? '' : ' Point at a star for its name.'}</span>`;
      if (byKey) focus1($('[data-names]', box));
    };
    D.names();

    D.ck = Clock(D);
    wireOptions(root, () => { D.chart.manual = false; D.strip.draw(); D.sync('opts'); });
    root.addEventListener('click', e => {
      const q = s => e.target.closest(s), pick = q('[data-pick]'), war = q('[data-war]'), range = q('[data-rg]'), who = q('.hy-wb0'), swap = q('.hy-swp'), menu = $('.hy-wls:not([hidden])', root);
      if (menu && !who) menu.hidden = true;
      if (q('[data-names]')) { const on = !MF.mapNames(); MF.setMapNames(on); MF.toast(`System names ${on ? 'on' : 'off'}, here and on the Map page`, 'info'); return; }
      if (pick) return D.pick(pick.dataset.pick);
      if (war) return D.warOpen(+war.dataset.war);
      if (q('[data-back]')) return D.warShut();
      if (swap) { const p = swap.closest('.hy-p').dataset.p; byItself = false; if (p !== 'war') chosen = p; return put(p); }
      if (who) { const l = who.nextElementSibling; l.hidden = !l.hidden; if (!l.hidden && keys()) focus1($('.on', l)); return; }
      const when = q('[data-at]');
      if (when) return D.go(+when.dataset.at);
      if (range) {
        const v = range.dataset.rg;
        if (D.ck.held) D.ck.moved = true;
        $$('[data-rg]', root).forEach(b => b.classList.toggle('on', b === range));
        D.chart.manual = false;
        if (v === 'all') D.chart.all(); else D.chart.view(brim() - +v, brim(), 420);
      }
    });
    // what a rebuild must not lose: a new save arrives while you look around
    D.look = () => ({big: chosen, map: D.map.box ? null : {x: D.map.x, z: D.map.z, s: D.map.s}, top: $('.hy-k3', root).scrollTop, rec: $('.hy-rl', root).scrollTop});
    arrange(); D.sync('load');
    if (S.pick) { D.map.hi([S.pick]); const b = D.map.boxOf([S.pick]); if (b) D.map.fly(b, 90, 0); }
    if (was) requestAnimationFrame(() => {
      if (was.map) { Object.assign(D.map, was.map, {box: null, to: null}); D.map.view(); }
      $('.hy-k3', root).scrollTop = was.top; $('.hy-rl', root).scrollTop = was.rec;
    });
    return D;
  }

  // what a dotted line is, on the chart that has one
  const gapKey = () => `<button class="hy-gapk" aria-label="What dotted lines mean"><svg class="hy-dl" width="30" height="8" aria-hidden="true"><path d="M2 4H29"/></svg>Dotted: no saves in between<b>?</b></button>`;
  const gapTip = () => `<b><svg class="hy-dl" width="30" height="8" aria-hidden="true"><path d="M2 4H29"/></svg><span>Dotted lines</span></b>
    <p>There is no save from those years, because the game overwrites its old autosaves. The line only joins the saves on either side, and a figure there is an estimate, marked ≈.</p>
    ${N.d.recording ? '<p>Lines are solid where saves are at most three years apart. The app keeps the figures of every new save while it is open, so play with it running.</p>' : ''}
    <p class="s">Dashes on a solid line are something else: they tell apart empires of nearly the same colour.</p>`;
  const onKey = e => e.target.closest && e.target.closest('#v-history .hy-gapk');
  document.addEventListener('pointerover', e => { if (onKey(e)) tip(gapTip(), e.clientX, e.clientY, onKey(e)); });
  document.addEventListener('pointerout', e => { const t = onKey(e); if (t && !(e.relatedTarget && t.contains(e.relatedTarget))) untip(); });
  document.addEventListener('focusin', e => { const t = onKey(e); if (t && t.matches(':focus-visible')) { const r = t.getBoundingClientRect(); tip(gapTip(), r.left, r.bottom, t); } });
  document.addEventListener('focusout', e => { if (onKey(e)) untip(); });

  // what limits the chart right now, in one line under its tag
  let pulse = {waiting: 0};
  function note(c) { return limits() + (c && c.gap ? gapKey() : ''); }
  function limits() {
    const say = (icon, t) => `<span>${icon ? H.g(icon) : ''}<em>${t}</em></span>`;
    return (pulse.trouble ? say('warning', `New saves can’t be recorded: ${esc(pulse.trouble)}`) : '') + limit();
  }
  function limit() {
    const say = (icon, t, title) => `<span${title ? ` title="${esc(title)}"` : ''}>${icon ? H.g(icon) : ''}<em>${t}</em></span>`;
    if (pulse.waiting > 1) return say('', `Reading ${pulse.waiting} older saves of this campaign. The chart fills in as they are done.`);
    if (N.d.Y.length < 2) return say('', N.d.switched_off ? 'Recording is switched off (<b>[history] record</b> in the settings file), so there are no lines to draw.'
      : N.d.recording ? 'One save so far. The lines grow from here: every new save adds a point while this app is open.' : 'This save isn’t in one of your save folders, so it isn’t recorded. The story comes from its own log.');
    if (N.mode() === 'off') return say('hidden', 'Other empires are hidden <button data-cell="disp">Display</button>');
    if (N.mode() !== 'intel') return '';
    if (!N.d.own_intel) return say('intel', `Your saves keep your own empire’s intel. What ${esc(N.name(N.d.me))} knows is shown for today only.`);
    const all = N.regular().length - 1, seen = N.regular().filter(i => i !== N.d.me && N.series(S.k, i).length).length;
    return seen >= all ? '' : say('intel', `Your intel shows this for ${seen} of the ${all} empires you know${N.need(S.k) ? `: it needs ${N.need(S.k)}` : ''}`, 'Only the saves where your intel on them was high enough count. Systems and Colonies need the least.');
  }

  // ------------------------------------------------------------------ the view
  const view = {key: '', mode: '', side: '', pin: null, story: null, from: 0, built: 0, wait: 0, force: false};
  // whose story it is: the campaign's folder and the empire
  const sideOf = st => `${st.save.path.replace(/[^\\/]*$/, '')}|${st.viewing.country}`;
  const busy = () => !!cur && (cur.ck.on || cur.ck.held || !!cur.war || !!$('.hy-opt,.hy-wls:not([hidden]),.drag', cur.el));
  const keyNow = st => `${st.gen}|${pulse.at || 0}`;
  function render(el, st) {
    const key = keyNow(st), mode = N.mode();
    if (cur && view.key === key && view.mode === mode && cur.el.isConnected) { cur.names(); cur.map.names(); cur.chart.sized(); return; }
    const side = sideOf(st), first = !cur || !cur.el.isConnected || view.side !== side;
    // the next save of the same campaign waits until you are done playing or looking at a war; one you chose doesn't
    const pin = (MF.S.status && MF.S.status.pinned) || null;
    const soft = !first && view.mode === mode && view.pin === pin;
    if (soft && busy()) return;
    if (first && !$('.hy-load.err', el)) el.innerHTML = '<div class="hy-load"><span class="bz-k">RECEIVING</span><b>Reading the records</b><span class="marq" aria-hidden="true"></span></div>';
    Object.assign(view, {key, mode, side, pin});
    // until something better is on the page, the next poll tries again
    const later = () => { view.key = 'later'; };
    N.load(key).then(got => {
      if (view.key !== key || view.mode !== mode) return;
      if (soft && busy()) return later();
      // the save is new and the recorder hasn't read it yet: what is on the page stays until it has, or has given up
      if (!first && got.d.recording && !got.d.recorded && view.story.Y.length > 1 && !view.force) { view.wait = 4; return; }
      Object.assign(view, {wait: 0, force: false, built: performance.now()});
      const c = !first && cur.chart, last = view.story && view.story.y1, y = S.y;
      const same = c ? {a: c.a, b: c.b, end: c.b >= last - 0.01, all: c.b >= last - 0.01 && Math.abs(c.a - view.from) < 0.01, look: cur.look()} : null;
      if (cur) cur.ck.stop();
      N.use(got);
      if (first) { S.y = null; S.pick = null; }
      if (S.pick && !N.known(S.pick)) S.pick = null;
      view.story = N.d; colours(); untip();
      cur = Page(el, same && same.look); view.from = cur.chart.a;
      // a save that was added while you were looking leaves the view where it was
      if (same && !same.all) cur.chart.view(same.a, same.end ? N.d.wide : same.b);
      if (same && y != null) cur.go(y);
    }).catch(e => {
      if (view.key !== key) return;
      later();
      if (!first) return;
      cur = null;
      el.innerHTML = `<div class="hy-load err"><b>The history could not be read</b><span>${esc(e.message || e)}</span><span>Trying again</span></div>`;
    });
  }
  N.page = () => cur; N.state = S;
  MF.VIEWS.push(['history', 'HISTORY']);
  MF.views.history = {render};

  // a new recording redraws an open page, but not while it is playing or a war is open
  A.on('poll', p => {
    if (!p.history) return;
    const was1 = pulse;
    pulse = p.history;
    if (MF.S.view !== 'history' || !MF.S.st) return;
    if ((was1.waiting !== pulse.waiting || was1.trouble !== pulse.trouble) && cur) cur.chart.draw();
    // waiting for the recorder: after a while without it reading anything, the save tells its own story
    if (view.wait) { view.wait = pulse.waiting ? 4 : view.wait - 1; if (!view.wait) { view.force = true; view.key = 'later'; } }
    // while older saves are caught up on, not at every single one
    if (pulse.waiting > 1 && performance.now() - view.built < 8000) return;
    if (view.key && view.key !== keyNow(MF.S.st) && !busy()) MF.renderView('history', false);
  });
  MF.onMapNames = () => { if (cur && cur.el.isConnected) { cur.names(); cur.map.names(); } };

  document.addEventListener('keydown', e => {
    if (MF.S.view !== 'history' || !cur || !cur.el.isConnected || MF.S.overlay || e.ctrlKey || e.metaKey || e.altKey) return;
    const ctl = !!MF.ctl && MF.ctl.isOpen(), on = q => !!e.target.closest && !!e.target.closest(q);
    if (e.key === 'Escape') {
      const menu = $('.hy-wls:not([hidden])', cur.el), byKey = keys();
      if (shut(byKey)) { /* that was it */ } else if (menu) { menu.hidden = true; if (byKey) focus1($('.hy-wb0', cur.el)); } else if (cur.war && !ctl) cur.warShut(); else return;
      e.preventDefault(); e.stopImmediatePropagation();
      return;
    }
    if (ctl) return;
    // a button, a link or a box has its own use for Space; the two speed keys only give way to typing
    if (e.key === ' ' && !on('button,a,input,select,textarea,[role=button],[role=dialog]')) { e.preventDefault(); cur.ck.toggle(); }
    if ((e.key === ',' || e.key === '.') && !on('input:not([type=checkbox]),select,textarea')) speed(SPEEDS[cl(SPEEDS.indexOf(S.sp) + (e.key === '.' ? 1 : -1), 0, SPEEDS.length - 1)], cur.el);
  }, true);
})();
