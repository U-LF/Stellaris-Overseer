/* Planets ▸ People: what the game's own screens don't add up for you.
 * A band on top seats every faction by support. Below: what is costing your factions approval
 * and unity (biggest payoff first), every lever that pushes pops toward your government's
 * ethics, and where your people are heading: the ethics compass and the worlds drifting away.
 * The game's faction, species and rights screens already show the rest.
 * Data: report.people (politics: the server's demand check). */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, esc = A.esc, H = MF.H;

  // ------------------------------------------------------------ small helpers
  const pc = v => v == null ? '–' : v > 0 && v < 0.005 ? '<1%' : Math.round(v * 100) + '%';
  const k = v => A.short(v);
  const sg = v => v == null ? '–' : (v > 0 ? '+' : v < 0 ? '−' : '±') + A.short(Math.abs(v));
  const pts = v => (v > 0 ? '+' : v < 0 ? '−' : '±') + Math.round(Math.abs(v));
  const BAND = {very_low: 'VERY LOW', low: 'LOW', average: 'AVERAGE', high: 'HIGH', very_high: 'VERY HIGH'};
  const axisOf = key => String(key || '').replace(/^ethic_(fanatic_|absolute_)?/, '');
  const AXES = [['authoritarian', 'egalitarian'], ['xenophobe', 'xenophile'], ['militarist', 'pacifist'], ['spiritualist', 'materialist']];
  const NAME = {authoritarian: 'Authoritarian', egalitarian: 'Egalitarian', xenophobe: 'Xenophobe', xenophile: 'Xenophile', militarist: 'Militarist', pacifist: 'Pacifist', spiritualist: 'Spiritualist', materialist: 'Materialist'};
  const years = days => window.TT && window.TT.yearsMonths ? window.TT.yearsMonths(Math.max(1, Math.round(days / 30))) : `${Math.round(days / 36.5) / 10} years`;
  // approval as the game rounds it, without rounding across one of its levels
  function apct(a, R) {
    if (a == null) return '–';
    const lines = [R.approval_very_low, R.approval_low, R.approval_high, R.approval_very_high].filter(x => x != null);
    const r = Math.round(a * 100);
    return (lines.some(l => (a < l) !== (r / 100 < l)) ? Math.floor(a * 100) : r) + '%';
  }
  const planetIdx = (st, colony) => (st.report.planets || []).findIndex(p => p.colony_id === colony);

  // view state (kept while the tab is open; seat colour is remembered)
  let openFix = null, openLv = null;
  const cmode = () => MF.LS.peopleSeats === 'approval' ? 'approval' : 'faction';

  // ------------------------------------------------------------ the chamber
  function seats(n, rows) {
    const r0 = 0.5, radii = [...Array(rows)].map((_, i) => r0 + (1 - r0) * i / (rows - 1));
    const tot = radii.reduce((a, b) => a + b, 0);
    let left = n; const out = [];
    radii.forEach((r, i) => {
      const c = i === rows - 1 ? left : Math.round(n * r / tot); left -= c;
      for (let j = 0; j < c; j++) { const a = Math.PI * (c === 1 ? 0.5 : j / (c - 1)); out.push({a, x: -Math.cos(a) * r, y: -Math.sin(a) * r, r}); }
    });
    return out.sort((p, q) => p.a - q.a || q.r - p.r);
  }
  const ethOf = f => f.ethic ? axisOf(f.ethic.key) : 'none';
  const seatCls = f => cmode() === 'approval' ? `ap-${f.band}` : `et-${ethOf(f)}`;
  function approvalMeter(f, R) {
    const z = [R.approval_very_low, R.approval_low, R.approval_high, R.approval_very_high].map(x => x * 100);
    return `<div class="pp-am b-${f.band}" title="Approval ${apct(f.approval, R)} · ${BAND[f.band] || ''}">
      <i class="z z0" style="width:${z[0]}%"></i><i class="z z1" style="left:${z[0]}%;width:${z[1] - z[0]}%"></i><i class="z z3" style="left:${z[2]}%;width:${z[3] - z[2]}%"></i><i class="z z4" style="left:${z[3]}%;width:${100 - z[3]}%"></i>
      ${z.map(x => `<i class="tk" style="left:${x}%"></i>`).join('')}<i class="mk" style="left:${(f.approval || 0) * 100}%"></i></div>`;
  }
  function effStamp(f) {
    if (!f.member_happiness) return '<span class="pp-eff zero" title="Members get no happiness change at this approval">±0</span>';
    return `<span class="pp-eff ${f.member_happiness < 0 ? 'neg' : 'pos'}" title="Members' happiness from this approval level">${f.member_happiness > 0 ? '+' : '−'}${Math.round(Math.abs(f.member_happiness) * 100)}%</span>`;
  }
  const facTag = f => f.suppressed ? '<span class="stamp mini red" title="You suppress this faction: −50 approval, and its ethic pulls 75% less">SUPPRESSED</span>'
    : f.promoted ? '<span class="stamp mini ink" title="You promote this faction: its ethic pulls harder">PROMOTED</span>' : '';
  function chamber(P, st) {
    const R = P.rules, fs = P.factions.slice().sort((a, b) => (b.support || 0) - (a.support || 0));
    if (!fs.length) return `<div class="pp-none">Your empire has no factions.</div>`;
    const N = 100, pos = seats(N, 5), sum = fs.reduce((a, f) => a + (f.support || 0), 0) || 1;
    let cut = 0; const own = [];
    fs.forEach((f, i) => { const n = i === fs.length - 1 ? N - cut : Math.round((f.support || 0) / sum * N); for (let j = 0; j < n; j++) own.push(i); cut += n; });
    const W = 420, Hh = 228, cx = W / 2, cy = Hh - 12, rad = 196;
    const dots = pos.map((p, i) => {
      const f = fs[own[i]];
      if (!f) return '';
      return `<circle class="seat ${seatCls(f)}${f.suppressed ? ' sup' : ''}" data-f="${f.id}" cx="${(cx + p.x * rad).toFixed(1)}" cy="${(cy + p.y * rad).toFixed(1)}" r="7.6"><title>${esc(`${f.name}: ${pc(f.support)} support, approval ${apct(f.approval, R)}`)}</title></circle>`;
    }).join('');
    const key = fs.map(f => `<div class="pp-ck ${seatCls(f)}${f.suppressed ? ' sup' : ''}" data-f="${f.id}" title="${esc(`${f.name}: ${A.num(f.members || 0, 0)} members, ${pc(f.support)} support, approval ${apct(f.approval, R)}${f.approval == null ? ' (formed recently, not saved yet)' : ''}`)}">
      <i class="sw"></i><span class="pp-fn"><b>${esc(f.name)}</b><small>${esc((f.ethic ? f.ethic.name : f.kind.name).toUpperCase())} · ${pc(f.support)} SUPPORT</small></span>
      ${approvalMeter(f, R)}<span class="v">${apct(f.approval, R)}</span>${effStamp(f)}<span class="pp-tg">${facTag(f)}</span></div>`).join('');
    const legend = cmode() === 'approval'
      ? `<div class="pp-bands">${['very_high', 'high', 'average', 'low', 'very_low'].map(b => `<span class="ap-${b}"><i></i>${BAND[b]}</span>`).join('')}</div>` : '';
    const members = P.factions.reduce((t, f) => t + (f.members || 0), 0);
    return `<div class="pp-band"><div class="pp-hw"><svg class="pp-hemi" viewBox="0 0 ${W} ${Hh}" role="img" aria-label="Factions by support">${dots}
      <text x="${cx}" y="${cy - 22}" class="big">${k(members)}</text><text x="${cx}" y="${cy - 3}" class="lab">IN FACTIONS</text></svg>${legend}</div>
      <div class="pp-ckey">${key}${forming(P)}</div></div>`;
  }
  function forming(P) {
    if (!P.forming.length) return '';
    const R = P.rules, need = Math.max(R.min_members || 0, R.min_members_share || 0);
    return `<div class="pp-form"><span class="pp-lab">ABLE TO FORM</span>${P.forming.map(f => `<span class="pp-fc" title="${esc(`${f.kind.name}${f.ethic ? ' (' + f.ethic.name + ')' : ''}: ${A.num(f.pops, 0)} pops want it; a faction forms from ${A.num(need, 0)}. One new faction every ${R.cooldown_days} days.`)}"><b>${esc(f.kind.name.replace(/ Faction$/, '').toUpperCase())}</b><span>${k(f.pops)}</span>${H.bar(Math.min(1, f.pops / (need * 4 || 1)), '')}</span>`).join('')}</div>`;
  }

  // ------------------------------------------------------------ what to fix
  const COST = {free: 'FREE', policy: 'POLICY', seat: 'SWAP A SEAT', recruit: 'RECRUIT', rights: 'RIGHTS', edict: 'EDICT', other: ''};
  function fixes(P) {
    const pol = P.politics, R = P.rules;
    if (!pol) return '<div class="pp-none">The game files\' faction demands couldn\'t be read.</div>';
    if (!pol.fixes.length) return '<div class="pp-none">Nothing is costing your factions approval that you can change.</div>';
    const top = pol.top;
    const head = `<div class="pp-fx-sum">
      ${top ? `<div title="${esc(`${top.name}: approval with its ${top.fixes} fixes below`)}"><span>${esc(top.name.toUpperCase())}</span><b>${apct(top.from, R)}<em>→</em>${apct(top.to, R)}</b><small>WITH ITS ${top.fixes} ${top.fixes === 1 ? 'FIX' : 'FIXES'}</small></div>` : ''}
      ${pol.unity_now != null ? `<div title="Unity your factions make a month, now and with every fix below that has a candidate"><span>FACTION UNITY</span><b>${A.num(pol.unity_now, 0)}<em>→</em>${A.num(pol.unity_after, 0)}</b><small>A MONTH, WITH EVERY FIX</small></div>` : ''}</div>`;
    const gains = x => {
      const g = [`${pts(x.points)} approval`];
      g.push(`${apct(x.approval_from, R)} → ${apct(x.approval_to, R)}`);
      if (x.happiness_from != null && x.happiness_to != null && Math.abs(x.happiness_to - x.happiness_from) >= 0.005) g.push(`members ${x.happiness_from > 0 ? '+' : x.happiness_from < 0 ? '−' : '±'}${Math.round(Math.abs(x.happiness_from) * 100)}% → ${x.happiness_to > 0 ? '+' : x.happiness_to < 0 ? '−' : '±'}${Math.round(Math.abs(x.happiness_to) * 100)}% happy`);
      if (x.unity >= 0.05) g.push(`+${A.num(x.unity, 1)} unity`);
      if (x.attraction) g.push(x.attraction);
      return g;
    };
    return head + `<div class="pp-fx">${pol.fixes.map((x, i) => {
      const id = String(i), open = openFix === id;
      return `<div class="pp-fc2${x.blocked ? ' blocked' : ''}${open ? ' open' : ''}" data-fix="${id}" tabindex="0" role="button" aria-expanded="${open}">
        <span class="n">${i + 1}</span><span class="ct ${x.cost === 'free' ? 'free' : ''}">${x.blocked ? 'NO CANDIDATE' : COST[x.cost] || esc(String(x.cost).toUpperCase())}</span><b>${esc(x.title)}</b>
        <span class="pp-fw">${esc(x.faction_name.toUpperCase())}</span>
        <span class="pp-gn">${gains(x).map(g => `<i>${esc(g)}</i>`).join('')}</span>
        ${open ? `${x.why ? `<p>${esc(x.why)}</p>` : ''}${(x.how || []).map(h => `<p class="how">${esc(h)}</p>`).join('')}` : ''}</div>`;
    }).join('')}</div>`;
  }

  // ------------------------------------------------------------ levers
  const LVS = {fix: 'FIX', open: 'OPEN', on: 'IN USE', later: 'LATER', no: 'NOT FOR YOU'};
  const LVG = [['DO NOW', ['fix', 'open']], ['ALREADY WORKING', ['on']], ['NOT YET, OR NOT FOR YOU', ['later', 'no']]];
  const LCOST = {free: 'FREE', agenda: 'COUNCIL AGENDA', campaign: 'CAMPAIGN', edict: 'EDICT', policy: 'POLICY', perk: 'ASCENSION PERK'};
  function levers(P, gov) {
    const pol = P.politics;
    if (!pol || !pol.levers.length) return '<div class="pp-none">No levers found in the game files.</div>';
    const dots = l => (l.ethics || []).map(x => `<i class="et-${esc(x)}" title="${esc(NAME[x] || x)}"></i>`).join('');
    const chip = l => {
      const open = openLv === l.key;
      const cost = l.cost ? LCOST[l.cost] || String(l.cost).toUpperCase() : '';
      return `<div class="pp-lv s-${l.state}${open ? ' open' : ''}" data-lv="${esc(l.key)}" tabindex="0" role="button" aria-expanded="${open}" title="${esc(l.note)}">
        <span class="st">${LVS[l.state] || ''}</span><span class="dt">${dots(l)}</span><b>${esc(l.name)}</b><span class="val">${esc(l.value)}</span>${cost ? `<span class="cost">${esc(cost)}</span>` : ''}
        ${open ? `<p>${esc(l.note)}</p>${(l.also || []).length ? `<p class="also">Also: ${esc(l.also.join(' · '))}</p>` : ''}` : ''}</div>`;
    };
    const rank = {fix: 0, open: 1, on: 2, later: 3, no: 4};
    const groups = LVG.map(([h, ss]) => {
      const ls = pol.levers.filter(l => ss.includes(l.state)).sort((a, b) => rank[a.state] - rank[b.state]);
      return ls.length ? `<div class="pp-sec">${h}</div><div class="pp-lvs">${ls.map(chip).join('')}</div>` : '';
    }).join('');
    const govKey = [...gov].filter(x => NAME[x]).map(x => `<span><i class="et-${x}"></i>${NAME[x].toUpperCase()}</span>`).join('');
    return groups + (govKey ? `<div class="pp-lvk">${govKey}</div>` : '')
      + `<p class="pp-note">Your ethics' own bonuses come from your government, not from how many pops share them. Pops who share them pay off through factions: more unity, happier members, steadier worlds.</p>`;
  }

  // ------------------------------------------------------------ ethics compass and drift
  function compass(P, gov) {
    const by = {};
    for (const e of P.ethics) { const a = axisOf(e.ethic.key); const o = by[a] || (by[a] = {now: 0, head: 0}); o.now += e.share; o.head += e.heading || 0; }
    if (!Object.keys(by).length) return '<div class="pp-none">Your pops hold no ethics.</div>';
    const max = Math.max(...Object.values(by).map(o => Math.max(o.now, o.head)), 0.05);
    return `<div class="pp-cmp">${AXES.map(([l, r]) => {
      const side = (name, dir) => {
        const o = by[name] || {now: 0, head: 0}, g = gov.has(name);
        return `<div class="pp-cs ${dir}${g ? ' gov' : ''}" title="${esc(`${NAME[name]}: ${pc(o.now)} of pops now, heading ${pc(o.head)}${g ? ' · your government' : ''}`)}">
          <span class="pl">${g ? '<i class="pp-gov">GOV</i>' : ''}${NAME[name].toUpperCase()}</span>
          <span class="tr"><i class="n" style="width:${o.now / max * 100}%"></i><i class="h" style="${dir === 'l' ? 'right' : 'left'}:${o.head / max * 100}%"></i></span>
          <span class="v">${pc(o.now)}${Math.abs(o.head - o.now) >= 0.01 ? `<em>${o.head > o.now ? '▲' : '▼'}${pc(o.head)}</em>` : ''}</span></div>`;
      };
      return `<div class="pp-ax">${side(l, 'l')}<i class="mid"></i>${side(r, 'r')}</div>`;
    }).join('')}</div>`;
  }
  function conquered(P) {
    const c = P.conquered;
    if (!c || !c.pops) return '';
    const n = (c.planets || []).length;
    const eff = [c.attraction_mult ? `pull ${Math.round(Math.abs(c.attraction_mult) * 100)}% ${c.attraction_mult < 0 ? 'less' : 'more'} toward your government's ethics` : '', c.happiness ? `are ${Math.round(Math.abs(c.happiness) * 100)}% ${c.happiness < 0 ? 'less' : 'more'} happy` : ''].filter(Boolean).join(' and ');
    return `<div class="pp-cq"><span class="stamp mini red">RECENTLY CONQUERED</span><b>${A.num(c.pops, 0)} pops · ${n} ${n === 1 ? 'world' : 'worlds'}</b>
      <p>${esc((c.planets || []).join(', '))}</p>${eff ? `<p class="e">They ${esc(eff)}${c.days_left ? ` for ${esc(years(c.days_left))} more` : ''}.</p>` : ''}</div>`;
  }
  function pulled(P, st) {
    if (!P.pulled_away.length) return `<div class="pp-none">No world is drifting away from your government's ethics.</div>`;
    return `<div class="pp-pull">${P.pulled_away.map(c => {
      const i = planetIdx(st, c.colony_id);
      return `<div class="pp-pr"${i >= 0 ? ` data-act="planet:${i}" tabindex="0" role="button"` : ''} title="${esc(`${c.planet}: ${pc(c.against_now)} of ${A.num(c.pops, 0)} pops hold ethics your government opposes; heading ${pc(c.against_heading)}, mostly ${c.top.name}`)}">
        <b>${esc(c.planet)}</b><span class="pp-two"><i class="n" style="width:${c.against_now * 100}%"></i><i class="h" style="left:${c.against_heading * 100}%"></i></span><span class="v">${pc(c.against_now)}<em>→</em>${pc(c.against_heading)}</span><span class="t">${esc(c.top.name.toUpperCase())}</span></div>`;
    }).join('')}</div>`;
  }

  // ------------------------------------------------------------ the page
  let lastSave = null;
  MF.people = function (st) {
    const P = st.report.people;
    // another save file or empire: close whatever was open
    const who = st.save ? st.save.name + '|' + (st.viewing ? st.viewing.country : '') : null;
    if (who !== lastSave) { lastSave = who; openFix = null; openLv = null; }
    if (!P) return '<div class="temp">NO POP DATA IN THIS SAVE.</div>';
    const gov = new Set(((st.report.header || {}).ethics || []).map(e => axisOf(e.key)));
    const sw = `<span class="seg mini pp-cm" role="group" aria-label="Seat colour">${[['faction', 'BY ETHIC'], ['approval', 'BY APPROVAL']].map(([v, l]) => `<button data-cm="${v}" class="${cmode() === v ? 'on' : ''}" aria-pressed="${cmode() === v}">${l}</button>`).join('')}</span>`;
    return `<div class="ppl">
      <section class="box">${H.ttl('The chamber', sw)}${chamber(P, st)}</section>
      <div class="pp-g2">
        <section class="box">${H.ttl('What to fix', '<span class="pp-hd">BIGGEST PAYOFF FIRST · CLICK FOR HOW</span>')}${fixes(P)}</section>
        <section class="box">${H.ttl('Push your ethics', '<span class="pp-hd">EVERY LEVER · CLICK FOR DETAIL</span>')}${levers(P, gov)}</section>
      </div>
      <section class="box">${H.ttl('Where your people are heading', '<span class="pp-hd">BAR = NOW · │ = HEADING</span>')}
        <div class="pp-g2 pp-drift"><div>${compass(P, gov)}</div><div><div class="pp-sec">DRIFTING AWAY</div>${conquered(P)}${pulled(P, st)}</div></div></section>
    </div>`;
  };
  MF.bindPeople = function (el) {
    const tog = (sel, attr, get, set) => el.querySelectorAll(sel).forEach(x => {
      const go = e => {
        if (e.type === 'keydown' && e.key !== 'Enter' && e.key !== ' ') return;
        if (e.target.closest('[data-act]') && e.target.closest('[data-act]') !== x) return;
        e.preventDefault(); set(get() === x.dataset[attr] ? null : x.dataset[attr]); MF.rerender();
      };
      x.addEventListener('click', go); x.addEventListener('keydown', go);
    });
    tog('.pp-fc2', 'fix', () => openFix, v => { openFix = v; });
    tog('.pp-lv', 'lv', () => openLv, v => { openLv = v; });
    el.querySelectorAll('.pp-cm button').forEach(b => b.addEventListener('click', () => { MF.LS.peopleSeats = b.dataset.cm; MF.saveLS(); MF.rerender(); }));
    const hl = id => el.querySelectorAll('.pp-hemi .seat, .pp-ck').forEach(x => x.classList.toggle('dim', id != null && x.dataset.f !== id));
    el.querySelectorAll('.pp-hemi .seat, .pp-ck').forEach(x => { x.addEventListener('mouseenter', () => hl(x.dataset.f)); x.addEventListener('mouseleave', () => hl(null)); });
  };
})();
