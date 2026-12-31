/* STATE WIRE views: overview, economy, planets (+ planet record window), military, research.
 * Same grids, ledgers and windows as the CM-6000 terminal; printed on the state wire's newsprint. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, H = MF.H, S = MF.S, $ = MF.$, $$ = MF.$$;
  const esc = A.esc, named = A.named;
  const RESEARCH = A.RESEARCH;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const emblem = () => A.emblem();
  const resIcon = H.res;
  const lvOfStab = s => A.stabLevel(s);
  const stabCh = lv => lv === 'critical' ? '▒' : lv === 'warning' ? '▓' : '█';
  const tech = k => window.TT ? TT.byKey.get(k) : null;
  const SG = {researched: '✓', researching: '◐', option: '◆', available: '○', locked: '▤', maybe_unavailable: '×'};
  MF.SG = SG;
  // a tech's state as a miniature of its node in the tree (wire.css .lgn); 'sm' for the small one in chips
  MF.techMark = (s, cls) => `<i class="lgn s-${s}${cls ? ' ' + cls : ''}" aria-hidden="true"><b class="sg">${SG[s] || ''}</b></i>`;

  // ======================================================================== OVERVIEW
  // the naval capacity tile opens how its maximum adds up
  const nvTile = e => e.naval
    ? ` data-act="overlay:naval" role="button" tabindex="0" title="How the maximum adds up"`
    : ` title="${e.naval_capacity_max == null ? 'Maximum ' + H.NF : ''}"`;

  // ---- naval capacity window: used against the maximum, and what makes the maximum
  MF.renderNaval = function () {
    const w = $('#w-naval'), e = (S.st.report.economy || {}), n = e.naval;
    if (!n) { w.innerHTML = `${MF.winTitle('MILITARY', 'NAVAL CAPACITY')}<div class="wb" data-autofocus tabindex="-1"><div class="empty">Not worked out for this save</div></div>`; return; }
    const used = e.naval_capacity_used, over = used != null && used > n.max;
    const pct = v => `${v > 0 ? '+' : v < 0 ? '−' : '±'}${A.num(Math.abs(v) * 100, 0)}%`;
    const add = v => `${v > 0 ? '+' : v < 0 ? '−' : '±'}${A.num(Math.abs(v), Math.abs(v) < 10 && v % 1 ? 1 : 0)}`;
    const counted = k => ['job', 'starbase_module', 'starbase_building', 'building', 'megastructure'].includes(k);
    const cnt = s => counted(s.kind) && s.count ? `<small>×${A.num(s.count, s.count % 1 ? 1 : 0)}</small>` : '';
    const why = s => s.kind === 'difficulty' && s.count < 1 ? ` title="${esc(`The AI's difficulty bonus grows over time: ${A.num(s.count * 100, 0)}% of it so far`)}"` : '';
    const flat = n.sources.filter(s => s.add && s.kind !== 'base' && s.kind !== 'federation_fleet');
    const mul = n.sources.filter(s => s.mult);
    const fed = n.sources.find(s => s.kind === 'federation_fleet');
    const mf = Math.max(...flat.map(s => Math.abs(s.add)), 1), mm = Math.max(...mul.map(s => Math.abs(s.mult)), 0.01);
    const rows = (list, val, m, fmt) => list.map(s => `<div class="row"${why(s)}><span class="nm" title="${esc(s.name)}">${esc(s.name)}${cnt(s)}</span>${H.bar(Math.abs(val(s)) / m, val(s) < 0 ? 'hot' : '')}<span class="v">${fmt(val(s))}</span></div>`).join('');
    const eq = [`<span><i>BASE</i>${A.num(n.base, 0)}</span>`, '+', `<span><i>ADDED</i>${A.num(n.add, 0)}</span>`, '×', `<span><i>BONUS</i>${A.num((1 + n.mult) * 100, 0)}%</span>`];
    if (n.galaxy_mult !== 1) eq.push('×', `<span><i>GALAXY</i>${A.num(n.galaxy_mult * 100, 0)}%</span>`);
    if (fed) eq.push('−', `<span title="${esc(fed.name)}"><i>FEDERATION</i>${A.num(-fed.add, 0)}</span>`);
    eq.push('=', `<b>${A.num(n.max, 0)}</b>`);
    const body = `<div class="nvh${over ? ' over' : ''}">
        <div class="ro"><b>${H.n(used)}<small>/ ${A.num(n.max, 0)}</small></b><span>${over ? 'Over the maximum' : 'Used of the maximum'}</span></div>
        ${H.bar(used != null ? used / n.max : 0, over ? 'hot' : '')}
      </div>
      <div class="nveq">${eq.join('')}</div>
      <div class="nvc">
        <section><div class="sub">ADDED<span class="r">${add(n.add)}</span></div><div class="cnt">${rows(flat, s => s.add, mf, add) || '<div class="empty">Nothing yet</div>'}</div></section>
        <section><div class="sub">BONUS<span class="r">${pct(n.mult)}</span></div><div class="cnt">${rows(mul, s => s.mult, mm, pct) || '<div class="empty">None</div>'}</div></section>
      </div>
      ${n.unknown.length ? `<div class="nvu" title="${esc(n.unknown.join('\n'))}">${n.unknown.length} more ${n.unknown.length === 1 ? 'bonus depends' : 'bonuses depend'} on things the save doesn't record, so ${n.unknown.length === 1 ? "it isn't" : "they aren't"} counted</div>` : ''}`;
    w.innerHTML = `${MF.winTitle('MILITARY', 'NAVAL CAPACITY', 'WORKED OUT FROM THE GAME FILES')}<div class="wb" data-autofocus tabindex="-1">${body}</div>`;
  };

  function overview(el, st) {
    const r = st.report, h = r.header, e = r.economy || {}, fl = r.fleets, pl = r.planets || [];
    const out = ['<div class="ov">'];

    // ---- dossier: identity + size
    const em = emblem();
    // a modded or new key the game files have no icon for keeps its place in the column
    const item = (cat, x) => x ? `<span class="it" title="${esc(x.name)}">${H.img(cat, x.key, 'ico') || '<i class="ico" aria-hidden="true"></i>'}<span>${esc(x.name)}</span></span>` : H.na();
    const cap = (u, m) => u == null ? H.na() : `${A.num(u, 0)}<small>/ ${m == null ? `<span class="na" title="${H.NF}">–</span>` : A.num(m, 0)}</small>`;
    const sbC = e.starbase_capacity_used, sbM = e.starbase_capacity_max, nvC = e.naval_capacity_used, nvM = e.naval_capacity_max;
    const fc = A.flagColors(), rgb = c => c ? `rgb(${c.join(',')})` : null;
    const bn = A.banner();
    const fstyle = `--f1:${rgb(fc[0]) || 'var(--acc)'};--f2:${rgb(fc[1]) || 'var(--ink)'}${bn ? `;background-image:url('${bn}')` : ''}`;
    out.push(`<section class="box dbl dos">${H.ttl('Empire', `<span title="In-game date">${esc(h.date || '–')}</span>`)}
      <div class="crest"><div class="flagban" style="${fstyle}" title="The empire's flag">${em ? `<img src="${em}" alt="Empire emblem">` : ''}</div><div class="ename">${esc(up(h.empire_name))}</div><div class="gov"><span class="stamp">${esc(up(named(h.government)))}</span></div></div>
      <dl class="kvi">
        <dt>AUTHORITY</dt><dd>${item('authority', h.authority)}</dd>
        <dt>ETHICS</dt><dd>${(h.ethics || []).map(x => item('ethics', x)).join('') || H.na()}</dd>
        <dt>CIVICS</dt><dd>${(h.civics || []).map(x => item('civics', x)).join('') || H.na()}</dd>
        <dt>ORIGIN</dt><dd>${item('origin', h.origin)}</dd>
        <dt>SPECIES</dt><dd><span class="it">${H.img('ui', 'species', 'ico')}<span>${esc(h.founder_species || '–')}</span></span></dd>
      </dl>
      <div class="size">
        <div class="ro"><b>${H.sh(e.empire_size)}</b><span>Empire size</span></div>
        <div class="ro"><b>${H.n(e.colonies)}</b><span>Colonies</span></div>
        <div class="ro"><b>${H.sh(e.total_pops != null ? e.total_pops : e.pops_sum_of_planets)}</b><span>Pops</span></div>
        ${outTile(r)}
        <div class="ro w"${nvTile(e)}><b>${cap(nvC, nvM)}</b><span>Naval capacity${e.naval ? ' ▸' : ''}</span>${nvM ? H.bar(nvC / nvM, nvC > nvM ? 'hot' : '') : ''}</div>
        <div class="ro w"><b>${cap(sbC, sbM)}</b><span>${h.nomadic ? 'Waystation' : 'Starbase'} capacity</span>${sbM ? H.bar(sbC / sbM, sbC > sbM ? 'hot' : '') : ''}</div>
      </div>
      ${r.galaxy ? `<button class="gsx" data-act="overlay:galaxy" title="Game setup (G)"><span>GAME SETUP</span><b>${esc(MF.galaxySummary(st) || '')}</b><i>▸</i></button>` : ''}
    </section>`);

    // ---- needs attention
    const al = A.alerts(st);
    const cnt = {critical: 0, serious: 0, warning: 0, info: 0};
    al.forEach(a => cnt[a.lv]++);
    const tgt = a => !a.target ? '' : a.target.view === 'planets' ? (a.target.ptab === 'people' ? 'PEOPLE ▸' : 'PLANET ▸') : a.target.view === 'economy' ? 'ECONOMY ▸' : up(a.target.view) + ' ▸';
    const sum = `<span class="sum">${['critical', 'serious', 'warning', 'info'].map(l => `<span class="${l}${cnt[l] ? ' has' : ''}" title="${cnt[l]} × ${H.LVG[l].toLowerCase()}">${H.lv(l)}<b>${cnt[l]}</b></span>`).join('')}</span>`;
    out.push(`<section class="box dbl att">${H.ttl('Needs attention', sum)}<div class="alist">${al.length ? al.map(a =>
      `<div class="al ${a.lv}"${a.act ? ` data-act="${esc(a.act)}" tabindex="0" role="button"` : ''} title="${esc(a.text + (a.why ? '\n' + a.why : '') + (a.more ? '\n\n' + a.more : ''))}">${H.lv(a.lv)}<span class="tx">${esc(a.text)}${a.why ? `<small>${esc(a.why)}</small>` : ''}</span><span class="to">${tgt(a)}</span></div>`).join('')
      : `<div class="al good">${H.lv('good')}<span class="tx">Nothing needs attention</span><span></span></div>`}</div></section>`);

    // ---- resources ledger
    const res = (e.resources || []).filter(x => !RESEARCH.includes(x.key) && (x.stockpile != null || x.net != null) && !MF.unusedRes(x));
    const wayCol = h.nomadic && e.waystations;
    out.push(`<section class="box res ledger${wayCol ? ' ways' : ''}">${H.ttl('Resources', '<a data-act="view:economy" href="#economy">ECONOMY ▸</a>')}
      <div class="hd"><span></span><span>RESOURCE</span><span>STOCK</span><span>A MONTH</span>${wayCol ? '<span title="About what your waystations gather a month. It comes on top: a ship brings it in">GATHERED</span>' : ''}</div>
      ${res.map(x => `<div class="row ${x.net + (x.gathers || 0) < 0 ? 'neg' : ''}" data-act="res:${esc(x.key)}" tabindex="0" role="button" title="${esc(`${x.name}\n${stkTxt(x)}\nIncome ${A.num(x.income)} · expenses ${A.num(x.expense)} a month\nNet ${A.signed(x.net, A.num)} (last month ${A.signed(x.net_last_month, A.num)})`)}">${resIcon(x.key, 'ico')}<span class="nm">${esc(x.name)}</span><span class="stk num">${stk(x)}</span><span class="net num">${H.sg(x.net)}</span>${wayCol ? `<span class="num gat">${x.gathers >= 0.05 ? '+' + A.short(x.gathers) : ''}</span>` : ''}</div>`).join('') || '<div class="empty">No resources recorded</div>'}
    </section>`);

    // ---- research now + military
    out.push('<div class="now">');
    out.push(`<section class="box rn-b">${H.ttl('Research now', '<a data-act="view:research" href="#research">RESEARCH ▸</a>')}<div class="rn">${st.next.areas.map(a => researchNow(st, a)).join('')}</div></section>`);
    if (fl) {
      const mil = [...fl.military].sort((a, b) => (b.power || 0) - (a.power || 0));
      const ships = mil.reduce((s, f) => s + (f.ship_total || 0), 0);
      const m = Math.max(...mil.map(f => f.power || 0), 1e-9);
      out.push(`<section class="box mil">${H.ttl('Military', '<a data-act="view:military" href="#military">FLEETS ▸</a>')}
        <div class="hero"><b>${H.sh(fl.total_military_power)}</b><span>TOTAL FLEET POWER<br>${mil.length} FLEETS · ${ships} SHIPS${fl.arkship_power > 0 ? ' · ARKSHIPS' : ''}</span></div>
        <div class="fl">${mil.slice(0, 5).map(f => `<div class="row" data-act="fleet:${f.id}" tabindex="0" role="button" title="${esc(f.name)}: power ${A.num(f.power)} · ${f.ship_total} ships"><span class="nm">${esc(f.name.replace(/^Strike Force /, 'SF '))}</span>${H.bar((f.power || 0) / m)}<span class="v">${H.sh(f.power)}</span></div>`).join('') || '<div class="empty">No military fleets</div>'}
        ${mil.length > 5 ? `<div class="faint" style="font-size:12px;margin-top:6px">+ ${mil.length - 5} more</div>` : ''}</div>
      </section>`);
    }
    out.push('</div>');

    // ---- colonies
    const cols = pl.map((p, i) => [p, i]).sort((a, b) => (b[0].pops || 0) - (a[0].pops || 0));
    out.push(`<section class="box col cols">${H.ttl('Colonies', `<a data-act="colonies" href="#planets">${pl.length} ▸</a>`)}
      <div class="hd"><span>COLONY</span><span>STABILITY</span><span></span><span>POPS</span></div>
      ${cols.map(([p, i]) => { const lv = lvOfStab(p.stability); return `<div class="row" data-act="planet:${i}" tabindex="0" role="button" title="${esc(p.name)} · stability ${A.num(p.stability)} · ${A.num(p.pops, 0)} pops"><span class="nm">${esc(p.name)}<small>${esc(up(named(p.designation)))}</small></span>${H.bar((p.stability || 0) / 100, lv === 'good' ? '' : 'hot', stabCh(lv))}<span class="v ${lv !== 'good' ? 'hot' : ''}">${H.n(p.stability)}</span><span class="v b1">${H.sh(p.pops)}</span></div>`; }).join('') || '<div class="empty">No colonies</div>'}
    </section>`);
    out.push('</div>');
    el.innerHTML = out.join('');
  }
  function researchNow(st, a) {
    const t = a.researching, rn = A.researchNet(st, a.area), tt = t && tech(t.key);
    const head = `<div class="ah">${resIcon(a.area + '_research')}${esc(up(a.name))}<span class="v" title="Research a month">${H.sg(rn)}<span class="faint"> a month</span></span></div>`;
    if (!t) return `<div class="ra">${head}<span class="ti none" style="width:44px;height:44px">!</span><div><div class="tname">NOTHING BEING RESEARCHED</div><div class="pt">Pick one of the offered techs in the game</div></div></div>`;
    return `<div class="ra" data-act="tech:${esc(t.key)}" tabindex="0" role="button" title="Open in the tech tree">${head}${H.ti(tt, 44)}<div><div class="tname">${esc(t.name)}</div><div class="pt" title="${esc(TT.costWhy(tt || t))}">${esc(TT.progressText(tt || t, rn))} · tier ${t.tier}</div></div></div>`;
  }

  // outposts, or a nomad's waystations: they own no systems, so they have no outposts
  const outTile = r => {
    const w = r.economy && r.economy.waystations;
    return r.header.nomadic ? `<div class="ro"${w ? ` title="${w.full} of them full of something"` : ''}><b>${w ? w.count : 0}</b><span>Waystations</span></div>`
      : `<div class="ro"><b>${r.starbases ? H.n(r.starbases.outpost_count) : H.na()}</b><span>Outposts</span></div>`;
  };

  // ======================================================================== ECONOMY
  // a nomad's energy and minerals sit in one store, the Operational Reserves
  const RESERVES = 'operational_reserves';
  const at = (m, k) => (k === RESERVES ? (m.energy || 0) + (m.minerals || 0) : m[k] || 0);
  const stk = x => x.pooled ? '<span class="dim" title="Kept in your Operational Reserves">·</span>' : H.sh(x.stockpile);
  const stkTxt = x => x.pooled ? 'Kept in your Operational Reserves' : `Stockpile ${A.num(x.stockpile)}${x.capacity ? ` of ${A.num(x.capacity)}` : ''}${x.level ? ` (${x.level.name})` : ''}`;
  /* What a nomad's waystations gather, and what they hold until a ship picks it up. The save's
     monthly figures leave both out, as the game's own do, so they get a box of their own. */
  function waiting(e, k, x) {
    const w = e.waystations;
    if (!w) return '';
    const gain = s => at(s.gathers, k), held = s => at(s.stock, k);
    const rows = w.stations.filter(s => gain(s) >= 0.05 || held(s) >= 0.5).sort((a, b) => gain(b) - gain(a) || held(b) - held(a));
    const tot = at(w.total, k), m = Math.max(1e-9, ...rows.map(gain));
    const row = s => `<div class="row" title="${esc(s.system || '')}: about ${A.num(gain(s), 1)} a month, ${A.num(held(s), 0)} waiting"><span class="nm">${esc(s.system || '–')}</span>${H.bar(gain(s) / m)}<span class="v b1">${gain(s) >= 0.05 ? '+' + A.short(gain(s)) : '–'}</span><span class="v">${held(s) >= 0.5 ? A.short(held(s)) : '–'}</span></div>`;
    return `<section class="box way">${H.ttl('Your waystations', `<span title="About what they gather a month, together">${H.sg(at(w.gathers, k))}</span>`)}
      ${rows.length ? `<div class="bars"><div class="row hd"><span></span><span></span><span>A MONTH</span><span>WAITING</span></div>${rows.slice(0, 8).map(row).join('')}${rows.length > 8 ? `<details class="cgrp" style="border:0"><summary><b>${rows.length - 8} MORE</b><span>${H.sg(rows.slice(8).reduce((s, r) => s + gain(r), 0))}</span></summary>${rows.slice(8).map(row).join('')}</details>` : ''}</div>`
        : `<div class="empty">None gathers ${esc((x.name || 'this').toLowerCase())}</div>`}
      <div class="note">${tot >= 0.5 ? `${A.short(tot)} waiting in all. ` : ''}What they gather is worked out from the game's rules. It isn't in the monthly figures: an arkship or logistic ship brings it in.${w.full ? ` ${w.full === w.count ? 'All' : w.full} of your waystations ${w.full === 1 ? 'is' : 'are'} full of something, which stops piling up.` : ''}</div>
    </section>`;
  }
  const GROUPS = [['BASIC', k => !RESEARCH.includes(k) && [RESERVES, 'energy', 'minerals', 'food', 'consumer_goods', 'alloys', 'influence', 'unity', 'trade'].includes(k)], ['RESEARCH', k => RESEARCH.includes(k)], ['STRATEGIC', () => true]];
  function economy(el, st) {
    const e = st.report.economy;
    if (!e) { el.innerHTML = '<div class="temp">NO ECONOMY DATA IN THIS SAVE.</div>'; return; }
    const res = MF.resList();
    if (!res.some(x => x.key === S.res) && res.length) S.res = res[0].key;
    const x = res.find(r => r.key === S.res) || {};
    const k = x.key;
    const out = ['<div class="ec">'];
    // selector
    const seen = new Set();
    const sel = GROUPS.map(([g, f]) => {
      const items = res.filter(r => !seen.has(r.key) && f(r.key));
      items.forEach(r => seen.add(r.key));
      return items.length ? `<div class="grp">${g}</div>` + items.map(r => `<div class="row ${r.key === k ? 'on' : ''}" data-act="res:${esc(r.key)}" tabindex="0" role="button" aria-pressed="${r.key === k}">${resIcon(r.key, 'ico')}<span class="nm">${esc(r.name)}</span><span class="v">${r.stockpile == null && RESEARCH.includes(r.key) ? '' : stk(r)}<span>${H.sg(r.net)}</span></span></div>`).join('') : '';
    }).join('');
    out.push(`<section class="box sel">${H.ttl('Resources', `${res.length}`)}<div class="rsel">${sel}</div></section>`);
    // readout
    const mx = Math.max(x.income || 0, x.expense || 0, 1e-9);
    out.push(`<section class="box dbl rd">
      <div class="who">${H.img('resources', k, '', x.name)}<div><b>${esc(up(x.name))}</b><span>MONTHLY FLOW · ${esc(st.report.header.date)}</span></div></div>
      <div style="flex:1;min-width:220px;display:flex;flex-direction:column;gap:4px;max-width:420px">
        <div class="row" style="grid-template-columns:9ch minmax(0,1fr) 8ch;padding:1px 0;margin:0" title="Income ${A.num(x.income, 2)} a month"><span class="dim" style="font-size:12px;letter-spacing:.1em">INCOME</span>${H.bar((x.income || 0) / mx)}<span class="v b1">${H.sh(x.income)}</span></div>
        <div class="row" style="grid-template-columns:9ch minmax(0,1fr) 8ch;padding:1px 0;margin:0" title="Expenses ${A.num(x.expense, 2)} a month"><span class="dim" style="font-size:12px;letter-spacing:.1em">EXPENSES</span>${H.bar((x.expense || 0) / mx, '', '▓')}<span class="v b1">${H.sh(x.expense)}</span></div>
      </div>
      <div class="ros">
        ${x.pooled || x.stockpile == null && RESEARCH.includes(k) ? '' : `<div class="ro" title="${esc(stkTxt(x))}"><b>${H.sh(x.stockpile)}${x.capacity ? `<small>/ ${A.short(x.capacity)}</small>` : ''}</b><span>${x.level ? 'Stored · ' + esc(x.level.name) : 'Stockpile'}</span></div>`}
        <div class="ro key" title="${A.num(x.net, 2)}"><b>${H.sg(x.net)}</b><span>Net a month</span></div>
        <div class="ro" title="${A.num(x.net_last_month, 2)}"><b>${H.sg(x.net_last_month)}</b><span>Net last month</span></div>
        ${x.gathers ? `<div class="ro" title="Worked out from the game's rules. It isn't in the monthly figures: a ship brings it in"><b>${H.sg(x.gathers)}</b><span>Waystations, est.</span></div>` : ''}
      </div>
    </section>`);
    // sources / sinks
    const src = list => (list || []).filter(s => s.amounts && at(s.amounts, k)).map(s => ({label: s.name, value: at(s.amounts, k)})).sort((a, b) => b.value - a.value);
    const noBudget = e.budget_found === false ? `<div class="empty">Budget <span class="na" title="${H.NF}">${H.NF}</span></div>` : null;
    const barList = (rows, ch, empty) => {
      if (!rows.length) return `<div class="empty">${empty}</div>`;
      const m = Math.max(...rows.map(r => Math.abs(r.value)), 1e-9);
      const one = r => `<div class="row" title="${esc(r.label)}: ${A.num(r.value, 2)} a month"><span class="nm">${esc(r.label)}</span>${H.bar(Math.abs(r.value) / m, '', ch)}<span class="v b1">${H.sh(r.value)}</span></div>`;
      const head = rows.slice(0, 12).map(one).join('');
      const rest = rows.slice(12);
      return `<div class="bars">${head}${rest.length ? `<details class="cgrp" style="border:0"><summary><b>${rest.length} MORE</b><span>${H.sh(rest.reduce((s, r) => s + r.value, 0))}</span></summary>${rest.map(one).join('')}</details>` : ''}</div>`;
    };
    const inc = src(e.income_sources), exp = src(e.expense_sources);
    out.push('<div class="c2">');
    out.push(`<section class="box src">${H.ttl('Where it comes from', `█ ${inc.length}`)}${noBudget || barList(inc, '█', 'No income')}</section>`);
    out.push(waiting(e, k, x), megaFlow(st, k, x), '</div>');
    out.push('<div class="c3">');
    out.push(`<section class="box snk">${H.ttl('Where it goes', `▓ ${exp.length}`)}${noBudget || barList(exp, '▓', 'No expenses')}</section>`);
    const [edBox, empBox] = edicts(e, st.report);
    out.push(edBox, '</div>');
    // by colony
    const pl = st.report.planets || [];
    const byCol = (e.colony_production || []).map(c => ({c, v: at(c.net || {}, k), i: pl.findIndex(p => p.name === c.name)})).filter(c => c.v).sort((a, b) => b.v - a.v);
    const bm = Math.max(...byCol.map(c => Math.abs(c.v)), 1e-9);
    out.push('<div class="c4">');
    out.push(`<section class="box bycol dvb">${H.ttl('By colony · net', `${byCol.length}`)}<div class="bars">${byCol.map(({c, v, i}) => `<div class="row"${i >= 0 ? ` data-act="planet:${i}" tabindex="0" role="button"` : ''} title="${esc(c.name)}: ${A.signed(v, n => A.num(n, 2))} a month"><span class="nm">${esc(c.name)}</span>${H.dv(v, bm)}<span class="v">${H.sg(v)}</span></div>`).join('') || '<div class="empty">No colony produces or uses this</div>'}</div></section>`, empBox, '</div>');
    // megastructures, policies, edicts + stats
    out.push(policies(e));
    out.push('</div>');
    el.innerHTML = out.join('');
  }
  // what your megastructures add to (and cost of) the selected resource; the output is booked
  // by the game under Mining Deposits, the upkeep under Megastructures
  function megaFlow(st, k, x) {
    const m = st.report.megastructures, e = st.report.economy;
    if (!m) return '';
    const rows = [];
    for (const o of m.owned) {
      const g = at(o.deposit_output || {}, k), u = at(o.upkeep || {}, k);
      if (g) rows.push({o, v: g});
      if (u) rows.push({o, v: -u});
      // a nomad's furnace: what the waystation there stores isn't in the month's income
      const s = at(o.stored || {}, k);
      if (s) rows.push({o, v: s, stored: true});
    }
    rows.sort((a, b) => b.v - a.v);
    const mining = ((e.income_sources || []).find(s => s.key === 'orbital_mining_deposits') || {amounts: {}}).amounts[k];
    const gsum = rows.filter(r => r.v > 0 && !r.stored).reduce((s, r) => s + r.v, 0), usum = -rows.filter(r => r.v < 0).reduce((s, r) => s + r.v, 0);
    const mx = Math.max(1e-9, ...rows.map(r => Math.abs(r.v)));
    return `<section class="box meg">${H.ttl('Megastructures', '<a data-act="view:megastructures" href="#megastructures">ALL ▸</a>')}
      ${rows.length ? `<div class="bars mgf">${rows.map(r => `<div class="row" title="${esc(named(r.o.kind))}: ${r.stored ? 'about ' + A.num(r.v, 1) + " a month into the waystation there, by the game's rules" : r.v > 0 ? '+' + A.num(r.v, 1) + ' a month through its deposits' : A.num(-r.v, 1) + ' upkeep a month'}"><span class="nm">${esc(named(r.o.kind))}<small>${esc(r.o.system || '')}${r.stored ? ' · waystation' : ''}</small></span>${H.bar(Math.abs(r.v) / mx, '', r.v > 0 ? '█' : '▓')}<span class="v b1">${r.v > 0 ? '+' : '−'}${A.short(Math.abs(r.v))}</span></div>`).join('')}</div>
        ${gsum ? `<div class="note">+${A.short(gsum)}${mining ? ` of the ${A.short(mining)} under Mining Deposits` : ''} comes from your megastructures: the game books their output there.</div>` : ''}
        ${usum ? `<div class="note">Their upkeep, ${A.short(usum)} a month, is under Megastructures in Where it goes.</div>` : ''}`
      : `<div class="empty">Your megastructures make and cost no ${esc(x.name || 'of this')}</div>`}
    </section>`;
  }
  function policies(e) {
    if (!e.policies) return `<section class="box pol">${H.ttl('Policies')}<div class="empty">Turned off in export.toml</div></section>`;
    return `<section class="box pol">${H.ttl('Policies', `${e.policies.length}`)}<div class="pl">${e.policies.map(p => `<div class="pi" title="${esc(named(p.policy))}: ${esc(named(p.selected))}"><span>${esc(named(p.policy))}</span><b>${esc(named(p.selected))}</b></div>`).join('')}</div></section>`;
  }
  function edicts(e, r) {
    let ed = '';
    if (e.edicts) ed = `<section class="box edi">${H.ttl('Edicts', `${e.edicts.length} ACTIVE`)}${e.edicts.length ? e.edicts.map(x => `<div class="ed"><b>${esc(named(x.edict))}</b><span>${x.perpetual ? 'PERPETUAL' : x.end_date ? 'UNTIL ' + esc(x.end_date) : `END <span class="na" title="${H.NF}">–</span>`}</span><small>SINCE ${esc(x.start_date || '–')}</small></div>`).join('') : '<div class="empty">None active</div>'}</section>`;
    const cap = (u, m) => u == null ? H.na() : `${A.num(u, 0)}<small>/ ${m == null ? `<span class="na" title="${H.NF}">–</span>` : A.num(m, 0)}</small>`;
    const os = A.countNamed(e.orbital_stations || []);
    const om = Math.max(...os.map(o => o.count), 1);
    const emp = `<section class="box emp">${H.ttl('Empire')}<div class="stg">
      <div class="ro"><b>${H.sh(e.empire_size)}</b><span>Empire size</span></div>
      <div class="ro"><b>${H.n(e.colonies)}</b><span>Colonies</span></div>
      <div class="ro"><b>${H.sh(e.total_pops != null ? e.total_pops : e.pops_sum_of_planets)}</b><span>Pops</span></div>
      ${outTile(r)}
      <div class="ro"${nvTile(e)}><b>${cap(e.naval_capacity_used, e.naval_capacity_max)}</b><span>Naval cap.${e.naval ? ' ▸' : ''}</span></div>
      <div class="ro"><b>${cap(e.starbase_capacity_used, e.starbase_capacity_max)}</b><span>${r.header.nomadic ? 'Waystation' : 'Starbase'} cap.</span></div>
    </div>${os.length ? `<div class="sub">ORBITAL STATIONS</div><div class="cnt">${os.map(o => `<div class="row"><span class="nm" style="color:var(--t2)">${esc(o.name)}</span>${H.bar(o.count / om)}<span class="v b1">${A.num(o.count, 0)}</span></div>`).join('')}</div>` : ''}</section>`;
    return [ed, emp];
  }

  // ======================================================================== PLANETS
  const SORTS = {
    pops: (a, b) => (b[0].pops || 0) - (a[0].pops || 0),
    stability: (a, b) => (a[0].stability ?? 999) - (b[0].stability ?? 999),
    name: (a, b) => a[0].name.localeCompare(b[0].name)
  };
  S.psort = SORTS[MF.LS.psort] ? MF.LS.psort : 'pops';
  S.pq = '';
  const sortedPlanets = st => (st.report.planets || []).map((p, i) => [p, i]).sort(SORTS[S.psort]);
  function warnings(p) {
    const w = [];
    if (p.free_housing != null && p.free_housing < 0) w.push(['serious', 'HOUSING −' + A.short(-p.free_housing), 'Housing short by ' + A.num(-p.free_housing)]);
    if (p.free_amenities != null && p.free_amenities < 0) w.push(['serious', 'AMENITIES −' + A.short(-p.free_amenities), 'Amenities short by ' + A.num(-p.free_amenities)]);
    if (p.unemployed > 0) w.push(['warning', A.short(p.unemployed) + ' UNEMPLOYED', A.num(p.unemployed, 0) + ' pops without a job (unemployed slaves and similar)']);
    if (p.purging > 0) w.push(['info', A.short(p.purging) + ' PURGED', A.num(p.purging, 0) + ' pops being purged']);
    return w;
  }
  function meterCell(label, used, total, bad, title) {
    if (total == null || used == null) return `<div class="mtr"><span>${H.na()}</span></div>`;
    return `<div class="mtr ${bad ? 'bad' : ''}" title="${esc(title || '')}">${H.bar(total ? used / total : 0, bad ? 'hot' : '', bad ? '▓' : '█')}<span>${A.short(used)} / ${A.short(total)}</span></div>`;
  }
  // People only has something to say with factions or ethics: not for a gestalt consciousness
  const hasPeople = st => {
    const P = st.report.people;
    return !!(P && MF.people && (P.factions.length || P.forming.length || P.ethics.length || P.politics));
  };
  // Planets has three pages: your colonies, new worlds inside your borders, and your people
  MF.setPtab = (t, quiet) => {
    if (S.ptab === t) return;
    S.ptab = t; MF.LS.ptab = t; MF.saveLS();
    if (S.view === 'planets') { MF.renderView('planets', true); if (!quiet) MF.writeHash(); } else S.stale.add('planets');
  };
  function ptabs(st) {
    const c = st.report.colonization, n = c ? c.best.length : 0;
    return `<div class="seg ptabs" role="tablist" aria-label="Planets page">
      <button role="tab" data-pt="colonies" class="${S.ptab === 'colonies' ? 'on' : ''}" aria-selected="${S.ptab === 'colonies'}">YOUR COLONIES <b>${(st.report.planets || []).length}</b></button>
      ${st.report.header.nomadic ? '' : `<button role="tab" data-pt="new" class="${S.ptab === 'new' ? 'on' : ''}" aria-selected="${S.ptab === 'new'}" title="Planets inside your borders you can settle or terraform">NEW WORLDS <b>${n}</b></button>`}
      ${hasPeople(st) ? `<button role="tab" data-pt="people" class="${S.ptab === 'people' ? 'on' : ''}" aria-selected="${S.ptab === 'people'}" title="Your factions: what is costing you approval and unity, and how to push your ethics">PEOPLE <b>${A.short(st.report.people.pops || 0)}</b></button>` : ''}</div>`;
  }
  function wirePtabs(el) {
    const t = $('.ptabs', el);
    if (t) t.addEventListener('click', e => { const b = e.target.closest('button[data-pt]'); if (b) MF.setPtab(b.dataset.pt); });
  }
  function planets(el, st) {
    // a save without pop data, a gestalt empire (or an old page script) has no People page
    // nomads can't settle planets, so they have no New worlds page
    if (S.ptab === 'people' && !hasPeople(st) || S.ptab === 'new' && st.report.header.nomadic) S.ptab = 'colonies';
    if (S.ptab === 'new') { el.innerHTML = `<div class="ptool">${ptabs(st)}</div>${MF.newWorlds(st)}`; wirePtabs(el); return; }
    if (S.ptab === 'people') { el.innerHTML = `<div class="ptool">${ptabs(st)}</div>${MF.people(st)}`; wirePtabs(el); MF.bindPeople(el); return; }
    const pl = sortedPlanets(st);
    if (!pl.length) { el.innerHTML = `<div class="ptool">${ptabs(st)}</div><div class="temp">NO COLONIES IN THIS SAVE.</div>`; wirePtabs(el); return; }
    const rows = pl.map(([p, i]) => {
      const lv = lvOfStab(p.stability), jt = A.jobsTotals(p), ca = A.catchAll(p);
      const prod = (p.production || []).filter(x => x.net > 0).sort((a, b) => b.net - a.net).slice(0, 3);
      const w = warnings(p);
      const thumb = H.url('planets', p.class && p.class.key);
      const hay = (p.name + ' ' + named(p.designation) + ' ' + named(p.class) + ' ' + (p.system || '')).toLowerCase();
      return `<tr data-act="planet:${i}" tabindex="0" data-hay="${esc(hay)}" title="Open the planet record">
        <td><div class="pn">${thumb ? `<img class="pimg" src="${thumb}" alt="">` : '<span class="pimg ph-none">◯</span>'}<div class="pt"><b>${esc(p.name)}</b><span><em>${esc(named(p.designation))}</em> · ${esc(named(p.class))}${p.size != null ? ' · ' + p.size : ''}${p.system ? ' · ' + esc(p.system) : ''}</span></div></div></td>
        <td class="v"><span class="big">${H.sh(p.pops)}</span></td>
        <td><div class="stab ${lv}" title="Stability ${A.num(p.stability)}"><b>${H.n(p.stability)}</b>${H.bar((p.stability || 0) / 100, lv === 'good' ? '' : 'hot', stabCh(lv))}</div></td>
        <td>${meterCell('Housing', p.housing_usage, p.total_housing, p.free_housing < 0, `Free housing ${A.num(p.free_housing)}`)}</td>
        <td>${meterCell('Amenities', p.amenities_usage, p.amenities, p.free_amenities < 0, `Free amenities ${A.num(p.free_amenities)}`)}</td>
        <td>${meterCell('Jobs', jt.filled, jt.avail, false, 'Jobs with a fixed number of positions: filled / available')}</td>
        <td class="c-ca ca" title="Pops in jobs without fixed positions">${ca.pops ? `<b>${A.short(ca.pops)}</b><span>${esc(ca.names.slice(0, 2).join(' / ') || 'catch-all jobs')}</span>` : '<span class="faint">none</span>'}</td>
        <td><div class="wn">${w.length ? w.map(([l, t, ti]) => `<span class="wi ${l}" title="${esc(ti)}">${H.g(l)}${esc(t)}</span>`).join('') : '<span class="faint" title="No housing, amenity or job shortfall">✓</span>'}</div></td>
        <td class="c-prod"><div class="prd">${prod.map(x => `<span title="${esc(x.name)} +${A.num(x.net, 2)} a month">${resIcon(x.key, '')}+${A.short(x.net)}</span>`).join('') || '<span class="faint">none</span>'}</div></td>
      </tr>`;
    }).join('');
    el.innerHTML = `<div class="ptool">${ptabs(st)}
        <label class="field"><span>FILTER</span><input id="pq" data-find placeholder="name, designation, class, system" value="${esc(S.pq)}" autocomplete="off" spellcheck="false" aria-label="Filter planets"></label>
        <div class="seg" id="psort" role="group" aria-label="Sort">${[['pops', 'MOST POPS'], ['stability', 'LOWEST STABILITY'], ['name', 'NAME']].map(([k, n]) => `<button data-s="${k}" class="${S.psort === k ? 'on' : ''}" aria-pressed="${S.psort === k}">${n}</button>`).join('')}</div>
        <div class="count"><b id="pcount">${pl.length}</b><span id="pcount2">COLONIES</span></div>
      </div>
      <table class="ptab"><colgroup><col style="width:24%"><col style="width:6%"><col style="width:12%"><col style="width:10%"><col style="width:10%"><col style="width:10%"><col class="c-ca" style="width:10%"><col style="width:9%"><col class="c-prod" style="width:13%"></colgroup>
      <thead><tr><th>COLONY</th><th class="r">POPS</th><th>STABILITY</th><th>HOUSING</th><th>AMENITIES</th><th>JOBS FILLED</th><th class="c-ca">CATCH-ALL</th><th>FLAGS</th><th class="c-prod">TOP OUTPUT A MONTH</th></tr></thead>
      <tbody id="pbody">${rows}</tbody></table>`;
    const q = $('#pq', el);
    const filter = () => {
      const v = q.value.trim().toLowerCase(); S.pq = q.value;
      let n = 0;
      $$('#pbody tr', el).forEach(tr => { const on = !v || tr.dataset.hay.includes(v); tr.classList.toggle('hide', !on); if (on) n++; });
      $('#pcount', el).textContent = n;
      $('#pcount2', el).textContent = n === pl.length ? 'COLONIES' : `OF ${pl.length} COLONIES`;
    };
    q.addEventListener('input', filter);
    q.addEventListener('keydown', e => { if (e.key === 'Enter') { const tr = $('#pbody tr:not(.hide)', el); if (tr) MF.act(tr.dataset.act); } if (e.key === 'Escape' && q.value) { e.stopPropagation(); q.value = ''; filter(); } });
    filter();
    wirePtabs(el);
    $('#psort', el).addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; S.psort = b.dataset.s; MF.LS.psort = S.psort; MF.saveLS(); MF.rerender(); });
  }

  // ---- planet record window
  function planetWin(i, refresh) {
    const st = S.st, p = (st.report.planets || [])[i];
    const w = $('#w-planet');
    if (!p) return;
    const order = sortedPlanets(st).map(x => x[1]), pos = order.indexOf(i);
    const lv = lvOfStab(p.stability);
    const art = A.planetArt(p);
    const ro = (v, l, bad, t) => `<div class="ro m ${bad ? 'bad' : ''}"${t ? ` title="${esc(t)}"` : ''}><b>${v}</b><span>${l}</span></div>`;
    // production
    const prod = (p.production || []).filter(x => x.net).sort((a, b) => b.net - a.net);
    const pm = Math.max(...prod.map(x => Math.abs(x.net)), 1e-9);
    const prodHtml = prod.length ? `<div class="bars dvb">${prod.map(x => `<div class="row" style="grid-template-columns:20px minmax(0,17ch) minmax(60px,1fr) 7ch" title="${esc(x.name)}: produces ${A.num(x.produces, 2)} · upkeep ${A.num(x.upkeep, 2)} · net ${A.signed(x.net, v => A.num(v, 2))}">${resIcon(x.key, 'ico s')}<span class="nm">${esc(x.name)}</span>${H.dv(x.net, pm)}<span class="v">${H.sg(x.net)}</span></div>`).join('')}</div>` : '<div class="empty">Nothing recorded</div>';
    // jobs
    const jobs = (p.jobs || []).filter(j => (j.filled || 0) > 0 || (!j.unlimited && (j.available || 0) > 0)).sort((a, b) => (b.filled || 0) - (a.filled || 0));
    const jobsHtml = jobs.length ? `<div class="bars jobs">${jobs.map(j => {
      const lim = !j.unlimited && j.limit != null && j.available != null && j.limit < j.available;
      const tip = `${j.job.name}: ${A.num(j.filled, 0)} filled${j.unlimited ? ' (no fixed positions)' : ` of ${A.num(j.available, 0)}${lim ? ', limited to ' + A.num(j.limit, 0) : ''}`}`;
      return `<div class="row" title="${esc(tip)}">${H.img('jobs', j.job.key, 'ico s') || '<span></span>'}<span class="nm">${esc(j.job.name)}${j.unlimited ? '<small>∞ NO FIXED POSITIONS</small>' : lim ? `<small>LIMITED TO ${A.short(j.limit)}</small>` : ''}</span>${j.unlimited ? `<span class="bb dimfill" aria-hidden="true"><i style="width:100%"></i></span>` : H.bar((j.filled || 0) / (j.available || 1))}<span class="v">${j.unlimited ? `<span class="inf">${A.short(j.filled)} ∞</span>` : `<span class="b1">${A.short(j.filled)}</span><span class="dim">/${A.short(j.available)}</span>`}</span></div>`;
    }).join('')}</div>` : '<div class="empty">No jobs recorded</div>';
    // pops by species + stratum
    const pg = [...(p.pop_groups || [])].sort((a, b) => b.size - a.size);
    const pgm = Math.max(...pg.map(g => g.size), 1e-9);
    const popsHtml = pg.length ? `<div class="pops"><div class="row" style="font-size:11px;letter-spacing:.12em;color:var(--t4);padding-bottom:4px"><span>SPECIES · STRATUM</span><span></span><span class="v">POPS</span><span class="v">HAPPY</span></div>${pg.map(g => `<div class="row" title="${esc(`${g.species}, ${named(g.stratum)}: ${A.num(g.size, 0)} pops, happiness ${g.happiness != null ? Math.round(g.happiness * 100) + '%' : g.stratum && g.stratum.key === 'pre_sapients' ? 'not tracked for pre-sapients' : H.NF}`)}"><span class="nm">${esc(g.species)} <span class="mt">· ${esc(named(g.stratum))}</span></span>${H.bar(g.size / pgm, '', '█')}<span class="v b1">${A.short(g.size)}</span><span class="v">${g.happiness != null ? Math.round(g.happiness * 100) + '%' : g.stratum && g.stratum.key === 'pre_sapients' ? '<span class="dim">–</span>' : H.na()}</span></div>`).join('')}</div>` : '';
    const spHtml = (p.species || []).length ? `<div class="spc">${p.species.map(s => { const hab = s.habitability_min; return `<div class="row" title="${esc(s.species)}: ${A.num(s.pops, 0)} pops"><span class="nm">${esc(s.species)}</span><span class="v b1">${A.short(s.pops)}</span>${hab != null ? H.bar(hab) : '<span></span>'}<span class="v">${hab != null ? Math.round(hab * 100) + (s.habitability_max !== hab && s.habitability_max != null ? '–' + Math.round(s.habitability_max * 100) : '') + '%' : H.na()}</span></div>`; }).join('')}</div>` : '';
    const bldg = b => { const im = H.img('buildings', b.key, ''); return im ? `<i title="${esc(b.name)}">${im}${esc(b.name)}</i>` : `<i class="tx" title="${esc(b.name)}">${esc(b.name)}</i>`; };
    const distHtml = (p.districts || []).length ? p.districts.map(d => `<div class="dist"><div class="dh">${H.img('districts', d.district && d.district.key, '')}<b>${esc(named(d.district))}</b><span>LEVEL ${d.level ?? '–'}${d.zone_slots ? ` · ${H.cells(d.zones_built || 0, d.zone_slots)} ${d.zones_built}/${d.zone_slots} ZONES` : ''}</span></div>${(d.zones || []).map(z => `<div class="zn"><span>${esc(z.zone ? z.zone.name : 'Empty')}</span><div class="bld">${z.buildings && z.buildings.length ? groupB(z.buildings).map(([b, n]) => bldg(n > 1 ? {...b, name: b.name + ' ×' + n} : b)).join('') : '<span class="faint">no buildings</span>'}</div></div>`).join('')}</div>`).join('')
      : (p.buildings || []).length ? `<div class="zn"><span>BUILDINGS</span><div class="bld">${groupB(p.buildings).map(([b, n]) => bldg(n > 1 ? {...b, name: b.name + ' ×' + n} : b)).join('')}</div></div>` : '<div class="empty">None recorded</div>';
    const cqHtml = (p.construction || []).length ? `<div class="cq">${p.construction.map(c => `<div class="it"><div class="hd"><b>${esc(c.item ? c.item.name || c.item : c.kind)}</b><span>${esc(up(c.kind || ''))}</span></div>${c.progress != null && c.progress_needed ? `${H.bar(c.progress / c.progress_needed)}<small>${A.num(c.progress, 0)} of ${A.num(c.progress_needed, 0)}</small>` : ''}</div>`).join('')}</div>` : '<div class="empty">Nothing queued</div>';

    w.innerHTML = `${MF.winTitle('CLASSIFIED', `PLANET RECORD · ${esc(up(p.name))}`, `${String(pos + 1).padStart(2, '0')} / ${String(order.length).padStart(2, '0')}`,
        '<button data-step="-1" title="Previous planet (←)">◀ PREV</button><button data-step="1" title="Next planet (→)">NEXT ▶</button>')}
      <div class="wb" tabindex="-1" data-autofocus><div class="pw">
        <div class="pc1">
          <div class="scene">${art ? `<img src="${art}" alt="${esc(named(p.class))}">` : '<div class="ph-none" style="width:100%;aspect-ratio:330/250">NO IMAGERY</div>'}<span class="corner c1"></span><span class="corner c2"></span><span class="corner c3"></span><span class="corner c4"></span><span class="cap">${esc(up(named(p.class)))}</span>${p.designation ? `<span class="stamp des">${esc(up(named(p.designation)))}</span>` : ''}</div>
          <div class="pid"><div class="pname">${esc(up(p.name))}</div>
            <dl class="kv2">${p.size != null ? `<dt>SIZE</dt><dd>${p.size}</dd>` : ''}<dt>SYSTEM</dt><dd>${esc(p.system || '–')}</dd><dt>GOVERNOR</dt><dd>${p.governor ? esc(p.governor) : '<span class="faint">none</span>'}</dd></dl></div>
          <div class="vit">
            ${ro(H.sh(p.pops), 'Pops')}
            ${ro(H.n(p.stability), 'Stability', lv !== 'good', 'Stability ' + A.num(p.stability))}
            ${ro(H.n(p.crime), 'Crime')}
            ${ro(H.sg(p.free_housing), 'Free housing', p.free_housing < 0)}
            ${ro(H.sg(p.free_amenities), 'Free amenities', p.free_amenities < 0)}
            ${ro(H.sh(p.unemployed), 'Unemployed', p.unemployed > 0)}
            ${p.purging > 0 ? ro(H.sh(p.purging), 'Being purged', false, A.num(p.purging, 0) + ' pops in the purge job') : ''}
          </div>
          ${spHtml ? `<section class="box">${H.ttl('Species', 'habitability')}${spHtml}</section>` : ''}
          <section class="box">${H.ttl('Construction')}${cqHtml}</section>
        </div>
        <div class="pc2">
          <section class="box">${H.ttl('Production · net a month', 'hover for produces / upkeep')}${prodHtml}</section>
          <section class="box" style="margin-top:26px">${H.ttl('Jobs', 'filled / available')}${jobsHtml}</section>
        </div>
        <div class="pc3">
          <div style="display:flex;flex-direction:column;gap:26px">
            ${popsHtml ? `<section class="box">${H.ttl('Pops')}${popsHtml}</section>` : ''}
          </div>
          <div style="display:flex;flex-direction:column;gap:26px">
            <section class="box">${H.ttl('Districts')}${distHtml}</section>
          </div>
        </div>
      </div></div>`;
    if (!refresh) { const b = $('.wb', w); if (b) b.scrollTop = 0; }
    $$('[data-step]', w).forEach(b => b.addEventListener('click', () => planetStep(+b.dataset.step)));
  }
  function groupB(list) {
    const m = new Map();
    for (const b of list) { const k = b.key; if (!m.has(k)) m.set(k, [b, 0]); m.get(k)[1]++; }
    return [...m.values()];
  }
  function planetStep(d) {
    if (S.planet == null) return;
    const order = sortedPlanets(S.st).map(x => x[1]);
    const pos = order.indexOf(S.planet);
    MF.openPlanet(order[(pos + d + order.length) % order.length]);
  }

  // ======================================================================== MILITARY
  // The War Ministry's order of battle (headline rail, ranked fleets, hull pips), set in the wire's panels.
  const rail = (title, sub, right) => `<header class="vh"><h1><span>${esc(title)}</span></h1>${sub ? `<span class="vs">${sub}</span>` : ''}<span class="vr"></span>${right ? `<div class="vx">${right}</div>` : ''}</header>`;
  // hull pips: one slanted block per ship, wider for heavier hulls; transports print hollow
  const HULL = {corvette: 1, frigate: 1, destroyer: 2, cruiser: 3, battleship: 4, titan: 5, colossus: 5, juggernaut: 5, transport: 0, defense_platform: 1};
  const pips = (key, n, cap) => { const c = HULL[key] == null ? 1 : HULL[key]; const k = Math.min(n, cap || 30); return `<span class="pips h${c}" aria-hidden="true">${'<i></i>'.repeat(k)}${n > k ? `<em>+${n - k}</em>` : ''}</span>`; };
  // what a fleet's ships carry: one row per design, opened for every module and the ships built to it.
  // The rows you open stay open when a new save comes in.
  const openDesigns = new Set();
  const fleetDesigns = f => (f.designs || []).length ? `<div class="fdes">${f.designs.map(d => {
    const id = [f.id, d.hull.key, d.name, d.fit.map(g => g.items.map(it => it.count + it.key))].join('|');
    return `<details class="dsn" data-fd="${esc(id)}"${openDesigns.has(id) ? ' open' : ''}><summary class="row"><span class="v b1">${d.ships.length}×</span><span class="nm">${esc(d.name)}</span><span class="mt">${esc(d.hull.name)}</span><span class="los">${H.loadout(d.fit)}</span></summary>
      <div class="dfit">${H.fit(d.fit)}<div class="fg"><span class="fgn">SHIPS</span><span class="fsh">${d.ships.map(esc).join(', ')}</span></div></div></details>`;
  }).join('')}</div>` : '';
  document.addEventListener('toggle', e => {
    const id = e.target.dataset && e.target.dataset.fd;
    if (id) openDesigns[e.target.open ? 'add' : 'delete'](id);
  }, true);
  function military(el, st) {
    const fl = st.report.fleets, sb = st.report.starbases, e = st.report.economy || {};
    const date = esc(st.report.header.date || '–');
    if (!fl && !sb) { el.innerHTML = '<div class="mi">' + rail('Military') + '<div class="temp">No fleet data in this save.</div></div>'; return; }
    const out = ['<div class="mi">'];
    const mil = fl ? [...fl.military].sort((a, b) => (b.power || 0) - (a.power || 0)) : [];
    const ships = mil.reduce((s, f) => s + (f.ship_total || 0), 0);
    const bases = sb ? sb.starbases.filter(s => !s.is_outpost) : [];
    const nomad = st.report.header.nomadic, arks = bases.filter(s => s.nomad === 'ark'), stock = new Map(((e.waystations || {}).stations || []).map(s => [s.system, s]));
    if (nomad) bases.sort((a, b) => (a.nomad !== 'ark') - (b.nomad !== 'ark'));
    const nvM = e.naval_capacity_max, nvC = e.naval_capacity_used;
    out.push(rail('Military', `Order of battle · <b>${date}</b>`, `<div class="tots">
      <div class="ro key"><b title="${fl ? A.num(fl.total_military_power, 0) + (fl.arkship_power > 0 ? `, ${A.num(fl.arkship_power, 0)} of it your arkships` : '') : ''}">${fl ? H.sh(fl.total_military_power) : H.na()}</b><span>Total fleet power</span></div>
      <div class="ro"><b>${mil.length}</b><span>Military fleets</span></div>
      <div class="ro"><b>${ships}</b><span>Warships</span></div>
      <div class="ro"${nvTile(e)}><b>${H.n(nvC)}<small>/ ${nvM == null ? `<span class="na" title="${H.NF}">–</span>` : A.num(nvM, 0)}</small></b><span>Naval capacity${e.naval ? ' ▸' : ''}</span>${nvM ? H.bar(nvC / nvM, nvC > nvM ? 'hot' : '') : ''}</div>
      ${nomad ? `<div class="ro"><b>${arks.length}</b><span>Arkships</span></div><div class="ro"><b>${bases.length - arks.length}</b><span>Waystations</span></div>` : `<div class="ro"><b>${sb ? bases.length : H.na()}</b><span>Starbases</span></div>
      <div class="ro"><b>${sb ? H.n(sb.outpost_count) : H.na()}</b><span>Outposts</span></div>`}
    </div>`));
    if (fl) {
      const m = Math.max(...mil.map(f => f.power || 0), 1e-9);
      const hulls = f => A.countNamed(f.ships).map(c => `<span class="hull" title="${c.count} × ${esc(c.name)}">${pips(c.key, c.count, 20)}<b>${c.count}</b> × ${esc(c.name)}</span>`).join('') || `<span class="hull">${f.ship_total} ships</span>`;
      out.push(`<section class="box dbl flt">${H.ttl('Military fleets', 'POWER')}${mil.length ? mil.map((f, i) => `<div class="fleet" data-fid="${f.id}" title="Power ${A.num(f.power)}">
          <span class="rank">${String(i + 1).padStart(2, '0')}</span>
          <div class="fh"><b>${esc(f.name)}</b></div>
          <span class="pw2">${H.sh(f.power)}</span>
          ${H.bar((f.power || 0) / m)}
          <div class="hulls">${hulls(f)}</div>
          <div class="meta3"><span class="loc ${f.location || f.destination ? '' : 'none'}"${!f.location && f.destination ? ` title="${esc('In transit to ' + f.destination)}"` : ''}>${f.location ? esc(f.location) : f.destination ? '→ ' + esc(f.destination) : H.na()}</span><span class="adm ${f.admiral ? '' : 'none'}">${f.admiral ? esc(f.admiral) : 'none'}</span><span class="ord ${f.order ? '' : 'none'}">${f.order ? esc(f.order) : 'idle'}</span></div>
          ${fleetDesigns(f)}
        </div>`).join('') : '<div class="empty">No military fleets</div>'}</section>`);
      // composition: hulls across all military fleets
      const comp = new Map();
      for (const f of mil) {
        for (const [k, n] of f.ships || []) {
          const key = k && k.key || String(k), c = comp.get(key) || {name: named(k), n: 0, f: 0, key};
          c.n += n; c.f += 1; comp.set(key, c);
        }
      }
      const cl = [...comp.values()].sort((a, b) => b.n - a.n);
      out.push('<div class="side">');
      // what a war would cost you, month by month (pace.js)
      if (window.PACE) out.push(PACE.warChest(st));
      if (cl.length) out.push(`<section class="box hul">${H.ttl('Hull composition', `${ships} SHIPS`)}<div class="hd"><span>HULL</span><span></span><span>SHIPS</span><span>FLEETS</span></div><div class="hgrid">${cl.map(c => `<div class="row" title="${c.n} × ${esc(c.name)} in ${c.f} fleet${c.f > 1 ? 's' : ''}"><span class="nm">${esc(c.name)}</span>${pips(c.key, c.n, 16)}<span class="v b1">${c.n}</span><span class="v">${c.f}</span></div>`).join('')}</div></section>`);
      const sta = A.countNamed(fl.stations || []);
      const sm = Math.max(...sta.map(s => s.count), 1);
      out.push(`<section class="box sta">${H.ttl('Stations', `${sta.reduce((s, x) => s + x.count, 0)}`)}<div class="cnt">${sta.map(s => `<div class="row"><span class="nm">${esc(nomad && s.key === 'shipclass_starbase' ? 'Arkships and waystations' : s.name)}</span>${H.bar(s.count / sm)}<span class="v b1">${A.num(s.count, 0)}</span></div>`).join('') || '<div class="empty">None</div>'}</div></section>`);
      const groups = new Map();
      for (const f of fl.civilian) { const k = named(f.ship_class); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(f); }
      out.push(`<section class="box civ">${H.ttl('Civilian fleets', `${fl.civilian.length}`)}${fl.civilian.length ? `<div class="hd"><span>SHIP</span><span>LOCATION</span><span>ORDER</span></div>` + [...groups].sort((a, b) => b[1].length - a[1].length).map(([k, fs]) => `<details class="cgrp" open><summary><b>${esc(up(k))}</b><span>×${fs.length}</span></summary>${fs.map(f => `<div class="cf"><span>${esc(f.name)}</span><span${!f.location && f.destination ? ` title="${esc('In transit to ' + f.destination)}"` : ''}>${f.location ? esc(f.location) : f.destination ? '→ ' + esc(f.destination) : H.na()}</span><span title="${esc(f.order || 'idle')}">${esc(f.order || 'idle')}</span></div>`).join('')}</details>`).join('') : '<div class="empty">None</div>'}</section>`);
      out.push('</div>');
    }
    if (sb) {
      const LV = {starbase_level_outpost: 0, starbase_level_starport: 1, starbase_level_starhold: 2, starbase_level_starfortress: 3, starbase_level_citadel: 4};
      const nomLv = k => { const m = /^starbase_level_(?:waystation|\w+_arkship)_(\d)$/.exec(k || ''); return m ? +m[1] : null; };
      const held = s => { const w = s.nomad === 'way' && stock.get(s.system), l = w ? Object.entries(w.stock).filter(([, v]) => v >= 0.5).sort((a, b) => b[1] - a[1]) : []; return w ? `<span class="wst${w.fill >= 1 ? ' full' : ''}">${l.map(([k, v]) => `<i title="${A.num(v, 0)} ${esc((st.report.res_names || {})[k] || k)} waiting to be collected">${resIcon(k, 'ico s')}${A.short(v)}</i>`).join('') || '<span class="faint">nothing waiting</span>'}</span>` : ''; };
      const chipsOf = (cat, list) => A.countNamed(list).map(c => { const im = H.img(cat, c.key, ''); return `<i${im ? '' : ' class="tx"'} title="${esc(c.name)}${c.count > 1 ? ' ×' + c.count : ''}">${im}${esc(c.name)}${c.count > 1 ? ` <b>×${c.count}</b>` : ''}</i>`; }).join('');
      out.push(`<section class="box sbs">${nomad ? H.ttl('Arkships and waystations', `${bases.length}`) : H.ttl('Starbases', `${bases.length} UPGRADED`)}${bases.length ? `<table class="sbt"><colgroup><col style="width:15%"><col style="width:14%"><col style="width:27%"><col style="width:27%"><col style="width:17%"></colgroup>
        <thead><tr><th>SYSTEM</th><th>LEVEL</th><th>MODULES</th><th>BUILDINGS</th><th>${nomad ? 'WAITING IN IT · BUILDING' : 'DEFENSE · BUILDING'}</th></tr></thead><tbody>
        ${bases.map(s => { const nl = s.nomad ? nomLv(s.level && s.level.key) : null, l = nl != null ? nl : LV[s.level && s.level.key]; return `<tr><td class="sys"><b>${esc(s.system)}</b></td>
          <td><div class="lvl">${l != null ? H.cells(l, nl != null ? 3 : 4) : ''}<span>${esc(named(s.level))}</span></div></td>
          <td><div class="mods">${s.modules.length ? chipsOf('starbase_modules', s.modules) : '<span class="faint">none</span>'}</div></td>
          <td><div class="mods">${s.buildings.length ? chipsOf('starbase_buildings', s.buildings) : '<span class="faint">none</span>'}</div></td>
          <td class="dfn">${s.nomad ? held(s) : s.defense_platforms ? `<b>${s.defense_platforms}</b> platforms · power <b>${A.short(s.defense_platform_power)}</b>` : '<span class="faint">no platforms</span>'}${s.construction && s.construction.length ? `<div class="hot">▸ ${s.construction.map(c => esc(c.item ? c.item.name || c.item : c.kind)).join(', ')}</div>` : ''}</td></tr>`; }).join('')}
        </tbody></table>` : '<div class="empty">No upgraded starbases</div>'}</section>`);
      if (sb.outpost_systems && sb.outpost_systems.length) out.push(`<details class="box out outs"><summary><span class="ol">OUTPOSTS</span><span class="os">${A.num(sb.outpost_count, 0)} systems · click to list</span></summary><div class="ls">${[...sb.outpost_systems].sort((a, b) => a.localeCompare(b)).map(n => `<span>${esc(n)}</span>`).join('')}</div></details>`);
    }
    out.push('</div>');
    el.innerHTML = out.join('');
  }

  // ======================================================================== RESEARCH
  function research(el, st) {
    const out = ['<div class="rs">'];
    // how you compare with empires your size, and what holds research back (pace.js)
    const P = window.PACE ? PACE.research(st) : null;
    st.next.areas.forEach((a, i) => {
      const rn = A.researchNet(st, a.area), t = a.researching, tt = t && tech(t.key);
      const row = (x, sub) => { const tx = tech(x.key); return `<div class="row" data-act="tech:${esc(x.key)}" tabindex="0" role="button" title="Open in the tech tree">${H.ti(tx, 28)}<span class="nm">${esc(x.name)}<small>${sub}</small></span><span class="mt">${tx ? SG[tx.state] || '' : ''}</span></div>`; };
      const flags = x => `T${x.tier}${x.rare ? ' · ◊ rare' : ''}${x.dangerous ? ' · ‼ dangerous' : ''}${x.cost != null ? ' · ' + A.num(TT.costFor(tech(x.key) || x), 0) + (TT.monthsFor(tech(x.key) || x, rn) != null ? ' · ' + TT.timeText(TT.monthsFor(tech(x.key) || x, rn)) : '') : ''}`;
      out.push(`<section class="box rarea" style="grid-area:a${i}">${H.ttl(a.name)}
        <div class="rh${P ? ' pc-rh' : ''}">${resIcon(a.area + '_research', '')}<div class="ro m"><b>${H.sg(rn)}</b><span>Research a month</span></div>${P ? P.head(a.area) : ''}<span class="ar ${a.auto_research ? 'on' : ''}">AUTO-RESEARCH ${a.auto_research ? 'ON' : 'OFF'}</span></div>${P ? P.lines(a.area) : ''}
        ${t ? `<div class="cur" data-act="tech:${esc(t.key)}" tabindex="0" role="button" title="Open in the tech tree">${H.ti(tt, 64)}<span class="lbl">RESEARCHING</span><b>${esc(t.name)}</b><span class="pt" title="${esc(TT.costWhy(tt || t))}">${esc(TT.progressText(tt || t, rn))} · tier ${t.tier}</span></div>`
          : `<div class="cur"><span class="ti none" style="width:64px;height:64px">!</span><span class="lbl">RESEARCHING</span><b>NOTHING</b><span class="pt">Pick one of the offered techs in the game</span></div>`}
        ${a.queued.length ? `<div class="sub">QUEUED NEXT<span class="r">${a.queued.length}</span></div><div class="tl">${a.queued.map(x => row(x, flags(x))).join('')}</div>` : ''}
        <div class="sub">◆ OFFERED NOW<span class="r">${a.options.length}</span></div><div class="tl">${a.options.length ? a.options.map(x => row(x, flags(x))).join('') : '<div class="empty">None recorded</div>'}</div>
        ${a.one_step.length ? `<div class="sub" title="Techs whose last missing requirement is being researched or offered now">OPENS UP NEXT<span class="r">${a.one_step.length}</span></div><div class="tl">${a.one_step.map(x => row(x, 'after ' + esc(x.via))).join('')}</div>` : ''}
      </section>`);
    });
    const rs = st.report.research, tr = st.report.traditions;
    if (tr) {
      out.push(`<section class="box tra">${H.ttl('Traditions', `${tr.trees.length} TREES`)}${tr.trees.map(t => {
        const n = t.picks.length, tot = t.total_in_tree;
        return `<div class="trow" title="${esc(t.picks.map(x => x.name).join(', '))}">${H.img('traditions', t.category && t.category.key, '') || '<span></span>'}<b>${esc(up(named(t.category)))}</b><span>${tot ? H.cells(n, tot) : ''} <span class="dim" style="margin-left:8px">${n}${tot ? '/' + tot : ''}</span></span><span class="pk">${t.picks.map(x => H.img('traditions', x.key, '', x.name)).join('')}</span></div>`;
      }).join('') || '<div class="empty">None adopted</div>'}
        ${tr.other_picks && tr.other_picks.length ? `<div class="sub">OTHER PICKS</div><div class="perks">${tr.other_picks.map(x => `<span class="perk">${H.img('traditions', x.key, '')}${esc(x.name)}</span>`).join('')}</div>` : ''}
        <div class="sub">ASCENSION PERKS<span class="r">${(tr.ascension_perks || []).length}</span></div><div class="perks">${(tr.ascension_perks || []).map(x => `<span class="perk">${H.img('perks', x.key, '')}${esc(x.name)}</span>`).join('') || '<span class="faint">None</span>'}</div>
      </section>`);
    }
    if (rs) {
      const rep = (rs.repeatable_levels || []).filter(Array.isArray);
      const kept = rs.stored_points || [];
      out.push(`<section class="box prg">${H.ttl('Progress')}<div class="stg">
          <div${P ? P.tile() : ' class="ro"'}><b>${H.n(rs.researched_count)}</b><span>Techs researched${P ? ' ' + P.stamp() : ''}</span></div>
          <div class="ro"><b>${rep.reduce((s, x) => s + x[1], 0)}</b><span>Repeatable levels</span></div>
          <div class="ro"><b>${A.short(kept.reduce((s, x) => s + (x[1] || 0), 0))}</b><span>Points kept</span></div>
        </div>${P ? P.progress() : ''}
        <div class="sub">POINTS KEPT IN UNFINISHED TECHS</div>${kept.length ? `<div class="tl">${kept.map(([t, n]) => { const tx = tech(t.key); return `<div class="row" data-act="tech:${esc(t.key)}" tabindex="0" role="button">${H.ti(tx, 28)}<span class="nm">${esc(t.name)}<small>${tx ? TT.STATES[tx.state].label : ''}</small></span><span class="v b1">${A.num(n, 0)}</span></div>`; }).join('')}</div>` : '<div class="empty">None</div>'}
        <div class="sub">REPEATABLES</div>${rep.length ? `<div class="tl">${rep.map(x => `<div class="row" data-act="tech:${esc(x[0].key)}" tabindex="0" role="button">${H.ti(tech(x[0].key), 28)}<span class="nm">${esc(x[0].name)}</span><span class="v b1">LV ${x[1]}</span></div>`).join('')}</div>` : '<div class="empty">No repeatable levels yet</div>'}
      </section>`);
    }
    out.push('</div>');
    el.innerHTML = out.join('');
  }

  MF.views.overview = {render: overview};
  MF.views.economy = {render: economy};
  MF.views.planets = {render: planets};
  MF.views.military = {render: military};
  MF.views.research = {render: research};
  MF.views.planetWin = planetWin;
  MF.views.planetStep = planetStep;
})();
