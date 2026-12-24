/* STATE WIRE: new worlds (Planets › New worlds), the Megastructures view and the game setup window.
 * Same newsprint panels and ledgers as the other views; all numbers come from the save and the
 * installed game files (see docs/save-format.md). */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, H = MF.H, S = MF.S, $ = MF.$;
  const esc = A.esc;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const resIcon = (k, cls) => H.img('resources', k, cls || 'ico s');
  const pct = v => v == null ? H.na() : `${Math.round(v * 100)}%`;
  const resNames = st => {
    const m = {};
    for (const r of ((st.report.economy || {}).resources || [])) m[r.key] = r.name;
    return m;
  };
  const readable = k => { const s = String(k).replace(/_/g, ' '); return s.charAt(0).toUpperCase() + s.slice(1); };
  // "5,000 days" → "13 years 11 months"; under two years in months
  const span = days => days == null ? '–' : TT.yearsMonths(Math.max(1, Math.round(days / 30)));
  // columns say it short: "13 yr 11 mo"
  const spanShort = days => days == null ? '–' : TT.timeShort(Math.max(1, Math.round(days / 30)));
  // how fast something earns back its cost, in whole years from two years on
  const payTime = mo => TT.timeShort(mo >= 24 ? Math.round(mo / 12) * 12 : Math.max(1, Math.round(mo)));
  const NEVER = '<small class="faint" title="At today\'s market prices it makes less than it costs to keep, so it never earns back its cost">never</small>';
  const NO_PAY = '<small class="faint" title="Nothing it would make for you has a market price, so there is no pay-back to work out">n/a</small>';
  // the in-game month `days` after the save's date
  function dateAfter(st, days) {
    const d = (st.report.header.date || '').split('.').map(Number);
    if (days == null || !d[0]) return null;
    const m = d[0] * 12 + (d[1] || 1) - 1 + Math.ceil(days / 30);
    return `${Math.floor(m / 12)}.${String(m % 12 + 1).padStart(2, '0')}`;
  }
  function costChips(st, m, cls) {
    const names = resNames(st), ks = Object.keys(m || {}).filter(k => m[k]);
    if (!ks.length) return '<span class="faint">free</span>';
    return `<span class="ck ${cls || ''}">${ks.map(k => `<span title="${esc(names[k] || readable(k))}">${resIcon(k, '')}${A.short(m[k])}</span>`).join('')}</span>`;
  }
  const planetImg = (key, px) => {
    const u = H.url('globes', key) || H.url('planets', key);
    return u ? `<img class="pth" src="${u}" alt="" style="width:${px}px;height:${px}px" draggable="false">` : `<span class="pth none" style="width:${px}px;height:${px}px">◯</span>`;
  };
  const hab = v => `<b title="Your species' habitability there, as the game works it out: traits, world type, the planet's own modifiers and your empire's bonuses">${pct(v)}</b>`;
  const signed = v => `${v >= 0 ? '+' : '−'}${Math.round(Math.abs(v) * 100)}%`;
  const habBar = v => H.bar(v || 0, v != null && v < 0.5 ? 'hot' : '');

  // ======================================================================== NEW WORLDS
  // planets inside the borders you could settle, or terraform first, and the best ones you can have
  function newWorlds(st) {
    const c = st.report.colonization;
    if (!c) return '<div class="temp">NO TERRITORY DATA IN THIS SAVE.</div>';
    const tfBy = new Map((c.terraform || []).map(t => [t.planet_id, t]));
    const free = c.targets.filter(t => !t.pre_ftl), preftl = c.targets.filter(t => t.pre_ftl);
    const out = ['<div class="xp">'];

    // ---- best worlds
    const maxSlots = Math.max(1, ...c.best.map(b => b.district_slots));
    const missing = b => {
      const t = tfBy.get(b.planet_id);
      const o = t && t.options.find(x => x.to.key === b.class.key);
      return o ? o.requirements.filter(r => r.met === false).map(r => r.name) : [];
    };
    const status = b => {
      const colonize = b.route.startsWith('Colonize');
      if (b.ready) return `<span class="stamp ${colonize ? 'red' : 'ink'}">${colonize ? 'SETTLE NOW' : 'TERRAFORM NOW'}</span>`;
      const m = missing(b);
      return `<span class="stamp" title="${esc(m.length ? 'Needs ' + m.join(', ') : 'Something the save does not show decides this')}">${m.length ? 'LOCKED' : 'MAYBE'}</span>`;
    };
    const rows = c.best.map((b, i) => {
      const changes = b.from_class.key !== b.class.key;
      const m = b.ready ? [] : missing(b);
      return `<div class="bw">
        <span class="rk">${String(i + 1).padStart(2, '0')}</span>
        <span class="pp">${planetImg(b.from_class.key, 40)}${changes ? `<span class="arr">▸</span>${planetImg(b.class.key, 40)}` : ''}</span>
        <span class="nm"><b>${esc(b.name)}</b><small>${esc(b.system || '')} · ${changes ? `${esc(b.from_class.name)} → <em>${esc(b.class.name)}</em>` : esc(b.class.name)}</small>${m.length ? `<small class="need">Needs ${esc(m.join(' + '))}</small>` : ''}</span>
        <span class="mt"><b>${b.district_slots}</b><small>DISTRICTS</small>${H.bar(b.district_slots / maxSlots)}</span>
        <span class="mt">${hab(b.habitability)}<small>HABITABILITY</small>${habBar(b.habitability)}</span>
        <span class="st">${status(b)}</span>
      </div>`;
    }).join('');
    out.push(`<section class="box best">${H.ttl('Best worlds you can have', `${c.best.length}`)}
      ${rows ? `<div class="bwl">${rows}</div><div class="note">Ranked by district slots × your habitability there.${c.empire_bonus ? ` Habitability includes your empire's ${signed(c.empire_bonus)} (${(c.bonus_sources || []).map(([n, v]) => `${esc(n)} ${signed(v)}`).join(', ')}).` : ''}</div>`
        : '<div class="empty">No planet in your systems can become a home for your species</div>'}
    </section>`);

    // ---- species
    const sp = c.species;
    out.push(`<section class="box spc">${H.ttl('Your species', sp ? esc(up(sp.name)) : '')}
      ${sp ? `<div class="spt">${sp.ideal_class ? planetImg(sp.ideal_class.key, 54) : ''}<div><b>${esc(sp.preference ? sp.preference.name : 'No preference')}</b><span>${esc(sp.ideal_class ? sp.ideal_class.name : '')}${sp.climate ? ` · ${esc(sp.climate)} climate` : ''}</span><span class="faint">${esc(sp.traits.map(t => t.name).join(' · '))}</span></div></div>` : ''}
      <div class="sub">HABITABILITY ON YOUR WORLDS</div>
      <div class="hbl">${c.seen.length ? c.seen.slice().sort((a, b) => b.max - a.max).map(s => `<div class="row" title="${esc(s.class.name)}: ${pct(s.min)}–${pct(s.max)} on ${s.colonies} of your colonies">${planetImg(s.class.key, 22)}<span class="nm">${esc(s.class.name)}</span>${habBar(s.max)}<span class="v b1">${pct(s.max)}</span></div>`).join('') : '<div class="empty">None recorded</div>'}</div>
    </section>`);

    // ---- terraform
    // one row per planet: its best choice, with the requirements still to meet; the other
    // choices on one line under it
    const reqs = o => o.requirements.filter(r => !(r.kind === 'Planet' && r.met === true));
    const tfRows = (c.terraform || []).map(t => {
      const o = t.options[0], rest = t.options.slice(1);
      return `<div class="tfp">
        <div class="tfh">${planetImg(t.class.key, 44)}<div><b>${esc(t.name)}</b><small>${esc(t.system || '')} · ${esc(t.class.name)}${t.size != null ? ` · size ${t.size}` : ''} · ${t.district_slots} districts</small></div>
          <span class="arr">▸</span>
          <div class="tfo ${o.status}">
            <span class="to">${planetImg(o.to.key, 30)}<b>${esc(o.to.name)}</b></span>
            <span class="hb">${hab(o.habitability)}<small>HABITABILITY</small></span>
            <span class="cc">${costChips(st, o.cost)}<small>${spanShort(o.days)}</small></span>
            <span class="st">${o.status === 'ready' ? '<span class="stamp red">READY</span>' : o.status === 'locked' ? '<span class="stamp">LOCKED</span>' : '<span class="stamp">MAYBE</span>'}</span>
          </div>
        </div>
        ${reqs(o).length ? `<div class="rq">${reqs(o).map(r => `<span class="rqi ${r.met === true ? 'ok' : r.met === false ? 'no' : ''}" title="${esc(r.kind)}">${r.met === true ? '✓' : r.met === false ? '✗' : '?'} ${esc(r.name)}</span>`).join('')}</div>` : ''}
        ${rest.length ? `<div class="tfx">Also possible: ${rest.map(x => `${esc(x.to.name)} ${pct(x.habitability)}`).join(' · ')}</div>` : ''}
      </div>`;
    }).join('');
    out.push(`<section class="box tf">${H.ttl('Terraform, then settle', `${(c.terraform || []).length}`)}
      ${tfRows || '<div class="empty">No planet in your systems can be terraformed into a better world for you</div>'}
      ${tfRows ? `<div class="note">${c.terraform_cost_bonus || c.terraform_speed_bonus ? `Cost and time include your terraforming bonuses (${(c.terraform_sources || []).map(([n, v]) => `${esc(n)} ${signed(v)}`).join(', ')}).` : 'Cost and time are the game-file values: you have no terraforming bonuses.'}</div>` : ''}
    </section>`);

    // ---- settle now + borders
    out.push('<div class="side">');
    out.push(`<section class="box set">${H.ttl('Settle as it is', `${free.length}`)}
      ${free.map(t => `<div class="stp">${planetImg(t.class.key, 52)}<div class="sb"><b>${esc(t.name)}</b><small>${esc(t.system || '')} · ${esc(t.class.name)}${t.size != null ? ` · size ${t.size}` : ''}</small>
          <div class="stn"><span>${hab(t.habitability)}<small>HABITABILITY</small></span><span><b>${t.district_slots}</b><small>DISTRICTS</small></span></div>
          ${t.features.length ? `<div class="fts">${countNames(t.features).map(([n, k]) => `<span>${esc(n)}${k > 1 ? ` ×${k}` : ''}</span>`).join('')}</div>` : ''}
          ${t.blockers.length ? `<div class="fts bl">${countNames(t.blockers).map(([n, k]) => `<span title="Blocker: clear it to free districts">${esc(n)}${k > 1 ? ` ×${k}` : ''}</span>`).join('')}</div>` : ''}
        </div></div>`).join('') || '<div class="empty">No free habitable planet in your systems</div>'}
      ${preftl.length ? `<div class="sub">PRE-FTL WORLDS · CANNOT BE SETTLED</div>${preftl.map(t => `<div class="pre">${planetImg(t.class.key, 22)}<span>${esc(t.name)}</span><small>${esc(t.class.name)} · ${t.district_slots} districts</small></div>`).join('')}` : ''}
    </section>`);
    const cm = Math.max(1, ...c.class_counts.map(x => x[1]));
    out.push(`<section class="box brd">${H.ttl('In your borders', `${c.systems} SYSTEMS`)}
      <div class="bnums"><div class="ro"><b>${A.num(c.bodies)}</b><span>Bodies</span></div><div class="ro"><b>${A.num(c.class_counts.reduce((s, x) => s + x[1], 0))}</b><span>Unsettled</span></div></div>
      <div class="bars cnt">${c.class_counts.slice(0, 10).map(([n, k]) => `<div class="row"><span class="nm">${esc(n.name)}</span>${H.bar(k / cm)}<span class="v">${k}</span></div>`).join('')}</div>
    </section>`);
    out.push('</div></div>');
    return out.join('');
  }
  function countNames(list) {
    const m = new Map();
    for (const x of list) m.set(x.name, (m.get(x.name) || 0) + 1);
    return [...m.entries()];
  }
  MF.newWorlds = newWorlds;

  // ======================================================================== MEGASTRUCTURES
  const VRANK = {'Best value': 0, 'Good value': 1, 'Strong': 1, 'Strong, slow': 1, 'Strong for war': 2, 'Slow payback': 3, 'Situational': 3, 'Niche': 4, 'Low value': 5, 'Mobility only': 6, 'Costs more than it gives': 7};
  const VCLS = {best: 'red', good: 'ink', ok: '', waste: 'waste', utility: 'dim', unfinished: 'dim'};
  const ret = x => x == null ? '' : `${x >= 10 ? Math.round(x) : x.toFixed(1)}×`;
  const vcls = v => VRANK[v] === 0 ? 'red' : VRANK[v] <= 2 ? 'ink' : '';
  const ROMAN = ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII'];
  // a stage's own name without the family's ("Arc Furnace: Borehole Pumps" → "Borehole Pumps")
  const stageName = (name, fam) => { const i = String(name).indexOf(': '); return i > 0 ? name.slice(i + 2) : name === fam ? 'Complete' : name; };
  const hasValue = rows => (rows || []).some(r => Object.keys(r.makes || {}).length || Object.keys(r.upkeep || {}).length);
  const worth = v => `${v >= 0 ? '+' : '−'}${A.short(Math.abs(v))}`;
  // every stage: what it makes, what it costs to keep and to build, and how fast that pays back
  function ladderTable(st, rows, fam, now, chips) {
    if (!hasValue(rows)) return '';
    const max = Math.max(1e-9, ...rows.map(r => Math.abs(r.net_value)));
    return `<div class="lad${now ? ' has-now' : ''}"><div class="lh"><span>STAGE</span><span>MAKES A MONTH</span><span>UPKEEP</span><span title="Output less upkeep, in trade a month at today's market prices; below it, output value over upkeep value">WORTH · RETURN</span><span>BUILD COST</span><span title="Months of what this stage adds to earn back its own cost">PAYS BACK</span></div>
      ${rows.map(r => {
        const built = now && r.stage <= now, cur = now && r.stage === now;
        return `<div class="lr${built ? ' built' : ''}${cur ? ' now' : ''}${r.net_value < 0 ? ' neg' : ''}">
          <span class="lst"><b>${ROMAN[r.stage] || r.stage}</b><span><small>${esc(stageName(r.name, fam))}</small>${r.process ? `<small class="pr">${esc(r.process)}</small>` : ''}</span></span>
          <span>${chips(r.makes, '+') || '<span class="faint">none</span>'}</span>
          <span>${Object.keys(r.upkeep || {}).length ? chips(Object.fromEntries(Object.entries(r.upkeep).map(([k, x]) => [k, -x]))) : '<span class="faint">none</span>'}</span>
          <span class="lw"><b>${worth(r.net_value)}</b><i><s style="width:${Math.round(Math.abs(r.net_value) / max * 100)}%"></s></i><small>${r.multiple != null ? ret(r.multiple) : ''}</small></span>
          <span class="lc">${built ? '<span class="faint">paid</span>' : costChips(st, r.cost)}${built ? '' : `<small>${spanShort(r.days)}</small>`}</span>
          <span class="lp">${cur ? '<em>NOW</em>' : built ? '<span class="faint">✓</span>' : r.payback_months != null ? `<b>${payTime(r.payback_months)}</b>` : NEVER}</span>
        </div>`;
      }).join('')}</div>`;
  }
  // a tiny bar per stage: how the value grows stage by stage
  const spark = rows => `<span class="spk" title="${esc(rows.map(r => `${ROMAN[r.stage]} ${worth(r.net_value)}`).join(' · '))}">${(() => { const mx = Math.max(1e-9, ...rows.map(r => Math.abs(r.net_value))); return rows.map(r => `<i class="${r.net_value < 0 ? 'neg' : ''}" style="height:${Math.max(8, Math.round(Math.abs(r.net_value) / mx * 100))}%"></i>`).join(''); })()}</span>`;
  // the long working, kept as a tooltip
  const workNote = lines => lines.filter(Boolean).length ? `<span class="wk" tabindex="0" title="${esc(lines.filter(Boolean).map(TT.durWords).join('\n'))}">ⓘ HOW THIS IS WORKED OUT</span>` : '';
  // which prices every megastructure value uses, and the bonuses in its times and costs
  const trim2 = v => String(Math.round(v * 100) / 100);
  const priceNote = m => {
    const mk = m.market || {}, src = mk.source === 'base prices' ? 'the market\'s base prices (no market in this save)' : `today's prices on your ${esc(mk.source || 'market')}`;
    const ps = (mk.prices || []).filter(p => ['energy', 'minerals', 'food', 'consumer_goods', 'alloys'].includes(p.resource.key));
    return `${src}, before trade fees${ps.length ? ` (trade per unit: ${ps.map(p => `${esc(p.resource.name.toLowerCase())} ${trim2(p.price)}`).join(', ')})` : ''}`;
  };
  const MODNAME = {megastructure_build_speed_mult: 'build speed', megastructures_cost_mult: 'cost', megastructures_unity_cost_mult: 'unity cost', megastructures_upkeep_mult: 'upkeep'};
  const modNote = m => (m.modifiers || []).length
    ? 'Times, costs and upkeep include your bonuses: ' + m.modifiers.map(([k, v, src]) => `${MODNAME[k] || k} ${signed(v)}${src.length ? ` (${src.map(([n]) => esc(n)).join(', ')})` : ''}`).join('; ') + '.'
    : 'You have no megastructure build speed, cost or upkeep bonuses.';
  function megastructures(el, st) {
    const m = st.report.megastructures;
    if (!m) { el.innerHTML = '<div class="temp">NO MEGASTRUCTURE DATA IN THIS SAVE.</div>'; return; }
    const names = resNames(st);
    const chip = (k, v, sign) => `<span title="${esc(names[k] || readable(k))}">${resIcon(k, '')}${sign || ''}${A.short(v)}</span>`;
    const chips = (o, sign) => { const e = Object.entries(o || {}).filter(([, v]) => Math.abs(v) >= 0.05).sort((a, b) => b[1] - a[1]); return e.length ? `<span class="ck">${e.map(([k, v]) => chip(k, Math.abs(v), v < 0 ? '−' : sign)).join('')}</span>` : ''; };
    const working = m.owned.filter(o => o.family !== 'gateway');
    const gates = m.owned.filter(o => o.family === 'gateway');
    const output = {};
    for (const o of working) for (const [k, v] of Object.entries(o.deposit_output || {})) output[k] = (output[k] || 0) + v;
    const out = ['<div class="mg">'];
    const sb = Object.values(m.station_bonus || {});
    out.push(`<div class="vh"><h1>MEGASTRUCTURES</h1><span class="vs">YOUR WONDERS · ${esc(st.report.header.date)}</span><span class="vr"></span>
      <div class="tots">
        <div class="ro key"><b>${working.length}</b><span>Built</span></div>
        ${Object.keys(output).length ? `<div class="ro" title="What your megastructures add to your income each month${sb.length ? `, including your empire's +${Math.round(sb[0] * 100)}% station bonus` : ''}"><b class="ck big">${chips(output, '+')}</b><span>They add a month</span></div>` : ''}
        ${Object.keys(m.recorded_upkeep || {}).length ? `<div class="ro" title="Recorded in the save's budget"><b class="ck big">${chips(Object.fromEntries(Object.entries(m.recorded_upkeep).map(([k, v]) => [k, -v])))}</b><span>Upkeep a month</span></div>` : ''}
      </div></div>`);

    // ---- yours: one compact card each, the long reasons folded away
    const card = o => {
      const v = o.value || {}, mx = v.multiple, upg = o.upgrade;
      const f = upg && upg.progress != null && upg.days ? Math.min(1, upg.progress / upg.days) : null;
      const gives = Object.assign({}, o.deposit_output || {}); for (const [k, x] of Object.entries(o.produces || {})) gives[k] = (gives[k] || 0) + x;
      const nextLine = upg
        ? `<span class="mn"><b>UPGRADING</b> ${esc(upg.to.name)} ${f != null ? `${H.bar(f)}<small>${Math.round(f * 100)}% · done ~${esc(dateAfter(st, upg.days - upg.progress) || '–')}${upg.halted ? ' · HALTED' : ''}</small>` : ''}</span>`
        : o.next ? `<span class="mn"><b>NEXT</b>${Object.keys(v.next_gain || {}).length ? `${chips(v.next_gain, '+')}<small>for</small>` : ''}${costChips(st, o.next.cost)}${v.next_payback_months != null ? `<small>· pays back in</small><b class="pb">${payTime(v.next_payback_months)}</b>` : `<small>· ${spanShort(o.next.days)}</small>`}</span>` : '';
      return `<details class="mgo ${v.cls || ''}"><summary>
        <span class="mrk">${String(v.rank || 0).padStart(2, '0')}</span>
        ${H.img('megastructures', o.kind.key, 'mgi') || '<span class="mgi none">◎</span>'}
        <span class="mnm"><b>${esc(o.kind.name)}</b><small>${esc(o.location || o.system || '–')}${o.mode ? ` · ${esc(o.mode.replace(/^Process:\s*/, ''))}` : ''}</small>${o.stages ? `<span class="stp" title="Stage ${o.stage} of ${o.stages}">${H.cells(o.stage, o.stages)}</span>` : ''}</span>
        <span class="mflow">${Object.keys(gives).length ? `<span class="mg-in">${chips(gives, '+')}</span>` : '<span class="faint">no output</span>'}<span class="arr">for</span><span class="mg-out">${Object.keys(o.upkeep || {}).length ? chips(Object.fromEntries(Object.entries(o.upkeep).map(([k, x]) => [k, -x]))) : '<span class="faint">no upkeep</span>'}</span></span>
        <span class="mval"><span class="stamp mini ${VCLS[v.cls] || ''}">${esc(up(v.verdict || ''))}</span>${mx != null ? `<b title="Output worth ${A.num(v.output_value, 0)} trade a month at today's market prices, upkeep ${A.num(v.upkeep_value, 0)}">${ret(mx)}</b>` : ''}</span>
        <span class="mwy">${esc(TT.durWords(v.why || ''))}${nextLine ? `<span class="nx">${nextLine}</span>` : ''}</span>
      </summary>
      <div class="mgd">
        ${ladderTable(st, o.ladder, o.family_name, o.stage, chips)}
        <div class="mfx">
          ${o.bodies != null ? `<span class="fx" title="Bodies in its system with a furnace deposit, and how many have a mining station"><b>${o.stations}/${o.bodies}</b><small>bodies mined</small></span>` : ''}
          ${Object.keys(o.idle_gain || {}).length ? `<span class="fx hot" title="Mining stations on the bodies without one would add this a month">${chips(o.idle_gain, '+')}<small>with stations on the rest</small></span>` : ''}
          ${(o.shares || []).map(([k, p]) => `<span class="fx">${resIcon(k, 'ico s')}<b>${A.num(p, p < 10 ? 1 : 0)}%</b><small>of your ${esc((names[k] || readable(k)).toLowerCase())} income</small></span>`).join('')}
          ${o.effects.map(e => `<span class="fx"><b>${effVal(e)}</b><small>${esc(e.name)}</small></span>`).join('')}
          ${workNote([...(v.reasons || []), o.deposit_note])}
        </div>
      </div></details>`;
    };
    out.push(`<section class="box own">${H.ttl('Yours, best value first', `${working.length}${gates.length ? ` + ${gates.length} GATEWAY${gates.length > 1 ? 'S' : ''}` : ''}`)}
      ${working.map(card).join('') || '<div class="empty">You have not built any megastructure yet</div>'}
      ${gates.length ? `<div class="sub">GATEWAYS</div>${gates.map(g => `<div class="gw">${H.img('megastructures', g.kind.key, 'mgi s') || ''}<b>${esc(g.kind.name)}</b><small>${esc(g.system || '')}</small></div>`).join('')}` : ''}
      <div class="note">Click a row for each stage. Worth is output less upkeep in trade at ${priceNote(m)}.</div>
    </section>`);

    // ---- where it could go: yours, your neighbours' and the rest of the galaxy
    function placesBlock(st, c, chips) {
      const p = c.places, valued = ['dyson_swarm', 'orbital_arc_furnace'].includes(c.key);
      const zones = [['yours', 'YOUR SPACE'], ['neighbours', 'NEIGHBOURS'], ['galaxy', 'REST OF GALAXY']];
      const first = zones.find(([k]) => p[k].total) || zones[0];
      const siteRow = (s, k) => valued
        ? `<details class="ps"><summary>
            <span class="pn2"><b>${esc(s.system)}</b><small>${esc(s.body && s.body !== s.system ? s.body : '')}${s.owner ? `${s.body && s.body !== s.system ? ' · ' : ''}${esc(s.owner)}` : k === 'galaxy' ? ' · unclaimed' : ''}</small></span>
            <span class="pb2">${s.bodies != null ? `<small>${k === 'yours' ? `${s.stations}/` : ''}${s.bodies} bodies</small>` : ''}</span>
            ${spark(s.ladder)}
            <span>${chips((s.ladder[s.ladder.length - 1] || {}).makes, '+')}</span>
            <span class="pv"><b>${s.full_value != null ? worth(s.full_value) : '–'}</b></span>
            <span class="pp">${s.payback_months != null ? `<b>${payTime(s.payback_months)}</b>` : s.full_value != null ? NEVER : NO_PAY}</span>
          </summary>${ladderTable(st, s.ladder, c.name, 0, chips)}</details>`
        : `<span class="pc"><b>${esc(s.system)}</b>${s.owner ? `<small>${esc(s.owner)}</small>` : k === 'galaxy' ? '<small>unclaimed</small>' : ''}</span>`;
      return `<div class="pz" title="${esc(c.site_rule)}">
        <div class="seg pzt" role="tablist">${zones.map(([k, l]) => `<button role="tab" data-pz="${k}" class="${k === first[0] ? 'on' : ''}"${p[k].total ? '' : ' disabled'}>${l} <b>${p[k].total}</b></button>`).join('')}</div>
        ${zones.map(([k]) => `<div class="pzp${valued ? ' val' : ''}" data-pzp="${k}"${k === first[0] ? '' : ' hidden'}>
          ${valued && p[k].sites.length ? '<div class="psh"><span>SYSTEM</span><span></span><span>BY STAGE</span><span>FULLY BUILT, A MONTH</span><span>WORTH</span><span>PAYS BACK</span></div>' : ''}
          ${p[k].sites.map(s => siteRow(s, k)).join('') || '<div class="empty">None</div>'}
          ${p[k].total > p[k].sites.length ? `<div class="note">The best ${p[k].sites.length} of ${p[k].total}${k === 'yours' ? '' : ': you would need to take the system first'}.</div>` : k !== 'yours' && p[k].total ? '<div class="note">You would need to take the system first.</div>' : ''}
        </div>`).join('')}
      </div>`;
    }
    if (!el.dataset.pzBound) {
      el.dataset.pzBound = '1';
      el.addEventListener('click', e => {
        const b = e.target.closest('[data-pz]');
        if (!b || b.disabled) return;
        const box = b.closest('.pz');
        box.querySelectorAll('[data-pz]').forEach(x => x.classList.toggle('on', x === b));
        box.querySelectorAll('[data-pzp]').forEach(x => { x.hidden = x.dataset.pzp !== b.dataset.pz; });
      });
    }

    // ---- what to build: can build now (best payback first), then locked
    const row = c => {
      const pot = Object.entries(c.potential || {}).filter(([, v]) => v);
      const lock = c.blocker;
      const makes = pot.length ? `${chips(c.potential, '+')}${c.potential_note ? '<small>at your best site</small>' : ''}`
        : c.gives ? `<small>${esc(c.gives)}</small>`
        : c.effects.length ? `<small>${esc(c.effects.slice(0, 2).map(e => effVal(e) + ' ' + e.name).join(' · '))}</small>` : '';
      return `<details class="mgc ${lock ? 'off' : ''}"><summary>
        <span class="vd">${c.rank ? `<span class="crk">${String(c.rank).padStart(2, '0')}</span>` : `<span class="lck">${H.g('warning')}</span>`}</span>
        <span class="nm">${H.img('megastructures', c.icon_key, 'mgi s') || ''}<span><b>${esc(c.name)}</b>${lock ? `<em class="need">${esc(lock.replace(/^Needs /, 'NEEDS ').replace(/^No site in your systems$/, 'NO SITE IN YOUR SYSTEMS').replace(/^At your cap/, 'AT YOUR CAP'))}</em>` : ''}<small><span class="stamp mini ${lock ? '' : vcls(c.verdict)}">${esc(up(c.verdict))}</span>${esc(TT.durWords(c.why || ''))}</small></span></span>
        <span class="cs">${costChips(st, c.cost)}${c.alloy_months != null ? `<small>${TT.timeShort(Math.max(1, Math.round(c.alloy_months)))} of your alloys</small>` : ''}</span>
        <span class="tm"><b>${spanShort(c.days)}</b><small>done ~${esc((dateAfter(st, c.days) || '').slice(0, 4))}</small></span>
        <span class="gv">${makes}</span>
        <span class="bk">${c.payback_months != null ? `<b>${payTime(c.payback_months)}</b>` : VRANK[c.verdict] === 7 ? NEVER : NO_PAY}</span>
      </summary>
      <div class="mgd">
        <div class="mfx">
          ${c.techs.map(t => `<span class="rqi ${t.met ? 'ok' : 'no'}">${t.met ? '✓' : '✗'} ${esc(t.name)}</span>`).join('')}
          ${c.cap ? `<span class="fx${c.cap[1] > c.cap[0] ? ' hot' : ''}" title="The game's build cap from your techs and civics, and how many it counts as yours"><b>${A.num(c.cap[1], 0)}/${A.num(c.cap[0], 0)}</b><small>built of cap</small></span>` : ''}
          ${!hasValue(c.ladder) && Object.keys(c.upkeep || {}).length ? `<span class="fx">${chips(Object.fromEntries(Object.entries(c.upkeep).map(([k, x]) => [k, -x])))}<small>upkeep a month</small></span>` : ''}
          ${c.effects.map(e => `<span class="fx"><b>${effVal(e)}</b><small>${esc(e.name)}</small></span>`).join('')}
          ${workNote([c.potential_note, ...(c.reasons || []), `Where: ${c.site_rule}.`])}
        </div>
        ${hasValue(c.ladder) ? `<div class="lt">${c.places && c.places.yours.sites[0] && c.places.yours.sites[0].ladder.length ? `AT YOUR BEST SITE · <b>${esc(c.places.yours.sites[0].body || '')}</b>, ${esc(c.places.yours.sites[0].system)}` : 'EACH STAGE'}</div>${ladderTable(st, c.ladder, c.name, 0, chips)}` : ''}
        ${c.places ? placesBlock(st, c, chips) : `<div class="lt">WHERE · <span class="faint">${esc(c.site_rule)}</span></div>`}
      </div></details>`;
    };
    const free = m.catalog.filter(c => !c.blocker), locked = m.catalog.filter(c => c.blocker);
    out.push(`<section class="box cat">${H.ttl('What to build next', `${free.length} CAN BUILD · ${locked.length} LOCKED`)}
      <div class="mgch"><span>#</span><span>MEGASTRUCTURE</span><span>TOTAL COST</span><span>BUILD TIME</span><span>MAKES A MONTH</span><span>PAYS BACK</span></div>
      <div class="sub">CAN BUILD NOW · BEST VALUE FIRST<span class="r">${free.length}</span></div>
      ${free.map(row).join('') || '<div class="empty">Nothing you can build right now</div>'}
      <div class="sub">LOCKED<span class="r">${locked.length}</span></div>
      ${locked.map(row).join('')}
      <div class="note">Click a row for each stage and every place it could go. Pay-back is the total cost in trade at today's prices over what it makes a month after upkeep. ${modNote(m)}</div>
    </section>`);
    out.push('</div>');
    el.innerHTML = out.join('');
  }
  const effVal = e => { const v = e.percent ? e.value * 100 : e.value; const r = Math.round(v * 100) / 100; return (r > 0 ? '+' : r < 0 ? '−' : '±') + Math.abs(r).toLocaleString('en-US') + (e.percent ? '%' : ''); };
  MF.views.megastructures = {render: megastructures};

  // ======================================================================== GAME SETUP window
  MF.galaxySummary = st => {
    const g = st.report.galaxy;
    if (!g) return null;
    const v = k => { for (const gr of g.groups) for (const it of gr.items) if (it.key === k) return it.value; return null; };
    return [v('template'), v('num_empires') && `${v('num_empires')} AI empires`, v('difficulty'), v('crises') && `crises ${v('crises')}`, v('end_game_start') && `endgame ${String(v('end_game_start')).slice(0, 4)}`].filter(Boolean).join(' · ');
  };
  MF.renderGalaxy = function () {
    const w = $('#w-galaxy'), g = S.st.report.galaxy;
    const body = !g ? '<div class="empty">The save has no galaxy settings</div>'
      : `<div class="gxs">${g.groups.map(gr => `<section class="gxg"><div class="sub">${esc(up(gr.name))}</div><dl>${gr.items.map(it => `<dt>${esc(it.label)}</dt><dd>${esc(it.value)}</dd>`).join('')}</dl></section>`).join('')}</div>
        ${g.dlcs.length ? `<div class="sub">DLC THIS SAVE NEEDS<span class="r">${g.dlcs.length}</span></div><div class="dlcs">${g.dlcs.map(d => `<span>${esc(d)}</span>`).join('')}</div>` : ''}`;
    w.innerHTML = `${MF.winTitle('SETUP', 'GAME SETUP', 'CHOSEN WHEN THE GALAXY WAS MADE')}<div class="wb" data-autofocus tabindex="-1">${body}</div>`;
  };
})();
