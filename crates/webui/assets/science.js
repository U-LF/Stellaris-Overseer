/* The Map's Science layer: digs, anomalies, rifts, projects and astral actions, what they pay, and the plan for the
 * scientists. The server works everything out (crates/map/src/science); this only draws it, so the list, a find's card
 * and the plan always say the same. */
(function () {
  'use strict';
  const X = window.GAL;
  // durations follow the display setting, those in the server's sentences too: "3 yr 4 mo" or "3.3 yr"
  const decimal = () => !!(window.MF && window.MF.pref && window.MF.pref('time') === 'dec');
  const yr = n => decimal() ? `${Math.round(n / 1.2) / 10} yr` : `${Math.floor(n / 12)} yr${n % 12 ? ` ${n % 12} mo` : ''}`;
  const esc = s => X.esc(decimal() && typeof s === 'string' ? s.replace(/\b(\d+) yr(?: (\d+) mo)?\b/g, (_, y, m) => yr(+y * 12 + (+m || 0))) : s);
  const S = X.sci = {};
  let d = null, D = null, by = new Map(), map = null, api = null, box = null, card = null, on = false;
  let tab = 'prize', mode = 0, hot = null, kind = null, sel = null, more = new Set();   // what is open
  let from = null, back = null, backAt = 0, viaPlan = false;

  // ------------------------------------------------------------------ words and small pictures
  const T = m => Math.floor(D.t0 + m / 12);
  const per = m => { const n = Math.round(m); return n < 1 ? 'under a month' : n < 24 ? `${n} ${n === 1 ? 'month' : 'months'}` : yr(n); };
  const about = m => m < .5 ? per(m) : `about ${per(m)}`;
  const num = n => Math.round(n).toLocaleString('en');
  const G = {
    dig: '<path d="M-6.4-2.2C-3.6-6 2.6-7 6-4.2" fill="none" stroke-width="2.6"/><path d="M.2-5.2L-3.6 6.6" fill="none" stroke-width="2.6"/>',
    anom: '<circle cx="-1.2" cy="-1.2" r="4.2" fill="none" stroke-width="2.3"/><path d="M2 2l4.4 4.4" fill="none" stroke-width="2.8"/><circle cx="-1.2" cy="-1.2" r="1.3"/>',
    rift: '<path d="M.6-7.6L3.4-2.4 1.6-.6 4 3 .2 7.6-3 2.8-1.2.8-3.8-2.6z"/>',
    proj: '<rect x="-4.8" y="-5.4" width="9.6" height="12" fill="none" stroke-width="2"/><rect x="-2.2" y="-7.2" width="4.4" height="3.4"/><path d="M-2.4 0h4.8M-2.4 3h4.8" stroke-width="1.5"/>',
    act: '<path d="M0-7.6L1.9-1.9 7.6 0 1.9 1.9 0 7.6-1.9 1.9-7.6 0-1.9-1.9z"/>',
    relic: '<path d="M0-7.4L5.6-3v2.6L0 7.4-5.6-.4V-3z" fill="none" stroke-width="2"/><path d="M-5.6-1.6H5.6M0-7.4L-2.4-1.6 0 7.4 2.4-1.6z" fill="none" stroke-width="1.3"/>',
    buff: '<path d="M0-6.8L6 .2H2.6V6.4H-2.6V.2H-6z"/>',
    tech: '<circle r="2"/><ellipse rx="7" ry="2.8" fill="none" stroke-width="1.5"/><ellipse rx="7" ry="2.8" fill="none" stroke-width="1.5" transform="rotate(60)"/><ellipse rx="7" ry="2.8" fill="none" stroke-width="1.5" transform="rotate(120)"/>',
    lock: '<rect x="-4.6" y="-1" width="9.2" height="7.4"/><path d="M-2.8-1v-2.4a2.8 2.8 0 0 1 5.6 0V-1" fill="none" stroke-width="2"/>',
    star: '<path d="M0-7L2-2.2 7-1.8 3.2 1.6 4.4 6.6 0 3.9-4.4 6.6-3.2 1.6-7-1.8-2-2.2z"/>',
    ok: '<path d="M-5 .4L-1.6 4 5.2-4" fill="none" stroke-width="2.8"/>', no: '<path d="M-4.4-4.4L4.4 4.4M4.4-4.4L-4.4 4.4" fill="none" stroke-width="2.8"/>',
    clock: '<circle r="6.2" fill="none" stroke-width="2"/><path d="M0-3.6V0l2.8 1.8" fill="none" stroke-width="2"/>',
    who: '<circle cy="-3.2" r="3"/><path d="M-5.8 6.6C-5.4 2-2.8.8 0 .8S5.4 2 5.8 6.6z"/>'
  };
  G.other = G.star;
  const ic = (k, c) => `<svg class="sc-i ${c || ''}" viewBox="-9 -9 18 18" aria-hidden="true">${G[k] || G.star}</svg>`;
  /* a resource's own icon, else one of ours */
  const res = (k, c) => G[k] ? ic(k, 'sc-pi ' + (c || '')) : `<img class="g-ri ${c || ''}" src="/gfx/resources/${esc(k)}.png" alt="" draggable="false">`;
  const KIND = {dig: ['Dig', 'digs'], anom: ['Anomaly', 'anomalies'], rift: ['Rift', 'rifts'], proj: ['Project', 'projects'], act: ['Astral action', 'astral actions']};
  const ST = {now: 'Can do now', unlock: 'Can unlock', no: 'Can’t'};
  const scene = k => `<img src="/gfx/events/${esc(k)}.png" alt="" draggable="false" loading="lazy">`;
  const relic = k => `<img class="ic" src="/gfx/relics/${esc(k)}.png" alt="" draggable="false">`;
  const pic = f => f.img ? scene(f.img) : f.icon ? `<img class="ic" src="/gfx/astral_actions/${esc(f.icon)}.png" alt="" draggable="false">` : ic(f.k || 'star');
  const sub = s => `<div class="sub">${s}</div>`;
  const low = s => String(s).replace(/^The /, 'the ');

  const plan = () => D.plan[mode], whoOf = f => plan().who[f.id] || {rows: [], cant: [], lead: ''};
  const bad = f => !!(f.trap && f.trap.skip && f.st !== 'no');
  /* what a find is really for: the prize at the end of its story, or its own best one */
  const goalOf = f => f.road && f.road.ri && f.k === 'dig' ? {i: 'relic', t: f.road.n, s: f.road.g} : f.pays[0];
  const odds = p => { const m = /^((?:One|Two|Three|Four|Seven|Nine|Half)\b[^.]*\btimes?\b[^.]*|\d+% of the time)/.exec(p.s || ''); return m ? ', ' + m[1].charAt(0).toLowerCase() + m[1].slice(1) : ''; };
  const top = f => { const p = goalOf(f); return p ? `${res(p.i, 's')}<span>${esc(p.t)}${esc(odds(p))}</span>` : ''; };
  const where = f => f.sys == null ? (f.k === 'act' || f.k === 'proj' ? 'Your whole empire' : 'Not on the map yet') : `${esc(X.sname(f.sys))}${X.isMe((d.sys.get(f.sys) || {}).o) ? ' · yours' : f.j ? ` · ${f.j} ${f.j === 1 ? 'jump' : 'jumps'} from your border` : ''}`;

  // ------------------------------------------------------------------ rows
  const thumb = f => `<span class="sc-th s-${f.st}">${pic(f)}${f.ri || f.road && f.road.ri && f.k === 'dig' ? `<i class="rl">${relic(f.road && f.road.ri || f.ri)}</i>` : ''}</span>`;
  const flag = f => !f.trap || f.st === 'no' ? '' : f.trap.skip ? '<em class="sc-tr">Trap</em>' : `<em class="sc-tr how">${esc(f.trap.t)}</em>`;
  const lead = f => f.st === 'no' ? `${ic('no')}<span>${esc(f.why)}</span>` : f.st === 'unlock' ? `${ic('lock')}<span>${esc((f.miss.find(m => !m.ok) || {t: ''}).t)}</span>` : `${ic(f.k === 'act' ? 'act' : f.k === 'proj' && !f.ship ? 'proj' : 'who')}<span>${esc(whoOf(f).lead)}</span>`;
  const row = f => `<li class="sc-row s-${f.st} w${f.w}${bad(f) ? ' bad' : ''}${hot === f.id ? ' on' : ''}" data-r="${esc(f.id)}"><button data-f="${esc(f.id)}">${thumb(f)}<span class="t"><b>${esc(f.n)}${f.w === 4 && f.st !== 'no' ? `<i class="sstar">${ic('star')}</i>` : ''}${flag(f)}</b><span class="rw">${bad(f) ? `<span class="twhy">${esc(f.trap.t)}</span>` : top(f)}</span><span class="m">${lead(f)}</span></span></button></li>`;
  const head = (c, t, n) => `<div class="wm-gh sc-gh h-${c}"><span>${t}</span>${n == null ? '' : `<b>${n}</b>`}</div>`;
  const MANY = 12;
  const group = (st, t, l) => {
    if (!l.length) return '';
    const key = st + ':' + t, all = more.has(key) || l.length <= MANY + 2, some = all ? l : l.slice(0, MANY);
    // the one that is open is always in its list
    const h = hot && !all && l.find(f => f.id === hot); if (h && !some.includes(h)) some.push(h);
    return `${head(st, t, l.length)}<ul class="sc-rows">${some.map(row).join('')}</ul>${all ? '' : `<button class="sc-all" data-more="${esc(key)}">Show all ${l.length}</button>`}`;
  };
  const near = (a, b) => b.w - a.w || (a.j || 0) - (b.j || 0);
  const of = st => D.finds.filter(f => f.st === st && (st !== 'no' || !f.id.startsWith('m:'))).sort(near);
  /* the order the plan does them in */
  const turn = f => { let k = 0; for (const l of plan().lanes) { const i = l.s.findIndex(s => s.f === f.id); if (i >= 0) return k + i; k += 40; } return 900; };
  /* told in the rifts' own story, so not listed again */
  const inRifts = f => D.rift && !f.id.startsWith('m:') && f.st === 'unlock' && (D.rift.doors.includes(f.id) || f.rifts || f.id === D.rift.split);
  const lists = {
    now() {
      const l = of('now'), good = l.filter(f => !bad(f)).sort((a, b) => turn(a) - turn(b) || near(a, b));
      return group('now', 'Send a science ship', good.filter(f => f.ship)) + group('now', 'For another ship', good.filter(f => f.by)) + group('now', 'Needs no ship', good.filter(f => !f.ship && !f.by)) + group('trap', 'Traps: leave these alone', l.filter(bad)) || empty('Nothing to do right now. See what you can unlock.');
    },
    unlock() {
      const l = of('unlock').filter(f => !inRifts(f)), g = (n, t) => group('unlock', t, l.filter(f => f.need === n && !f.id.startsWith('m:')));
      const rest = l.filter(f => !['survey', 'guard', 'way', 'claim'].includes(f.need) && !f.id.startsWith('m:'));
      return (D.rift ? head('unlock', D.rift.known ? 'The rifts' : 'The rifts: one key opens them all') + rifts() : '') + g('survey', 'Survey these first') + g('guard', 'Clear the way first') + g('way', 'Behind closed borders') + g('claim', 'Claim these first') + group('unlock', 'More rifts', rest.filter(f => f.k === 'rift')) + group('unlock', 'Not ready yet', rest.filter(f => f.k !== 'rift')) + group('unlock', 'May still turn up', l.filter(f => f.id.startsWith('m:'))) || empty('Nothing left to unlock.');
    },
    no() {
      const l = of('no');
      return group('no', 'Someone else found it first', l.filter(f => f.grp === 'found')) + group('no', 'Never offered to you', l.filter(f => f.grp === 'missed')) + group('no', 'Out of reach', l.filter(f => !f.grp)) || empty('Nothing is out of your reach.');
    },
    prize() {
      let gone = false, n = 0;
      const l = D.prizes.map(p => {
        const f = by.get(p.f); if (!f) return '';
        const no = f.st === 'no', h = no && !gone ? `<li class="sc-gone">${head('no', 'Out of reach')}</li>` : ''; if (no) gone = true;
        const s = f.road ? f.road.s : [];
        return `${h}<li class="sc-row s-${f.st}${hot === f.id ? ' on' : ''}" data-r="${esc(f.id)}"><button data-f="${esc(f.id)}"><i class="no">${no ? '' : ++n}</i><span class="big">${f.road && f.road.ri && !/^r\d/.test(f.id) ? relic(f.road.ri) : pic(f)}</span><span class="t"><b>${esc(p.n)}</b><span class="rw">${esc(p.g)}</span><span class="m">${no ? lead(f) : `${s.length > 1 ? `<span class="dots">${s.map(x => `<i class="${DOT[x.st]}"></i>`).join('')}</span>` : ''}<span>${esc(p.when[mode])}</span>`}${flag(f)}</span></span></button></li>`;
      }).join('');
      const many = D.relics > 1 || D.prizes.filter(p => (by.get(p.f) || {}).ri).length > 1;
      return l ? `${many ? '<p class="sc-p sc-rel">All relics share one wait: use one, and none of them can be used for 10 years.</p>' : ''}<ol class="sc-prize">${l}</ol>` : empty('No great prize in sight yet. Survey more systems.');
    }
  };
  const DOT = {2: 'y', 1: 'n', 0: '', '-1': 'x'};
  const empty = t => `<p class="sc-none">${t}</p>`;
  const count = {prize: () => ic('star'), now: () => of('now').length, unlock: () => of('unlock').length, no: () => of('no').length};
  const TABS = [['prize', 'Prizes'], ['now', ST.now], ['unlock', ST.unlock], ['no', ST.no]];
  const tabs = () => `<nav class="wm-tabs sc-tiles" style="grid-template-columns:repeat(4,1fr)" role="tablist" aria-label="Finds">${TABS.map(([k, t]) => `<button role="tab" data-tab="${k}" aria-selected="${k === tab}" class="h-${k}${k === tab ? ' on' : ''}"><b>${count[k]()}</b><small>${t}</small></button>`).join('')}</nav>`;
  const door = () => D.crew.length ? `<button class="sc-door${kind === 'plan' ? ' on' : ''}" data-open="plan"><span class="a">${D.crew.slice(0, 3).map(c => `<i class="lv">${c.l}</i>`).join('')}</span><span><b>The plan for your scientists</b><small>Who does what, and when</small></span><em>Open</em></button>` : '<p class="sc-none sc-nobody">You have no scientist. Hire one, and put them on a science ship.</p>';

  // ------------------------------------------------------------------ the rifts, as one story
  const bar = (p, t) => `<span class="sc-bar"><u style="--p:${Math.max(0, Math.min(100, p))}"></u>${t ? `<em>${t}</em>` : ''}</span>`;
  const power = id => { const f = by.get(id); if (!f) return ''; return `<button class="sc-pw${bad(f) ? ' bad' : ''}" data-f="${esc(id)}">${pic(f)}<span><b>${esc(f.n)}</b><small>${bad(f) ? `Trap: ${esc(f.trap.t.toLowerCase())}` : esc(f.pays[0] ? f.pays[0].t : f.line)}</small></span></button>`; };
  function rifts() {
    const r = D.rift, st = r.study; let k = 0;
    const key = r.known ? '' : `<section><i class="k">${++k}</i><h4>Get the key</h4><div class="sc-key"><span class="sc-lk">${ic('lock')}</span><div><b>${esc(r.tech)}</b><p>One technology lets you into the rifts.${st ? ' You are studying one to get it.' : ''}</p>${st ? `${bar(st.pct, `Study ${num(st.pct)}% done`)}<small>${per(st.left)} of study left.${st.fast ? ` Switch it to <b>${esc(st.fast[0])}</b> and it takes ${per(st.fast[1])}. ${esc(st.fast[2])}.` : ''}${r.lab != null ? ` Then ${about(r.lab)} of physics.` : ''}</small>` : `<small>Study a rift to be offered it.${r.lab != null ? ` It takes ${about(r.lab)} of physics.` : ''}</small>`}</div></div></section>`;
    const doors = r.doors.map(id => by.get(id)).filter(Boolean);
    const go = `<section><i class="k">${++k}</i><h4>${doors.length ? `Go into ${doors.length + r.more === 1 ? 'the rift' : 'the rifts'} you can reach` : 'Find a rift'}</h4>${doors.length ? `<div class="sc-doors">${doors.map(f => `<button class="sc-dr s-${f.st}" data-f="${esc(f.id)}">${scene(f.img)}<b>${esc(X.sname(f.sys))}</b></button>`).join('')}</div>` : ''}<p>${r.more ? `And ${r.more} more. ` : ''}${esc(r.note)}</p>${r.split && by.get(r.split) ? `<p>For another one, tear a rift open with <button class="sc-in" data-f="${esc(r.split)}">${esc(by.get(r.split).n)}</button>.</p>` : ''}</section>`;
    const gain = r.rungs.length ? `<section><i class="k">${++k}</i><h4>Every rift you finish opens more powers${r.done ? `: ${r.done} done` : ''}</h4><ol class="sc-gain">${r.rungs.map(([n, l]) => `<li class="${r.done >= n ? 'y' : ''}"><i>${n}</i><div>${l.map(power).join('')}</div></li>`).join('')}</ol></section>` : '';
    const t = r.throne && by.get(r.throne);
    const end = t ? `<section class="end"><i class="k">${ic('star')}</i><h4>With three or more, you may get a shot at the ${esc(t.n)}</h4><button class="sc-end" data-f="${esc(t.id)}">${relic(t.ri)}<span>${esc(t.line)}</span></button></section>` : '';
    return `<div class="sc-road">${key}${go}${gain}${end}</div>`;
  }

  // ------------------------------------------------------------------ marks on the map: one for each kind in a system
  const plate = (f, o) => {
    const r = o.must ? 11 : 9;
    return `<circle class="pl" r="${r}"/>${o.num ? `<text class="nu" y="4">${o.num}</text>` : `<g class="gl" transform="scale(${o.must ? .82 : .7})">${G[f.k]}</g>`}${o.must && !o.num ? `<g class="mu" transform="translate(9 -9) scale(.62)"><circle r="10"/>${G.star}</g>` : ''}${o.n > 1 && !o.num ? `<g class="ct" transform="translate(9 9)"><circle r="5.6"/><text y="2.8">${o.n}</text></g>` : ''}`;
  };
  const shown = lay => {
    if (lay === 'all') return f => f.st === 'now' && !bad(f);
    const h = hot && by.get(hot), pr = tab === 'prize' && new Set(D.prizes.map(p => p.f));
    return f => h && h.sys != null && h.sys === f.sys ? f === h : pr ? pr.has(f.id) && f.st !== 'no' : f.st === tab;
  };
  S.marks = (at, data, lab, lay) => {
    if (!data.sci) return '';
    use(data);
    const test = shown(lay), m = new Map(), nums = new Map();
    if (lay === 'science' && tab === 'prize') { let n = 0; for (const p of D.prizes) { const f = by.get(p.f); if (f && f.st !== 'no') nums.set(p.f, ++n); } }
    for (const f of D.finds) { if (f.sys == null || !d.sys.has(f.sys) || !test(f)) continue; const k = f.sys + ':' + f.k; if (!m.has(k)) m.set(k, []); m.get(k).push(f); }
    let o = '';
    for (const l of m.values()) {
      l.sort(near);
      const f = l.find(x => x.id === hot) || l.find(x => x.st === 'now') || l.find(x => x.st === 'unlock') || l[0], must = l.some(x => x.w === 4 && x.st !== 'no'), is = l.some(x => x.id === hot);
      o += at(f.sys, plate(f, {must, n: l.length, num: l.map(x => nums.get(x.id)).find(Boolean)}), `sci k-${f.k} s-${f.st}${must ? ' must' : ''}${l.length > 1 ? ' many' : ''}${is ? ' hot' : ''}`, `data-sci="${esc(f.id)}" data-sys="${f.sys}"`);
      if (lay === 'science' && (must || is)) lab.add(f.sys);
    }
    return o;
  };
  /* one without a count makes the clearer icon */
  const key = (mkIn, s) => () => mkIn(s + ':not(.many)') || mkIn(s);
  S.keys = mkIn => [['s-now', key(mkIn, '.sci.s-now:not(.must)'), null, 'Can do now'], ['s-must', key(mkIn, '.sci.must'), null, 'Must have'], ['s-unlock', key(mkIn, '.sci.s-unlock:not(.must)'), null, 'Can unlock'], ['s-no', key(mkIn, '.sci.s-no'), null, 'Can’t']]
    .concat([['dig', 'Dig'], ['anom', 'Anomaly'], ['rift', 'Rift'], ['proj', 'Project']].map(([k, n]) => ['s-' + k, () => mkIn(`.sci.k-${k}`), `<svg class="k-ic" viewBox="-10 -10 20 20" width="18" height="18"><g class="sci-k">${G[k]}</g></svg>`, n]));
  S.keyIds = ['s-now', 's-must', 's-unlock', 's-no', 's-dig', 's-anom', 's-rift', 's-proj'];
  S.tip = id => {
    const f = by.get(id); if (!f) return '';
    const n = D.finds.filter(x => x.sys === f.sys && x.k === f.k && x !== f).length;
    return `<b>${esc(f.n)}</b><span class="g-et">${KIND[f.k][0]} · ${where(f)}</span><span class="sc-tt"><em class="sc-st s-${f.st}">${ST[f.st]}</em>${flag(f)}</span>${goalOf(f) ? `<span class="sc-tp">${top(f)}</span>` : ''}${n ? `<span>and ${n} more ${n === 1 ? KIND[f.k][0].toLowerCase() : KIND[f.k][1]} here</span>` : ''}<small class="g-cl">Click to open it</small>`;
  };

  // ------------------------------------------------------------------ a find's card
  const pays = l => `<ul class="sc-pay">${l.map(p => `<li>${res(p.i)}<b>${esc(p.t)}</b>${p.s ? `<small>${esc(p.s)}</small>` : ''}</li>`).join('')}</ul>`;
  const trapBox = f => f.trap && f.st !== 'no' ? `<div class="sc-tb ${f.trap.skip ? 'skip' : 'how'}"><i></i><div><b><em>${f.trap.skip ? 'Trap: don’t' : 'Watch out'}</em>${esc(f.trap.t.replace(/^Trap: /, '').replace(/^./, a => a.toUpperCase()))}</b><p>${esc(f.trap.w)}</p></div></div>` : '';
  const road = f => {
    const r = f.road; if (!r || r.s.length < 2 || f.st === 'no') return '';
    return sub('THE ROAD TO IT') + `<ol class="sc-rv big">${r.s.map(x => `<li class="${DOT[x.st]}${x.me ? ' me' : ''}"><button ${x.f && x.f !== f.id ? `data-f="${esc(x.f)}"` : 'disabled'}><i class="d">${x.st === 2 ? ic('ok') : ''}</i><span class="p">${x.img ? scene(x.img) : pic(f)}</span><span class="t"><b>${esc(x.n)}</b><small>${esc(x.s || '')}</small></span></button></li>`).join('')}</ol>`;
  };
  const jumps = r => r.j === 0 ? 'already there' : `${r.j} ${r.j === 1 ? 'jump' : 'jumps'}, ${per(r.go)} away`;
  function whoRows(f) {
    const w = whoOf(f); if (!w.rows.length && !w.cant.length) return '';
    const mx = Math.max(1, ...w.rows.map(r => r.all || 0));
    return `${w.rows.length ? sub('IF THEY WENT TODAY') + `<ul class="sc-who">${w.rows.map(r => { const c = D.crew[r.c]; return `<li class="${r.chip ? 'y' : ''}"><button data-way="${r.c}" title="Show the way on the map"><i class="lv">${c.l}</i><span class="t"><b>${esc(c.n)}</b><small>Level ${c.l} · ${jumps(r)}</small></span><span class="v">${r.all == null ? 'Can go' : per(r.all)}</span>${r.all == null ? '' : `<i class="bar"><u style="--w:${Math.max(3, 100 * r.all / mx)}"></u></i>`}${r.chip ? `<em>${esc(r.chip)}</em>` : ''}</button></li>`; }).join('')}</ul>` : sub('WHO COULD DO IT')}${w.cant.map(([n, t]) => `<p class="sc-not">${ic('no')}<span><b>Not ${esc(n)}.</b> ${esc(t)}</span></p>`).join('')}${w.why ? `<p class="sc-why">${esc(w.why)}</p>` : ''}`;
  }
  const home = f => f.by ? `<p class="sc-home">${ic('who')}<span><b>${f.on ? 'Under way' : 'Send ' + esc(f.by[0])}</b><small>${f.by[1] ? `It stays there ${about(f.by[1])}` : 'It has to go there'}</small></span></p>`
    : f.k === 'proj' && f.lab != null ? `<p class="sc-home">${res(f.cost[0], 'l')}<span><b>${f.on ? 'Your labs are on it' : 'Your labs do it'}</b><small>${num(f.cost[1])} research, ${about(f.lab)}. Your ${f.cost[0].replace('_research', '')} research waits until it is done</small></span></p>`
    : f.k === 'act' && f.cost ? `<p class="sc-home">${res(f.cost[0], 'l')}<span><b>${num(f.cost[1])} astral threads</b><small>${esc(f.note || 'You have enough')}</small></span></p>` : '';
  const laterRow = f => { const w = whoOf(f); return f.st === 'unlock' && w.why ? `<p class="sc-home">${ic('clock')}<span><b>How long</b><small>${esc(w.why)}</small></span></p>` : ''; };
  function fast(f) {
    const l = whoOf(f).fast || []; if (l.length < 2) return '';
    const mx = Math.max(...l.map(r => r.v));
    return sub('WHEN WOULD IT BE DONE?') + `<ul class="sc-fa"><li class="hd"><span></span><em>Takes</em><em>Done</em></li>${l.map(r => `<li class="${r.k}">${ic(r.k === 'y' ? 'ok' : r.k === 'n' ? 'no' : 'clock')}<span><b>${esc(r.n)}</b><small>${esc(r.s)}</small></span><em>${per(r.v)}</em><em>${r.y}</em><i><u style="--p:${100 * r.v / mx}"></u></i></li>`).join('')}</ul>`;
  }
  const asks = f => f.pick && f.pick.length && f.st !== 'no' ? sub('WHEN IT ASKS') + `<ul class="sc-pick">${f.pick.map(([t, g, y]) => `<li class="${y ? 'y' : 'n'}"><em>${y ? 'Take this' : 'Not this'}</em><b>${esc(t)}</b><small>${esc(g)}</small></li>`).join('')}</ul>` : '';
  const act = (t, s, c) => s ? `<p class="g-act"><span${c ? ` class="${c}"` : ''}>${t}</span>${esc(s)}</p>` : '';
  function findCard(f) {
    const g = goalOf(f), own = f.pays[0] && g && g.t === f.pays[0].t, rest = own ? f.pays.slice(1) : f.pays, maybe = rest.filter(p => p.o), sure = rest.filter(p => !p.o);
    const goal = g ? `<div class="sc-goal">${f.ri || f.road && f.road.ri && f.k === 'dig' ? relic(f.road && f.road.ri || f.ri) : f.icon ? pic(f) : `<span class="gi">${res(g.i, 'l')}</span>`}<span><small>${f.st === 'no' ? 'It would have been' : 'The prize'}</small><b>${esc(g.t)}</b>${g.s ? `<em>${esc(g.s)}</em>` : ''}</span></div>` : '';
    return `<div class="ttl"><span>${KIND[f.k][0].toUpperCase()}</span></div><div class="ttr">${ST[f.st]}</div><div class="sc-rec">${goal}${act('Can’t', f.why, 'sc-no')}${act('Soon', f.soon)}${trapBox(f)}${road(f)}${sub(f.road && f.road.s.length > 1 && f.st !== 'no' ? 'THIS STEP: ' + esc(f.n.toUpperCase()) : esc(f.n.toUpperCase()))}<p class="sc-wh">${where(f)}${f.stages ? ` · ${f.stages[0]} of ${f.stages[1]} ${f.stages[1] === 1 ? 'stage' : 'stages'} left` : ''}</p><p class="g-one">${esc(f.line)}</p>${sure.length ? sub(!own ? 'THIS PART PAYS' : f.pays[0].o ? 'AND ALWAYS' : 'AND') + pays(sure) : ''}${maybe.length ? sub(own && !sure.length || sure.length ? 'OTHER OUTCOMES' : 'IT CAN PAY') + pays(maybe) : ''}${f.st === 'now' ? whoRows(f) : laterRow(f)}${f.ship || f.st !== 'now' ? '' : home(f)}${fast(f)}${asks(f)}${f.k === 'act' ? '' : act('Tip', f.note)}${f.sys == null ? '' : `<button class="g-link" data-go="${f.sys}">Everything in ${esc(X.sname(f.sys))} →</button>`}</div>${viaPlan ? BACK : ''}`;
  }
  const BACK = '<div class="g-fc-ct"><button data-open="plan">◀ THE PLAN</button></div>';

  // ------------------------------------------------------------------ the plan: the years run down, one column each
  const differ = () => D.crew.some(c => c.take.length);
  const sw = () => differ() ? `<div class="seg mini sc-sw" role="group" aria-label="The plan">${[['As you are', 0], ['With the best picks', 1]].map(([t, k]) => `<button data-tr="${k}" aria-pressed="${k === mode}" class="${k === mode ? 'on' : ''}">${t}</button>`).join('')}</div>` : '';
  /* time to height: even, but every block gets room for its name */
  function scale(lanes, room, wide) {
    const least = s => 26 + 14 * Math.min(4, Math.ceil(s.n.length / wide));
    const B = lanes.flatMap(l => l.s), end = Math.max(12, ...B.map(s => s.b)) + 3;
    const t = [...new Set([0, end, ...B.flatMap(s => [s.a, s.b])])].sort((a, b) => a - b), px = Math.min(6, Math.max(1.1, room / end)), h = t.slice(1).map((x, i) => (x - t[i]) * px);
    for (let k = 0; k < 4; k++) for (const s of B) {
      const i = t.indexOf(s.a), j = t.indexOf(s.b); let sum = 0; for (let n = i; n < j; n++) sum += h[n];
      const need = least(s); if (sum < need && sum > 0) for (let n = i; n < j; n++) h[n] *= need / sum;
    }
    const at = [0]; h.forEach((x, i) => at.push(at[i] + x));
    const y = m => { if (m >= end) return at[at.length - 1]; let i = 0; while (i < h.length - 1 && t[i + 1] <= m) i++; return Math.round(at[i] + h[i] * (m - t[i]) / (t[i + 1] - t[i] || 1)); };
    return {y, end, tall: Math.round(at[at.length - 1])};
  }
  function axis(z) {
    const years = z.end / 12, gap = years > 40 ? 5 : years > 16 ? 4 : years > 7 ? 2 : 1, o = []; let lowest = -20;
    for (let a = Math.ceil(D.t0); (a - D.t0) * 12 < z.end; a++) { if (a % gap) continue; const y = z.y((a - D.t0) * 12); if (y - lowest < 15) continue; lowest = y; o.push(`<span style="top:${y}px">${a}</span>`); }
    return `<div class="ax" style="height:${z.tall}px">${o.join('')}</div>`;
  }
  const hint = s => `${s.n}: ${s.part ? s.part + ', ' : ''}${s.part === 'starts it' ? '' : `done around ${T(s.b)}`}${s.pay && !s.part ? `. ${s.pay}` : ''}`;
  const block = (s, z) => { const y = z.y(s.a), h = Math.max(20, z.y(s.b) - y); return `<button class="sc-bk${s.part ? ' if' : ''}${s.f && s.f === hot ? ' on' : ''}" ${s.f ? `data-f="${esc(s.f)}"` : 'disabled'} style="top:${y}px;height:${h}px" title="${esc(hint(s))}">${s.img ? scene(s.img) : ''}<span class="ca"><b>${esc(s.n)}</b><small>${s.part ? s.part + (s.part === 'starts it' ? '' : ', ' + T(s.b)) : T(s.b)}</small></span></button>`; };
  const flags = (l, z) => l.ups.filter(([, m]) => m < z.end).map(([n, m]) => `<i class="sc-fl" style="top:${z.y(m)}px" title="Level ${n} around ${T(m)}">${n}</i>`).join('');
  const dies = (l, z) => l.old && l.old[1] < z.end ? `<span class="sc-old" style="top:${z.y(l.old[1])}px" title="From ${T(l.old[0])} on they can die of old age. Finished stages stay"><b>Likely dies around ${T(l.old[1])}</b></span>` : '';
  const cell = l => { const c = l.c, k = D.crew[c]; return `<button class="sc-nm" data-crew="${c}" title="Only ${esc(k.s)}"><i class="lv">${k.l}</i><b>${esc(k.s)}</b><small><em>Now</em>${esc(l.now[0])}</small></button>`; };
  const busy = () => plan().lanes.filter(l => l.s.length);
  function upright() {
    const all = busy(), L = all; if (!L.length) return empty('Nothing is open to them right now. Surveying teaches them, and finds them work.');
    if (all.length > 2) return all.map(inShort).join('');
    const z = scale(L, 640, L.length > 1 ? 13 : 30);
    return `<div class="sc-up" style="--n:${L.length}"><i></i>${L.map(cell).join('')}${axis(z)}${L.map(l => `<div class="tr" style="height:${z.tall}px">${l.s.map(s => block(s, z)).join('')}${dies(l, z)}${flags(l, z)}</div>`).join('')}</div>`;
  }
  /* three or more: columns would be too narrow to read, so each gets a list */
  const inShort = l => `<section class="sc-ls">${cell(l)}<ol>${l.s.slice(0, 8).map(s => `<li><button ${s.f ? `data-f="${esc(s.f)}"` : 'disabled'} class="${s.f && s.f === hot ? 'on' : ''}" title="${esc(hint(s))}"><span class="p">${s.img ? scene(s.img) : ''}</span><b>${esc(s.n)}</b><small>${s.part ? s.part : 'done'} ${s.part === 'starts it' ? '' : T(s.b)}</small></button></li>`).join('')}</ol>${l.s.length > 8 ? `<p class="sc-p">And ${l.s.length - 8} more: pick ${esc(D.crew[l.c].s)} above.</p>` : ''}</section>`;
  const goesOn = () => plan().on.map(t => `<p class="sc-mo">${esc(t)}</p>`).join('');
  const both = () => `${D.remember.length ? sub('REMEMBER') + `<ul class="sc-ul">${D.remember.map(([b, t]) => `<li><b>${esc(b)}</b> ${esc(t)}</li>`).join('')}</ul>` : ''}${D.shorter.length ? sub('MAKES EVERY DIG SHORTER') + `<ul class="sc-bo">${D.shorter.map(b => `<li class="${b.cut == null ? '' : 'far'}"><b>${esc(b.n)}</b><span>${b.cut == null ? 'Have it' : b.cut + '% shorter'}</span>${b.cut == null ? '' : `<i><u style="--p:${Math.min(100, 2.2 * b.cut)}"></u></i>`}<small>${b.cut == null ? '' : '<em>Not yet</em>'}${esc(b.s)}</small></li>`).join('')}</ul>` : ''}`;
  /* one scientist: their column, and beside it a note at each year that matters */
  function solo(c) {
    const k = D.crew[c], l = plan().lanes[c], z = scale([l], 620, innerWidth > 1500 ? 15 : 12), ups = new Map(l.ups);
    const N = [[0, 'now', 'Now', l.now[0], l.now[1], `<button class="sc-in" data-ship="${c}">Show it</button>`]];
    for (const t of k.take) { const m = ups.get(t.l); N.push([m == null ? null : m, 'tk', m == null ? '+' : t.l, t.n, `${m == null ? `From level ${t.l} on. ` : ''}${t.all ? 'Every dig you own' : 'Their own digs'}: ${t.cut}% shorter`, '']); }
    if (l.old && l.old[0] < z.end) N.push([l.old[0], 'old', k.old, `Likely dies around ${T(l.old[1])}`, plan().lanes.some(o => o.c !== c && (!o.old || o.old[1] > l.old[1])) ? 'Others carry on, and finished stages stay' : 'Finished stages stay for whoever comes next', '']);
    const notes = N.sort((a, b) => (a[0] == null ? 1e4 : a[0]) - (b[0] == null ? 1e4 : b[0])).map(([m, cls, i, a, b, x]) => `<li class="${cls}" data-y="${m == null ? 0 : z.y(m)}"><i>${i}</i><b>${esc(a)}</b><small>${esc(b)}</small>${x}</li>`).join('');
    if (!l.s.length) return `<p class="sc-p sc-me">${esc(k.n)}, ${k.age} years old. ${k.need ? `${num(k.need - k.xp)} more experience to level ${k.l + 1}` : 'The highest level there is'}.</p><p class="sc-home">${ic('who')}<span><b>${esc(l.now[0])}</b><small>${esc(l.now[1])}. <button class="sc-in" data-ship="${c}">Show it</button></small></span></p>${empty('Nothing is open to them right now. Surveying teaches them, and finds them work.')}${k.no.map(([a, b]) => `<p class="sc-p">${ic('no')} ${esc(a)}. ${esc(b)}.</p>`).join('')}`;
    return `<p class="sc-p sc-me">${esc(k.n)}, ${k.age} years old. ${k.need ? `${num(k.need - k.xp)} more experience to level ${k.l + 1}` : 'The highest level there is'}.</p><div class="sc-up sc-solo">${axis(z)}<div class="tr" style="height:${z.tall}px">${l.s.map(s => block(s, z)).join('')}</div><ol class="sc-nv" style="height:${z.tall}px">${notes}</ol></div>${k.no.map(([a, b]) => `<p class="sc-p">${ic('no')} ${esc(a)}. ${esc(b)}.</p>`).join('')}${k.take.length ? `<p class="sc-p">Traits only if the game offers them. The years in the plan ${mode ? 'count these in' : 'leave these out'}.</p>` : ''}`;
  }
  /* notes that would overlap move down */
  function settle() {
    const o = card.querySelector('.sc-nv'); if (!o) return;
    let low = 0; o.querySelectorAll('li').forEach(l => { const t = Math.max(low, +l.dataset.y); l.style.top = t + 'px'; low = t + l.offsetHeight + 11; });
    const h = Math.max(o.offsetHeight, low); o.parentElement.querySelectorAll('.ax,.tr,.sc-nv').forEach(x => { x.style.height = h + 'px'; });
  }
  function planCard() {
    const n = D.crew.length, one = n === 1 ? 0 : sel, last = Math.max(0, ...plan().lanes.flatMap(l => l.s.map(s => s.b)));
    const nav = n > 1 ? `<nav class="sc-tab" role="tablist" aria-label="Scientists">${[[null, n === 2 ? 'Both' : 'All']].concat(D.crew.map((c, i) => [i, c.s])).map(([i, t]) => `<button role="tab" data-who="${i == null ? '' : i}" aria-selected="${sel === i}" class="${sel === i ? 'on' : ''}">${esc(t)}</button>`).join('')}</nav>` : '';
    return `<div class="ttl"><span>THE PLAN</span></div>${last ? `<div class="ttr">${Math.floor(D.t0)} to ${T(last)}</div>` : ''}<div class="sc-rec">${nav}${sw()}${one == null ? upright() + goesOn() + both() : solo(one) + (n === 1 ? goesOn() + both() : '')}</div>`;
  }
  const shipCard = c => { const k = D.crew[c]; return `<div class="ttl"><span>${esc(k.s.toUpperCase())}</span></div><div class="sc-rec sc-sh"><p class="g-one"><b>${esc(k.ship[0])}.</b> ${esc(k.ship[1])}.</p></div>${BACK}`; };

  // ------------------------------------------------------------------ what is open, and the map under it
  const keep = () => { if (!from) from = back && performance.now() - backAt < 900 ? back : map.view; };
  const isOpen = () => !!card && !card.hidden && !!kind;
  function paint() {
    const r = card.querySelector('.sc-rec'), y = r ? r.scrollTop : 0, was = card.dataset.k, f = hot && by.get(hot);
    const now = kind + ':' + (kind === 'find' ? hot : kind === 'ship' ? sel : '');
    api.away();
    card.innerHTML = (kind === 'find' ? findCard(f) : kind === 'ship' ? shipCard(sel) : planCard()) + '<button class="g-x" data-x aria-label="Close" title="Close (Esc)"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg></button>';
    card.className = 'box sc-card' + (kind === 'ship' ? ' slim' : ''); card.setAttribute('aria-label', kind === 'find' ? f.n : kind === 'ship' ? 'Ship' : 'The plan for your scientists'); card.hidden = false; card.dataset.k = now;
    settle(); if (was === now) card.querySelector('.sc-rec').scrollTop = y;
  }
  const light = () => { box.querySelectorAll('.sc-row').forEach(x => x.classList.toggle('on', x.dataset.r === hot)); const dr = box.querySelector('.sc-door'); if (dr) dr.classList.toggle('on', kind === 'plan'); };
  const around = i => [i].concat((d.adj.get(i) || []).map(x => x[0]));
  const close = i => { map.fit([i, i], {max: 7, min: 1}); };   // named twice: always brings it to the middle
  function fly(f) {
    if (f.sys == null || !d.sys.has(f.sys)) { map.show(null, true); return; }
    map.show({pins: [{sys: f.sys, label: f.k === 'rift' ? 'Rift' : f.n}], focus: around(f.sys)}, true); close(f.sys);
  }
  const TAB = f => D.prizes.some(p => p.f === f.id) && tab === 'prize' ? 'prize' : f.st;
  S.open = (id, still) => {
    const f = by.get(id); if (!f || !on) return;
    keep(); hot = id; if (kind !== 'find') viaPlan = kind === 'plan' || kind === 'ship' && viaPlan; kind = 'find';
    if (tab !== TAB(f)) { tab = TAB(f); draw(); } else light();
    if (!box.querySelector(`.sc-row[data-r="${CSS.escape(id)}"]`)) draw();
    paint(); if (still) map.show({pins: f.sys == null ? [] : [{sys: f.sys, label: f.n}], focus: f.sys == null ? null : around(f.sys)}, true); else fly(f);
    const li = box.querySelector(`.sc-row[data-r="${CSS.escape(id)}"], [data-f="${CSS.escape(id)}"]`); if (li) li.scrollIntoView({block: 'nearest', behavior: 'smooth'});
  };
  function openPlan(c, still) {
    keep(); hot = null; kind = 'plan'; viaPlan = false; if (c !== undefined) sel = c;
    paint(); light();
    const l = [...new Set(busy().flatMap(x => x.s).map(s => s.f && by.get(s.f)).filter(f => f && f.sys != null && d.sys.has(f.sys)).map(f => f.sys))];
    map.show(l.length ? {pins: l.map(i => ({sys: i, label: ''})), focus: l} : null, true); if (l.length && !still) map.fit(l, {pad: 60, max: 5});
  }
  function openShip(c) {
    const k = D.crew[c]; keep(); hot = null; kind = 'ship'; sel = c; viaPlan = true; paint(); light();
    if (k.sys != null && d.sys.has(k.sys)) { map.show({pins: [{sys: k.sys, label: k.pin}], focus: [k.sys]}, true); close(k.sys); }
  }
  /* the whole trip of one scientist */
  function way(f, r) {
    card.querySelectorAll('[data-way]').forEach(x => x.classList.toggle('sel', +x.dataset.way === r.c));
    if (r.path.length < 2) return fly(f);
    map.show({pins: [{sys: f.sys, label: f.n}, {sys: r.path[0], label: D.crew[r.c].pin}], focus: r.path, route: {path: r.path, to: f.sys, fights: []}}, true); map.fit(r.path, {pad: 70, max: 6});
  }
  /* closing puts the map back exactly where it was before the first click, however many finds were opened in between */
  S.shut = quiet => {
    if (!isOpen()) return false;
    card.hidden = true; card.innerHTML = ''; hot = null; kind = null; viaPlan = false; if (on && box) light();
    if (!quiet) { map.clear(); if (from) { back = from; backAt = performance.now(); map.to(from); } }
    from = null; return true;
  };
  S.inset = () => isOpen() ? {r: card.offsetWidth + 34, b: 0} : null;

  // ------------------------------------------------------------------ the layer
  function draw() { box.innerHTML = tabs() + door() + lists[tab](); }
  const redraw = () => { const y = box.scrollTop; draw(); box.scrollTop = y; };
  function hit(e) {
    const g = s => e.target.closest(s), t = g('[data-tr]'), w = g('[data-who]'), c = g('[data-crew]'), s = g('[data-ship]'), o = g('[data-open]'), f = g('[data-f]'), y = g('[data-way]'), m = g('[data-more]'), b = g('[data-tab]');
    if (t) { if (mode !== +t.dataset.tr) { mode = +t.dataset.tr; redraw(); if (isOpen()) paint(); } return; }
    if (b) { tab = b.dataset.tab; S.shut(); draw(); box.scrollTop = 0; for (let p = box; p && !p.classList.contains('wm'); p = p.parentElement) p.scrollTop = 0; map.show(null, true); return; }
    if (m) { more.add(m.dataset.more); return redraw(); }
    if (w) { sel = w.dataset.who === '' ? null : +w.dataset.who; return paint(); }
    if (c) { sel = +c.dataset.crew; return kind === 'plan' ? paint() : openPlan(sel); }
    if (s) return openShip(+s.dataset.ship);
    if (o) return openPlan(kind === 'ship' ? sel : undefined);
    if (y) return way(by.get(hot), whoOf(by.get(hot)).rows.find(r => r.c === +y.dataset.way));
    if (f) return S.open(f.dataset.f);
    return 'unhandled';
  }
  function use(data) { if (d === data) return; d = data; D = data.sci; by = new Map(D.finds.map(f => [f.id, f])); hot = kind = sel = from = back = null; viaPlan = false; more = new Set(); if (mode && !differ()) mode = 0; }
  S.wire = (el, a) => {
    card = el; api = a;
    card.addEventListener('click', e => {
      if (e.target.closest('[data-x]')) return S.shut();
      const go = e.target.closest('[data-go]'); if (go) return api.openSys(+go.dataset.go);   // puts this card away, and brings it back
      hit(e);
    });
    // a picture this install doesn't have leaves no broken frame
    for (const el2 of [card]) el2.addEventListener('error', e => { if (e.target.tagName === 'IMG') e.target.classList.add('gone'); }, true);
  };
  S.mount = (b, m, data, arg) => {
    box = b; map = m; on = true; b.classList.add('sc-list');
    if (!b._scErr) { b._scErr = true; b.addEventListener('error', e => { if (e.target.tagName === 'IMG') e.target.classList.add('gone'); }, true); }
    if (!data.sci) { box.innerHTML = empty('Nothing about digs or anomalies could be read from your game files.'); map.clear(); return; }
    use(data); draw(); map.clear(); map.home(); map.show(null, true);
    box._h2 = hit;
    if (arg) requestAnimationFrame(() => on && box.isConnected && S.open(arg));
  };
  /* another layer: the map goes back first, unless it is gone itself */
  S.leave = gone => { if (!on) return; S.shut(gone); on = false; if (box) box.classList.remove('sc-list'); };
  /* a new save keeps what was open, when it is still there */
  S.state = () => on ? {tab, mode, hot, kind, sel, from, id: sel == null ? null : D.crew[sel].id} : null;
  S.again = s => {
    if (!s || !on || !D) return;
    tab = s.tab; mode = s.mode && differ() ? 1 : 0; const c = s.id == null ? null : D.crew.findIndex(k => k.id === s.id); sel = c >= 0 ? c : null; draw(); map.show(null, true); from = s.from;   // closing it goes back to where the map was before it was opened
    if (s.kind === 'find' && by.has(s.hot)) S.open(s.hot, true); else if (s.kind === 'plan') openPlan(undefined, true);
  };
  S.finds = data => data.sci ? data.sci.finds.filter(f => f.st !== 'no' || f.w > 1).map(f => ({n: f.n, sci: f.id, t: `${KIND[f.k][0]} · ${ST[f.st]}${f.sys != null ? ' · ' + X.sname(f.sys) : ''}`})) : [];
})();
