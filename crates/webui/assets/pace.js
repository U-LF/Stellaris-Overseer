/* Research standing and the war chest.
 *   Research: how what your techs are worth compares with empires your size, where you place once the empire-size
 *   penalty on tech costs counts, and what holds research back. From the server's `pace`: every regular empire's tech
 *   worth (each tech at its base cost, a repeatable once per level: what the game sums for tech power), research a
 *   month per area, empire size and tech cost multiplier.
 *   Military: what a war costs month by month and how long each stockpile lasts. From the server's `war_chest`: fleet
 *   logistics now and with every warfleet in enemy space, what rebuilding the navy costs, what a claim costs.
 * Other empires count only as far as wire control shows them: "your intel only" compares research speed with empires
 * whose size (government intel 70) and research (economy intel 90) you can see, and never compares tech worth, which
 * the game doesn't show. The views call PACE.research(st) and PACE.warChest(st) while they build their HTML. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, esc = A.esc, H = MF.H;
  const num = (v, d) => A.num(v, d == null ? 0 : d);
  const sgn = v => (v > 0 ? '+' : v < 0 ? '−' : '±') + num(Math.abs(v));
  const ym = m => TT.timeText(m);
  const ord = n => n + (n % 100 >= 11 && n % 100 <= 13 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] || 'th');
  const ico = (k, cls) => H.res(k, cls == null ? 'ico s' : cls || 'ico');
  const median = a => { const s = [...a].sort((x, y) => x - y), n = s.length; return n ? (n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2) : null; };
  const mode = () => (MF.pref ? MF.pref('intel') : 'all');
  const AN = {physics: 'Physics', society: 'Society', engineering: 'Engineering'};
  // the intel that shows an empire's size (government level 3) and its research (economy level 3)
  const SEE_SIZE = 70, SEE_RESEARCH = 90;

  // ---------------------------------------------------------------- the hover card (the map's tooltip, on these pages)
  const TIP = new Map();
  let tipN = 0, tipOn = null;
  const tipAt = html => { const id = 'pc' + (++tipN); TIP.set(id, html); return ` data-pc-tip="${id}" tabindex="0"`; };
  const tipEl = document.createElement('div');
  tipEl.className = 'pc-tip';
  tipEl.setAttribute('role', 'tooltip');
  document.body.appendChild(tipEl);
  const hideTip = () => { tipOn = null; tipEl.classList.remove('on'); };
  const showTip = el => {
    const h = TIP.get(el.dataset.pcTip);
    if (!h) return hideTip();
    tipOn = el;
    tipEl.innerHTML = h;
    tipEl.classList.add('on');
    const r = el.getBoundingClientRect(), t = tipEl.getBoundingClientRect(), pad = 10;
    let y = r.bottom + 8;
    if (y + t.height > innerHeight - pad) y = Math.max(pad, r.top - t.height - 8);
    tipEl.style.left = Math.round(Math.min(Math.max(pad, r.left), innerWidth - t.width - pad)) + 'px';
    tipEl.style.top = Math.round(y) + 'px';
  };
  document.addEventListener('mouseover', e => {
    const el = e.target.closest && e.target.closest('[data-pc-tip]');
    if (el) { if (el !== tipOn) showTip(el); } else if (tipOn) hideTip();
  });
  document.addEventListener('focusin', e => { const el = e.target.closest && e.target.closest('[data-pc-tip]'); if (el) showTip(el); });
  document.addEventListener('focusout', hideTip);
  addEventListener('scroll', hideTip, true);
  // a new page: forget the old cards (the views call this before building)
  const begin = () => { TIP.clear(); hideTip(); };
  const tq = (l, v, n, cls) => `<div class="tq${cls ? ' ' + cls : ''}"><span>${l}</span><em>${v}</em><small>${n || ''}</small></div>`;
  const tqh = t => `<div class="tqh">${t}</div>`;

  // ---------------------------------------------------------------- research: the numbers
  // where a value puts you among the empires you can see, and what an empire your size has: the straight line through
  // every other empire you can see the size of; past the biggest of them the line is a guess, so then the three closest
  function stand(mine, peers, val, meSize) {
    const L = peers.map(q => ({q, v: val(q)})).filter(x => x.v != null && isFinite(x.v));
    const n = L.length + 1, rank = 1 + L.filter(x => x.v > mine).length;
    const sorted = [...L].sort((a, b) => b.v - a.v);
    const sized = L.filter(x => x.q.size != null);
    let exp = null, inRange = false;
    if (sized.length >= 4) {
      const k = sized.length, sx = sized.reduce((s, x) => s + x.q.size, 0), sy = sized.reduce((s, x) => s + x.v, 0);
      const sxx = sized.reduce((s, x) => s + x.q.size * x.q.size, 0), sxy = sized.reduce((s, x) => s + x.q.size * x.v, 0);
      const den = k * sxx - sx * sx;
      inRange = den > 0 && meSize <= Math.max(...sized.map(x => x.q.size)) * 1.1;
      if (inRange) { const b = (k * sxy - sx * sy) / den; exp = (sy - b * sx) / k + b * meSize; }
    }
    if (exp == null && sized.length) exp = median([...sized].sort((u, w) => Math.abs(u.q.size - meSize) - Math.abs(w.q.size - meSize)).slice(0, 3).map(x => x.v));
    const diff = exp == null ? null : mine - exp;
    const sizeV = diff == null ? null : diff >= exp * 0.05 ? 'ahead' : diff <= -exp * 0.05 ? 'behind' : 'pace';
    return {mine, n, rank, lead: sorted[0] || null, med: L.length ? median(L.map(x => x.v)) : null, exp, diff, sizeV, inRange};
  }
  function cardMap(st) {
    const m = new Map(), e = st.report.empires;
    if (!e) return m;
    for (const g of e.groups || []) for (const c of g.empires) m.set(c.id, c);
    return m;
  }
  function pace(st) {
    const pc = st.pace, rs = st.report.research, nx = st.next;
    const mine = pc && (pc.empires || []).find(r => r.you);
    if (!mine || !rs || !nx) return null;
    const md = mode(), cards = cardMap(st), all = md === 'all';
    const peers = [];
    if (md !== 'off') for (const r of pc.empires) {
      if (r.you) continue;
      const c = cards.get(r.id), iv = c && c.met ? c.intel || 0 : 0;
      if (!all && !(c && c.met)) continue;
      const out = Object.keys(r.output || {}).length ? r.output : null;
      peers.push({id: r.id, name: c ? c.name : 'Another empire', size: all || iv >= SEE_SIZE ? r.size : null,
        mult: all || iv >= SEE_SIZE ? r.cost_mult : null, value: all ? r.value : null, out: all || iv >= SEE_RESEARCH ? out : null});
    }
    const keys = nx.areas.map(a => a.area), res = {};
    keys.forEach(k => { res[k] = A.researchNet(st, k) || 0; });
    const research = keys.reduce((s, k) => s + res[k], 0);
    const me = {value: mine.value || {}, size: rs.empire_size != null ? rs.empire_size : mine.size, mult: rs.cost_mult || mine.cost_mult || 1, res, research};
    const sum = o => keys.reduce((s, k) => s + (o[k] || 0), 0);
    // a tech you'd research next: the median base cost of what is offered now
    const price = list => median(list.map(x => x.cost).filter(v => v != null && v > 0));
    const eff = (q, k) => (q.out && q.mult && q.out[k] != null ? q.out[k] / q.mult : null);
    const area = {};
    keys.forEach(k => {
      const a = nx.areas.find(x => x.area === k);
      area[k] = {
        s: stand(me.value[k] || 0, peers, q => (q.value ? q.value[k] : null), me.size),
        r: stand(res[k], peers, q => (q.out ? q.out[k] : null), me.size),
        e: stand(res[k] / me.mult, peers, q => eff(q, k), me.size),
        price: price(a.options || []), raw: res[k], title: AN[k] || a.name
      };
    });
    const total = {
      s: stand(sum(me.value), peers, q => (q.value ? sum(q.value) : null), me.size),
      r: stand(research, peers, q => (q.out ? sum(q.out) : null), me.size),
      e: stand(research / me.mult, peers, q => (q.out && q.mult ? sum(q.out) / q.mult : null), me.size),
      price: price(nx.areas.flatMap(a => a.options || [])), raw: research, title: 'All research'
    };
    const p = {md, me, peers, keys, area, total, base: pc.size_base, penalty: pc.size_penalty};
    p.causes = causes(st, p);
    return p;
  }
  // what is holding research back, each worked out from the save
  function causes(st, p) {
    const out = [], rs = st.report.research, ec = st.report.economy || {}, me = p.me;
    const extra = (me.mult - 1) * 100;
    if (extra >= 20 && p.base != null) out.push({lv: extra >= 80 ? 'bad' : 'warn', k: 'sprawl', big: `+${num(extra)}%`, lbl: 'Tech cost from empire size', short: `size ${num(me.size)}`,
      why: `Empire size ${num(me.size)}: every point above ${num(p.base)} adds ${(p.penalty * 100).toFixed(1)}% to every tech's cost. Fewer systems, districts or colonies lowers it.`});
    let fill = 0, open = 0;
    for (const pl of st.report.planets || []) for (const j of pl.jobs || []) {
      if (!/(physicist|biologist|engineer)$/.test(j.job.key)) continue;
      fill += j.filled || 0; open += Math.max(0, (j.available || 0) - (j.filled || 0));
    }
    if (fill + open > 0 && open / (fill + open) >= 0.03) out.push({lv: open / (fill + open) >= 0.1 ? 'bad' : 'warn', k: 'jobs', big: `${num(100 * fill / (fill + open))}%`,
      lbl: 'Research jobs filled', short: `${num(open)} positions empty`, act: 'colonies',
      why: `${num(open)} of the ${num(fill + open)} researcher positions on your colonies stand empty: there aren't enough workers for them. Each empty position is research you have the building for but don't get.`});
    const cg = (ec.resources || []).find(r => r.key === 'consumer_goods');
    const cgNet = cg ? cg.net + (cg.gathers || 0) : 0;
    if (cgNet < 0) {
      const mo = cg.stockpile / -cgNet;
      if (mo < 240) out.push({lv: mo < 60 ? 'bad' : 'warn', k: 'cg', big: ym(mo), lbl: 'Until consumer goods run out', short: `${num(cgNet, 1)} a month`, act: 'res:consumer_goods',
        why: `Consumer goods ${num(cgNet, 1)} a month with ${num(cg.stockpile)} stored. Once they run out, research jobs produce a third less at once, and up to three quarters less while the shortage lasts.`});
    }
    for (const [name, a, v] of rs.speed_sources || []) if (v < 0) out.push({lv: 'warn', k: 'neg', big: `${Math.round(v * 100)}%`, lbl: String(name), short: a === 'all' ? 'all research' : `${a} research`,
      why: `${name} slows ${a === 'all' ? 'all research' : a + ' research'} by ${Math.round(-v * 100)}%.`});
    for (const a of rs.areas || []) {
      const c = a.current;
      if (c && c.months_left > 60) out.push({lv: 'warn', k: 'slow', big: ym(c.months_left), lbl: c.tech.name, short: `${a.area.name} · one tech`, act: 'tech:' + c.tech.key,
        why: `This one tech takes over 5 years at your ${a.area.name.toLowerCase()} output.`});
    }
    return out;
  }

  // ---------------------------------------------------------------- research: what you see
  const VW = {ahead: ['AHEAD', 'ink'], pace: ['ON PACE', 'ink'], behind: ['BEHIND', 'red']};
  const mini = v => (v ? `<span class="stamp mini ${VW[v][1]} pc-v">${VW[v][0]}</span>` : '');
  // "About 6 techs ahead of empires your size": how far your tech worth is from the usual, in techs you'd research next
  function aheadText(o) {
    const s = o.s;
    if (s.diff == null) return null;
    if (s.sizeV === 'pace' || !o.price) return {cls: '', t: 'Level with empires your size'};
    const n = Math.max(1, Math.round(Math.abs(s.diff) / o.price));
    return {cls: s.diff > 0 ? 'up' : 'dn', t: `About ${num(n)} tech${n === 1 ? '' : 's'} ${s.diff > 0 ? 'ahead of' : 'behind'} empires your size`};
  }
  // the card on the rank, the two lines and the stamp: where you stand, then what size does to your research
  function rTip(p, o) {
    const s = o.s, m = p.me.mult, e = o.e, r = o.r;
    let h = `<b>${esc(o.title)}${mini(s.sizeV)}</b>`;
    if (p.md === 'off') return h + '<p>Other empires are hidden in wire control, so there is no one to compare with.</p>';
    if (s.n > 1) {
      h += tqh('What your techs are worth') + tq('You', num(s.mine), `${ord(s.rank)} of ${s.n}`, 'me')
        + (s.exp != null ? tq('Usual for your size', num(s.exp), s.inRange ? 'what empires your size have' : 'what the 3 nearest your size have') : '')
        + (s.lead ? tq('Most', num(s.lead.v), esc(s.lead.q.name)) : '');
      const a = aheadText(o);
      if (a) h += `<p class="${s.sizeV}">${a.t}.</p>`;
      h += `<p class="s">Each tech counts at its base cost and each repeatable level again, so a few rare, pricey techs can be worth more than many cheap ones.${o.price ? ` A tech you could research next costs about ${num(o.price)}.` : ''}</p>`;
    } else if (p.md === 'intel') {
      h += '<p class="s">Your intel shows how many techs other empires have, not what they are worth, so techs aren\'t compared here.</p>';
    }
    h += tqh('Research a month') + tq('You make', num(o.raw), r.n > 1 ? `${ord(r.rank)} of ${r.n}` : '', 'me');
    if (e.n > 1 && m > 1) h += tq('With size penalty', ord(e.rank), `fastest of ${e.n}`, 'me');
    const best = e.lead && e.lead.v > o.raw / m ? e.lead : null;
    if (best) h += tq('To be fastest', num(best.v * m), `+${num(best.v * m - o.raw)} a month`);
    else if (e.n > 1) h += tq('To be fastest', '✓', 'you already are');
    if (m > 1) h += tq('To make up for size', num(o.raw * m), `+${num(o.raw * (m - 1))} a month`);
    if (p.md === 'intel') h += `<p class="s">Your intel shows the size and research of ${e.n - 1} of the ${p.peers.length} empires you've met.</p>`;
    return h;
  }
  // a research column's head: your rank by tech worth and the for-your-size stamp
  function head(p, k) {
    const o = p.area[k], s = o.s;
    if (!o || s.n < 2) return '';
    const t = tipAt(rTip(p, o));
    return `<div class="ro m pc-tc pc-hov"${t}><b>${ord(s.rank)}<small>of ${s.n}</small></b><span>${esc(o.title)} rank</span></div>${s.sizeV ? `<span class="pc-hov pc-vw"${t}>${mini(s.sizeV)}</span>` : ''}`;
  }
  // under the head: your techs against empires your size, and your place once the size penalty counts
  function lines(p, k) {
    const o = p.area[k], e = o.e, L = [], a = aheadText(o);
    if (a) L.push(`<span class="pc-cl ${a.cls}">${a.t}</span>`);
    if (e.n > 1 && p.me.mult > 1) L.push(`<span class="pc-cl">With your size penalty: <b>${ord(e.rank)}</b> fastest of ${e.n}</span>`);
    return L.length ? `<div class="pc-cls pc-hov"${tipAt(rTip(p, o))}>${L.join('')}</div>` : '';
  }
  // in Progress, once for the whole empire: what size does to tech costs and what it would take to beat it
  function sizeBox(p) {
    const m = p.me.mult, raw = p.me.research, e = p.total.e, rr = p.total.r;
    if (m <= 1) return '';
    const best = e.lead && e.lead.v > raw / m ? e.lead : null;
    const top = Math.max(raw * m, best ? best.v * m : 0, 1), t = tipAt(rTip(p, p.total));
    const row = (nm, v, hint, cls) => `<div class="row ${cls || ''}"${t}><span class="nm">${nm}</span>${H.bar(v / top, cls === 'me' ? '' : 'pc-lo')}<span class="v">${num(v)}</span><span class="pc-ld">${hint}</span></div>`;
    return `<div class="sub">YOUR EMPIRE SIZE<span class="r">TECHS COST ${m.toFixed(1)}×</span></div>
      <div class="bars pc-lad">${row('You make', raw, 'A MONTH', 'me')}${best ? row('To be fastest', best.v * m, '+' + num(best.v * m - raw)) : ''}${row('To make up for size', raw * m, '+' + num(raw * (m - 1)))}</div>
      ${e.n > 1 ? `<p class="pc-ladn">With your size penalty you research <b>${ord(e.rank)} fastest</b> of ${e.n}${rr.n > 1 && rr.rank < e.rank ? `. Without it you'd be ${ord(rr.rank)}` : ''}.</p>` : ''}`;
  }
  const CI = {sprawl: () => H.g('empire'), jobs: () => H.g('players'), cg: () => ico('consumer_goods', ''), neg: () => H.g('look'), slow: () => H.g('time')};
  // what holds research back, as rows (the size row is left out when the size box shows)
  function why(p, skipSize) {
    const c = p.causes.filter(x => !(skipSize && x.k === 'sprawl'));
    return `<div class="sub">HOLDING RESEARCH BACK<span class="r">${c.length}</span></div>${c.length
      ? `<div class="tl pc-why">${c.map(x => `<div class="row ${x.lv}"${x.act ? ` data-act="${esc(x.act)}" role="button"` : ''}${tipAt(`<b>${esc(x.lbl)}</b><p>${esc(x.why)}</p>`)}><span class="pc-wi">${CI[x.k] ? CI[x.k]() : ''}</span><span class="nm">${esc(x.lbl)}<small>${esc(x.short)}</small></span><span class="mt">${esc(x.big)}</span></div>`).join('')}</div>`
      : '<div class="empty">Nothing holding research back</div>'}`;
  }
  function note(p) {
    if (p.md === 'off') return '<div class="pc-note">Other empires are hidden in wire control, so there is no one to compare with.</div>';
    if (p.md !== 'intel') return '';
    const n = p.total.e.n - 1, met = p.peers.length;
    return `<div class="pc-note">Your intel only: ${n
      ? `research is compared with the ${n} of the ${met} empires you've met whose size and research your intel shows.`
      : `your intel doesn't show the size and research of any of the ${met} empire${met === 1 ? '' : 's'} you've met (that takes intel ${SEE_SIZE} and ${SEE_RESEARCH}), so there is no one to compare with.`} Intel shows how many techs an empire has, not what they are worth, so techs aren't compared.</div>`;
  }
  // what the Research page places: call once per render
  function research(st) {
    begin();
    const p = pace(st);
    if (!p) return null;
    const box = sizeBox(p);
    return {
      head: k => (p.area[k] ? head(p, k) : ''),
      lines: k => (p.area[k] ? lines(p, k) : ''),
      // the "Techs researched" tile's attributes and stamp
      tile: () => ` class="ro pc-hov"${tipAt(rTip(p, p.total))}`,
      stamp: () => mini(p.total.s.sizeV),
      progress: () => note(p) + box + why(p, !!box)
    };
  }

  // ---------------------------------------------------------------- military: the numbers
  function war(st) {
    const wc = st.war_chest, ec = st.report.economy || {};
    if (!wc || !st.report.fleets) return null;
    const nomad = st.report.header.nomadic;
    // a nomad's waystations: about what they gather a month counts as income here, as if ships
    // brought all of it in
    const res = k => {
      const r = (ec.resources || []).find(r => r.key === k);
      return !r ? {stockpile: 0, net: 0} : r.gathers ? {...r, net: r.net + r.gathers} : r;
    };
    const pool = nomad && (ec.resources || []).some(r => r.key === 'operational_reserves');
    const trade = res('trade'), energy = res(pool ? 'operational_reserves' : 'energy'), alloys = res('alloys'), infl = res('influence'), cg = res('consumer_goods');
    const nowLog = wc.logistics_now || 0, warLog = wc.logistics_war || 0, tWar = trade.net + nowLog - warLog;
    const navy = (wc.navy_cost || {}).alloys || 0, rc = (wc.navy_cost || {}).rare_crystals || 0;
    const cl = wc.claim || {}, claim = cl.near || 0, claimWar = claim * (cl.war_mult || 1);
    const nvUsed = ec.naval_capacity_used || 0, nvMax = ec.naval_capacity_max || 0, free = nvMax - nvUsed;
    const sz = wc.naval_size || {}, cruiser = sz.cruiser || 20, corvette = sz.corvette || 5;
    const runway = (stock, net) => (net >= 0 ? null : stock / -net);
    const L = {};
    const tr = runway(trade.stockpile, tWar);
    L.log = {lv: tWar >= 0 ? 'ok' : tr > 60 ? 'tight' : 'short',
      why: `Ships pay trade for logistics by where they are: nothing docked at your upgraded starbases, half in your space, full rate away, double in enemy space. Your warfleets pay ${num(nowLog)} a month now and ${num(warLog)} with all of them in enemy space. If trade runs out, every pop works 25% less and empire size doubles, so techs and traditions cost far more.`};
    const er = runway(energy.stockpile, energy.net);
    L.en = {lv: energy.net >= 0 ? 'ok' : er > 60 ? 'tight' : 'short',
      why: pool ? `Your energy and minerals together. War doesn't raise their upkeep by itself: every ship you add does, and all ships do once you pass naval capacity. When the reserves run low, your ships fight a quarter worse; when they are critical, half as well, and research and alloys drop by three quarters.`
        : 'Energy upkeep doesn\'t rise because you are at war. It rises with every ship you add, and for all ships once you pass naval capacity. If energy runs out, your ships deal 20% less damage and move 20% slower, up to 80% while it lasts.'};
    const cover = navy ? alloys.stockpile / navy : null;
    L.al = {lv: alloys.net < 0 ? 'short' : cover == null ? 'ok' : cover >= 0.5 ? 'ok' : cover >= 0.25 ? 'tight' : 'short', cover,
      why: navy ? `Rebuilding every warship you have costs ${num(navy)} alloys${rc ? ` and ${num(rc)} rare crystals` : ''} (each design's sections and parts, with your ship cost discounts). You have ${num(alloys.stockpile)} stored and make ${sgn(alloys.net)} a month. If alloys run out, pops work less and ships and starbases cost more energy, and from the second stage your ships lose a third of their armor and fire rate.`
        : 'You have no warships to lose.'};
    // nomads can't claim systems, so influence isn't a cost of their wars
    const nNow = claim > 0 ? Math.floor(infl.stockpile / claim) : 0, nWar = claimWar > 0 ? Math.floor(infl.stockpile / claimWar) : 0;
    const srcs = (cl.sources || []).filter(x => x[1]);
    L.cl = {lv: nNow >= 2 ? 'ok' : nNow >= 1 ? 'tight' : 'short',
      why: `A claim on a system next to your border costs ${num(claim)} influence now${srcs.length ? ` (${srcs.map(x => `${x[0]} ${Math.round(x[1] * 100)}%`).join(', ')})` : ''} and ${num(claimWar)} while you are the attacker in a war. An upgraded starbase in it adds ${num(cl.starbase)}, each colony ${num(cl.colony)}, each further jump ${num(cl.jump)}. You make ${sgn(infl.net)} influence a month.`};
    if (nomad) delete L.cl;
    L.nv = {lv: free >= cruiser ? 'ok' : free >= corvette ? 'tight' : 'short',
      note: free >= cruiser ? `room for ${Math.floor(free / cruiser)} cruiser${Math.floor(free / cruiser) === 1 ? '' : 's'}` : free >= corvette ? 'no room for a cruiser' : 'full: new ships raise warship upkeep',
      why: `A corvette takes ${num(corvette)}, a cruiser ${num(cruiser)}. Replacing losses is fine; building past your capacity raises the upkeep of every warship you own.`};
    if (cg.net < 0) {
      const mo = cg.stockpile / -cg.net;
      L.hf = {lv: mo > 60 ? 'tight' : 'short', why: `Consumer goods ${num(cg.net, 1)} a month with ${num(cg.stockpile)} stored. Not a war cost, but a long war is a bad time for unhappy pops and slower research.`};
    }
    const verdict = [L.log, L.en, L.al].some(l => l.lv === 'short') ? 'no' : Object.values(L).some(l => l.lv !== 'ok') ? 'but' : 'yes';
    const you = st.report.empires && st.report.empires.you;
    const wars = (st.report.empires && st.report.empires.wars || []).filter(w => you && [...w.attackers, ...w.defenders].some(x => x.id === you.id));
    return {L, pool, verdict, nowLog, warLog, trade, energy, tWar, navy, alloys, infl, cg, claim, nNow, nWar, free, nvMax, nvUsed, wars};
  }

  // ---------------------------------------------------------------- military: the ledger at the top of the side column
  const WV = {yes: ['YOU CAN AFFORD A WAR', 'ink'], but: ['YES, WITH LIMITS', 'ink'], no: ['NOT RIGHT NOW', 'red']};
  const LV = {ok: 'READY', tight: 'TIGHT', short: 'SHORT'};
  const lvStamp = lv => `<span class="pc-lv ${lv}">${LV[lv]}</span>`;
  const SPAN = 120, xm = m => (100 * Math.min(m, SPAN) / SPAN).toFixed(2);
  // each resource: what it makes a month now and at war, what is stored, and how long it lasts at war
  function chest(w) {
    const rows = [
      {k: 'log', icon: 'trade', name: 'Trade', now: w.trade.net, war: w.tWar, stock: w.trade.stockpile, note: `your fleets cost ${num(w.nowLog)} now, ${num(w.warLog)} at war`},
      {k: 'en', icon: w.pool ? 'operational_reserves' : 'energy', name: w.pool ? 'Operational Reserves' : 'Energy', now: w.energy.net, war: w.energy.net, stock: w.energy.stockpile, note: w.pool ? 'war adds no upkeep to them' : 'war adds no energy upkeep'},
      {k: 'al', icon: 'alloys', name: 'Alloys', now: w.alloys.net, war: w.alloys.net, stock: w.alloys.stockpile,
        note: !w.navy ? 'no warships to lose' : w.L.al.cover < 1 ? `stored alloys rebuild ${Math.round(w.L.al.cover * 100)}% of your navy` : `stored alloys rebuild your navy ${w.L.al.cover.toFixed(1)} times`},
      {k: 'cl', icon: 'influence', name: 'Influence', now: w.infl.net, war: w.infl.net, stock: w.infl.stockpile, note: `pays for ${w.nNow} claim${w.nNow === 1 ? '' : 's'} now, ${w.nWar} in a war you start`}];
    if (!w.L.cl) rows.pop();
    if (w.L.hf) rows.push({k: 'hf', icon: 'consumer_goods', name: 'Consumer goods', now: w.cg.net, war: w.cg.net, stock: w.cg.stockpile, note: 'when they run out, happiness and research drop'});
    rows.forEach(r => { r.way = {log: w.trade, en: w.energy, al: w.alloys, cl: w.infl, hf: w.cg}[r.k].gathers; r.lv = w.L[r.k].lv; r.run = r.war >= 0 ? null : r.stock / -r.war; r.d = r.war - r.now; });
    return rows;
  }
  const lastTxt = r => (r.run == null ? "WON'T RUN OUT" : r.run > SPAN ? 'OVER 10 YR' : r.run > 0 ? 'OUT IN ' + TT.timeShort(r.run).toUpperCase() : 'OUT NOW');
  const lastLong = r => (r.run == null ? "won't run out at war" : r.run > 0 ? `runs out in ${ym(r.run)} at war` : 'already out');
  const lane = r => `<span class="pc-lt">${r.run == null ? '<i class="holds"></i>' : `<i class="${r.lv === 'short' ? 'out' : ''}" style="width:${xm(r.run)}%"></i>`}</span>`;
  const dTxt = r => (r.d ? `<small class="pc-dd ${r.d < 0 ? 'dn' : 'up'}">${num(Math.abs(r.d))}</small>` : '');
  // the card on each resource: the month now and at war, what is stored, then the game's rule
  function wTip(w, r) {
    let h = `<b>${esc(r.name)} ${lvStamp(r.lv)}</b>${tqh('A month')}${tq('Now', sgn(r.now), '')}${tq('At war', sgn(r.war), r.d ? `${sgn(r.d)} with every warfleet in enemy space` : 'no change at war', 'me')}`;
    if (r.way) h += tq('Waystations', sgn(r.way), 'about what they gather, counted in above');
    h += tq('Stored', num(r.stock), lastLong(r));
    if (r.k === 'al' && w.navy) h += tq('Rebuild navy', num(w.navy), `${w.alloys.net > 0 ? `income alone rebuilds it in ${ym(w.navy / w.alloys.net)}` : ''}`);
    if (r.k === 'cl') h += tq('Claims', `${w.nNow} → ${w.nWar}`, `about ${num(w.claim)} influence each, double in a war you start`);
    return h + `<p class="s">${esc(w.L[r.k].why)}</p>`;
  }
  const nvTip = w => `<b>Naval capacity ${lvStamp(w.L.nv.lv)}</b>${tq('Used', num(w.nvUsed), '')}${tq('Capacity', num(w.nvMax), '')}${tq('Free', num(Math.max(0, w.free)), esc(w.L.nv.note), 'me')}<p class="s">${esc(w.L.nv.why)}</p>`;
  function warChest(st) {
    const w = war(st);
    if (!w) return '';
    const rows = chest(w), nv = w.L.nv;
    const row = r => `<div class="pc-lgr ${r.lv}"${tipAt(wTip(w, r))}>${ico(r.icon, '')}<span class="nm">${esc(r.name)}<small>${esc(r.note)}</small></span><span class="v">${sgn(r.now)}</span><span class="v w">${sgn(r.war)}${dTxt(r)}</span><span class="pc-lgl">${lane(r)}<em>${lastTxt(r)}</em></span>${lvStamp(r.lv)}</div>`;
    const atWar = w.wars.length ? `<div class="pc-note">You are at war now (${w.wars.map(x => esc(x.name)).join(', ')}): these are what the rest of it costs.</div>` : '';
    return `<section class="box pc-wx">${H.ttl('War chest', `<span class="stamp mini ${WV[w.verdict][1]}">${WV[w.verdict][0]}</span>`)}${atWar}
      <div class="pc-lgr pc-lgh"><span></span><span></span><span>NOW<small>A MONTH</small></span><span>AT WAR<small>A MONTH</small></span><span>LASTS AT WAR<small class="ax"><i>0</i><i>10 YR</i></small></span><span></span></div>
      ${rows.map(row).join('')}${rows.some(r => r.way) ? '<div class="pc-note">Counts in about what your waystations gather, as if ships brought all of it in.</div>' : ''}
      <div class="pc-lgr pc-lgf ${nv.lv}"${tipAt(nvTip(w))}><span class="pc-nvi">${H.g('display')}</span><span class="nm">Naval capacity<small>${esc(nv.note)}</small></span><span class="v w sp">${num(w.nvUsed)}<small>OF ${num(w.nvMax)}</small></span><span class="pc-lgl">${H.bar(w.nvUsed / Math.max(w.nvMax, 1), nv.lv === 'short' ? 'hot' : '')}<em>${num(Math.max(0, w.free))} FREE</em></span>${lvStamp(nv.lv)}</div>
    </section>`;
  }

  window.PACE = {research, warChest: st => { begin(); return warChest(st); }};
})();
