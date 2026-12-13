/* STATE WIRE: the Empires view. Every empire in the galaxy by fleet power, grouped as empires,
 * fallen empires and marauders; a dossier for the one picked (fleet, designs, planets,
 * resources); and the war check: who fights on each side if you declare war on them.
 * All figures are the save's own (country.military_power etc.); see docs/save-format.md. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, H = MF.H, S = MF.S, $ = MF.$, $$ = MF.$$, LS = MF.LS;
  const esc = A.esc;
  const up = s => String(s == null ? '' : s).toUpperCase();
  const resIcon = (k, cls) => H.img('resources', k, cls || 'ico s');

  S.egrp = LS.egrp || 'regular';
  S.emp = LS.emp != null ? +LS.emp : null;
  S.ewar = false;

  const artV = () => encodeURIComponent(((S.st && S.st.art) || {}).v || '');
  function flag(c, px, cls) {
    const st = `width:${px}px;height:${px}px`;
    if (c && c.you && A.flag()) return `<img class="efg ${cls || ''}" src="${A.flag()}" style="${st}" alt="" draggable="false">`;
    return c && c.flag ? `<img class="efg ${cls || ''}" src="/gfx/flags/${c.id}.png?v=${artV()}" style="${st}" alt="" loading="lazy" draggable="false">`
      : `<span class="efg none ${cls || ''}" style="${st}" aria-hidden="true">?</span>`;
  }
  const globe = (key, px) => {
    const u = H.url('globes', key) || H.url('planets', key);
    return u ? `<img class="pth" src="${u}" alt="" style="width:${px}px;height:${px}px" draggable="false">` : `<span class="pth none" style="width:${px}px;height:${px}px">◯</span>`;
  };
  // hull pips: one slanted block per ship, wider for heavier hulls
  const HULL = {corvette: 1, frigate: 1, destroyer: 2, cruiser: 3, battleship: 4, titan: 5, colossus: 5, juggernaut: 5, star_eater: 5,
    small_ship_fallen_empire: 2, large_ship_fallen_empire: 4, massive_ship_fallen_empire: 5,
    marauder_corvette: 1, marauder_destroyer: 2, marauder_cruiser: 3, marauder_galleon: 4};
  const hullW = k => HULL[k] != null ? HULL[k] : /_stage_3$/.test(k) ? 4 : /_stage_2$/.test(k) ? 3 : /_stage_1$/.test(k) ? 2 : 2;
  const pips = (key, n, cap) => { const k = Math.min(n, cap || 24); return `<span class="pips h${hullW(key)}" aria-hidden="true"><span class="pp">${'<i></i>'.repeat(k)}</span>${n > k ? `<em>+${n - k}</em>` : ''}</span>`; };
  const pw = v => v == null ? H.na() : A.short(v);
  const ratioText = (a, b) => {
    if (!a && !b) return 'Even';
    if (!b) return 'No fleet';
    const r = a / b;
    return r >= 1 ? `${r >= 10 ? Math.round(r) : r.toFixed(1)}×` : `${(1 / r) >= 10 ? Math.round(1 / r) : (1 / r).toFixed(1)}× weaker`;
  };

  function data(st) { return st.report.empires || null; }
  function allCards(e) { return [e.you, ...e.groups.flatMap(g => g.empires)]; }
  function find(e, id) { return allCards(e).find(c => c.id === id) || null; }
  function pick(e) {
    let c = S.emp != null ? find(e, S.emp) : null;
    if (!c) {
      const g = e.groups.find(x => x.key === S.egrp) || e.groups[0];
      c = (g && (g.empires.find(x => x.met) || g.empires[0])) || e.you;
    }
    return c;
  }
  function select(id, war) {
    S.emp = id; LS.emp = id;
    const e = data(S.st), c = e && find(e, id);
    if (c && !c.you) {
      const g = e.groups.find(x => x.empires.some(y => y.id === id));
      if (g) { S.egrp = g.key; LS.egrp = g.key; }
    }
    S.ewar = !!war && !!(c && c.war);
    MF.saveLS();
    if (S.view === 'empires') { MF.renderView('empires', false); MF.writeHash(); } else { S.stale.add('empires'); MF.go('empires'); }
  }
  MF.selectEmpire = select;
  MF.empHash = () => {
    const e = S.st && data(S.st);
    const c = e && pick(e);
    return c ? `empires/${c.id}${S.ewar ? '/war' : ''}` : 'empires';
  };
  MF.empRoute = b => {
    const [id, w] = String(b || '').split('/');
    if (id !== '' && !isNaN(+id)) { S.emp = +id; S.ewar = w === 'war'; }
  };

  // ------------------------------------------------------------------ list
  function listRow(c, max, rank) {
    const tags = [];
    if (c.at_war_with_you) tags.push('<span class="stamp mini red">AT WAR</span>');
    if (!c.met) tags.push('<span class="stamp mini">NOT MET</span>');
    const icons = [
      c.ties.some(t => t === 'Rivals you' || t === 'Your rival') ? '<i class="etg rv" title="Rivalry">RIVAL</i>' : '',
      c.ties.some(t => t.startsWith('Truce')) ? `<i class="etg tr" title="${esc(c.ties.find(t => t.startsWith('Truce')))}">TRUCE</i>` : '',
      c.ties.includes('Shares a border') ? '<i class="etg bd" title="Shares a border with you">BORDER</i>' : ''
    ].join('');
    const sub = [c.federation ? `${c.federation.role} · ${c.federation.name}` : '', c.overlord ? `Subject of ${c.overlord.name}` : '', c.subjects.length ? `${c.subjects.length} subject${c.subjects.length > 1 ? 's' : ''}` : ''].filter(Boolean)[0] || c.kind;
    return `<div class="erow${c.you ? ' you' : ''}${S.emp === c.id ? ' on' : ''}${c.met ? '' : ' unmet'}" data-emp="${c.id}" tabindex="0" role="button" aria-pressed="${S.emp === c.id}">
      <span class="erk">${c.you ? 'YOU' : String(rank).padStart(2, '0')}</span>${flag(c, 30)}
      <span class="en"><b>${esc(c.name)}</b><small><span class="es">${esc(sub)}</span>${tags.join('')}${icons}</small></span>
      <span class="ep" title="Fleet power ${A.num(c.power || 0, 0)}">${pw(c.power)}</span>
      ${H.bar((c.power || 0) / max, c.you ? 'hot' : '')}
    </div>`;
  }
  function list(e) {
    const g = e.groups.find(x => x.key === S.egrp) || e.groups[0];
    const max = Math.max(g ? Math.max(...g.empires.map(c => c.power || 0)) : 0, e.you.power || 0, 1e-9);
    const tabs = e.groups.map(x => `<button role="tab" data-eg="${x.key}" class="${x.key === g.key ? 'on' : ''}" aria-selected="${x.key === g.key}" title="${esc(x.name)}: ${x.empires.length}">${esc(up(x.name.replace(/ empires$/i, '')))} <b>${x.empires.length}</b></button>`).join('');
    return `<section class="box elist">${H.ttl('Galaxy', 'BY FLEET POWER')}
      <div class="seg etabs" role="tablist" aria-label="Kind of empire">${tabs}</div>
      <div class="ehd2"><span>#</span><span></span><span>EMPIRE</span><span>FLEET</span></div>
      ${listRow(e.you, max, 0)}
      <div class="erows">${g.empires.map((c, i) => listRow(c, max, i + 1)).join('')}</div>
      <div class="esum"><span>${esc(g.name)}: combined fleet</span><b>${pw(g.total_power)}</b></div>
    </section>`;
  }

  // ------------------------------------------------------------------ dossier
  function header(c, you) {
    const eth = c.ethics.map(x => `<span class="eth" title="${esc(x.name)}">${H.img('ethics', x.key, 'ico')}<span>${esc(x.name)}</span></span>`).join('');
    const chips = [];
    if (c.federation) chips.push(`<span class="echip"><b>${esc(up(c.federation.role))}</b>${esc(c.federation.name)}</span>`);
    if (c.overlord) chips.push(`<span class="echip" data-emp="${c.overlord.id}" role="button" tabindex="0"><b>SUBJECT OF</b>${esc(c.overlord.name)}</span>`);
    if (c.subjects.length) chips.push(`<span class="echip" title="${esc(c.subjects.map(s => s.name).join(', '))}"><b>OVERLORD OF</b>${c.subjects.length} empire${c.subjects.length > 1 ? 's' : ''}</span>`);
    for (const t of c.ties) chips.push(`<span class="echip tie${/Rival/.test(t) ? ' hot' : ''}">${esc(t)}</span>`);
    const ratio = c.you ? null : (c.power || 0) / Math.max(you.power || 0, 1e-9);
    const gov = [c.government && c.government.name, c.authority && c.authority.name].filter(Boolean).join(' · ');
    return `<section class="box dbl edh">${H.ttl(c.you ? 'Your empire' : c.kind, c.met ? (c.intel != null ? `INTEL ${c.intel}` : '') : 'NOT MET')}
      <div class="eid">${flag(c, 92, 'big')}
        <div class="enm"><h2>${esc(c.name)}</h2><div class="egv">${esc(gov || c.kind)}${c.origin ? ` · <span class="dim">${esc(c.origin.name)}</span>` : ''}</div><div class="eths">${eth}</div></div>
        ${c.war ? `<button class="wbtn${S.ewar ? ' on' : ''}" data-ewar title="Who would fight if you declared war on them">${H.g('serious')}<span>${S.ewar ? 'CLOSE WAR CHECK' : 'WAR CHECK'}</span></button>` : ''}
      </div>
      ${chips.length ? `<div class="echips">${chips.join('')}</div>` : ''}
      <div class="estat">
        <div class="ro key"><b title="${A.num(c.power || 0, 0)}">${pw(c.power)}</b><span>Fleet power${c.power_rank ? ` · #${c.power_rank}` : ''}</span></div>
        ${ratio != null ? `<div class="ro"><b class="${ratio > 1 ? 'hot' : ''}">${esc(ratio >= 1 ? ratioText(c.power || 0, you.power || 0) : ratioText(c.power || 0, you.power || 0))}</b><span>${ratio >= 1 ? 'Stronger than you' : 'Compared with you'}</span><div class="vsb"><i style="width:${Math.min(100, ratio / (1 + ratio) * 100).toFixed(1)}%"></i></div></div>` : ''}
        <div class="ro"><b>${c.warships}</b><span>Warships · ${c.warfleets} fleets</span></div>
        <div class="ro" title="Starbases and defence platforms"><b>${pw(c.station_power)}</b><span>Station power</span></div>
        <div class="ro"><b>${c.colonies}${c.controlled > c.colonies ? `<small>+${c.controlled - c.colonies} held</small>` : ''}</b><span>Colonies</span></div>
        <div class="ro"><b>${c.pops == null ? H.na() : A.short(c.pops)}</b><span>Pops</span></div>
        <div class="ro"><b>${c.empire_size == null ? H.na() : A.num(c.empire_size, 0)}</b><span>Empire size</span></div>
      </div>
    </section>`;
  }

  function fleetBox(c) {
    const max = Math.max(...c.hulls.map(h => h.count), 1);
    return `<section class="box ehul">${H.ttl('Fleet', `${c.warships} WARSHIPS`)}
      ${c.hulls.length ? `<div class="hd"><span>HULL</span><span></span><span>SHIPS</span></div>${c.hulls.map(h => `<div class="row" title="${h.count} × ${esc(h.name)}"><span class="nm">${esc(h.name)}</span><span class="epw">${pips(h.key, h.count, Math.round(24 * h.count / max) || 1)}</span><span class="v b1">${h.count}</span></div>`).join('')}`
        : '<div class="empty">No warships</div>'}
    </section>`;
  }
  // a design's loadout: counts per part in the row, every module when opened
  const FIT_SHORT = {weapon: 'WPN', missile: 'MSL', point_defence: 'PD', strike_craft: 'CRAFT', shield: 'SHD', armor: 'ARM', hull: 'HULL'};
  const SIZE_TAG = {small: 'S', medium: 'M', large: 'L', extra_large: 'XL', titanic: 'T', point_defence: 'PD', torpedo: 'G'};
  function loadout(d) {
    const n = {};
    for (const g of d.fit) for (const it of g.items) if (FIT_SHORT[it.role]) n[it.role] = (n[it.role] || 0) + it.count;
    const order = ['weapon', 'missile', 'point_defence', 'strike_craft', 'shield', 'armor', 'hull'];
    return order.filter(k => n[k]).map(k => `<span class="lo lo-${k}" title="${n[k]} ${esc(k.replace('_', ' '))} module${n[k] > 1 ? 's' : ''}"><b>${n[k]}</b>${FIT_SHORT[k]}</span>`).join('');
  }
  function designBox(c) {
    return `<section class="box edes">${H.ttl('Ship designs in service', `${c.designs.length}`)}
      ${c.designs.length ? `<div class="hd"><span>DESIGN</span><span>HULL</span><span>LOADOUT</span><span>SHIPS</span></div>${c.designs.map(d => `<details class="dsn"><summary class="row"><span class="nm">${esc(d.name)}</span><span class="mt">${esc(d.hull)}</span><span class="los">${loadout(d)}</span><span class="v b1">${d.count}</span></summary>
        <div class="dfit">${d.fit.map(g => `<div class="fg"><span class="fgn">${esc(up(g.name))}</span><span class="fgi">${g.items.map(it => `<span class="fi fi-${it.role}"><b>${it.count}×</b>${esc(it.name)}${it.size && SIZE_TAG[it.size] && g.key !== 'core' ? `<i title="${esc(it.size.replace('_', ' '))} slot">${SIZE_TAG[it.size]}</i>` : ''}${it.damage ? `<small>${esc(it.damage)}</small>` : ''}</span>`).join('')}</span></div>`).join('') || '<div class="empty">No modules recorded</div>'}</div></details>`).join('')}`
        : '<div class="empty">No warships in service</div>'}
    </section>`;
  }
  // species: who lives there, what they prefer, and how well they live on each world type
  const trait = (t, px) => { const u = H.url('traits', t.key); return u ? `<img class="tri" src="${u}" alt="" style="width:${px}px;height:${px}px" draggable="false">` : ''; };
  const habCls = v => v >= 0.7 ? 'hi' : v >= 0.4 ? 'md' : v > 0 ? 'lo' : 'no';
  function speciesBox(c) {
    const sp = c.species || [];
    if (!sp.length) return '';
    const cols = (sp[0].hab || []).slice(0, 10);
    const pct = v => `${Math.round(v * 100)}`;
    return `<section class="box esp">${H.ttl('Species', `${sp.length}${sp.length >= 8 ? '+' : ''}`)}
      <div class="hd"><span>SPECIES</span><span>SHARE OF POPS</span><span>PREFERS</span>${cols.map(h => `<span class="hc" title="${esc(h.class.name)}">${globe(h.class.key, 18)}<small>${esc(h.class.name.replace(/ World$/, '').slice(0, 4).toUpperCase())}</small></span>`).join('')}<span class="hc" title="Another world type the species prefers">OTHER</span></div>
      ${sp.map(x => {
        const extra = (x.hab || []).slice(10);
        return `<details class="spr"><summary class="row">
          <span class="nm">${x.preference ? trait(x.preference, 18) : ''}<span>${esc(x.name)}</span>${x.founder ? '<em title="Founder species">FOUNDER</em>' : ''}</span>
          <span class="shr"><i><s style="width:${(x.share * 100).toFixed(1)}%"></s></i><b>${x.share >= 0.01 ? Math.round(x.share * 100) + '%' : x.pops > 0 ? '<1%' : '–'}</b><small>${x.pops > 0 ? A.short(x.pops) : ''}</small></span>
          <span class="prf">${x.preference ? esc(x.preference.name.replace(/ Preference$/, '')) : '<span class="faint">–</span>'}</span>
          ${(x.hab || []).slice(0, 10).map(h => `<span class="hv ${habCls(h.value)}" title="${esc(x.name)} on ${esc(h.class.name)}: ${pct(h.value)}%">${pct(h.value)}</span>`).join('')}
          <span class="hv ${extra.length ? habCls(extra[0].value) : 'no'}">${extra.map(h => `${globe(h.class.key, 14)}${pct(h.value)}`).join('') || ''}</span>
        </summary>
        <div class="sptr">${x.traits.map(t => `<span class="trt">${trait(t, 20)}<span>${esc(t.name)}</span></span>`).join('') || '<span class="faint">No other traits</span>'}</div></details>`;
      }).join('')}
      <div class="wnote">Habitability on each world type: the species' traits plus the empire's techs, traditions, perks and civics, before a planet's own features.</div>
    </section>`;
  }
  function planetBox(c) {
    return `<section class="box epla">${H.ttl('Planets', `${c.colonies} COLONIES`)}
      ${c.classes.length ? `<div class="ecls">${c.classes.map(k => `<span class="ecl" title="${k.count} × ${esc(k.name)}">${globe(k.key, 34)}<b>${k.count}</b><small>${esc(k.name.replace(/ World$/, ''))}</small></span>`).join('')}</div>` : '<div class="empty">No colonies</div>'}
      ${c.top_colonies.length ? `<div class="sub">LARGEST COLONIES<span class="r">POPS</span></div>${c.top_colonies.map(p => `<div class="row ecol">${globe(p.class && p.class.key, 20)}<span class="nm">${esc(p.name)}</span><span class="mt">${esc(p.class ? p.class.name.replace(/ World$/, '') : '')}${p.size ? ` · ${p.size}` : ''}</span><span class="v b1">${p.pops == null ? H.na() : A.short(p.pops)}</span></div>`).join('')}` : ''}
    </section>`;
  }
  function resBox(c) {
    const net = new Map(c.net.map(x => [x.key, x]));
    const keys = [...new Set([...c.stock.map(x => x.key), ...c.net.map(x => x.key)])];
    const stock = new Map(c.stock.map(x => [x.key, x]));
    return `<section class="box eres">${H.ttl('Resources', 'STOCK · MONTHLY')}
      ${keys.length ? `<div class="hd"><span></span><span>RESOURCE</span><span>STOCK</span><span>/ MONTH</span></div>${keys.map(k => { const s = stock.get(k), n = net.get(k), nm = (s || n).name; return `<div class="row">${resIcon(k === 'research' ? 'physics_research' : k)}<span class="nm">${esc(nm)}</span><span class="v b1">${s ? A.short(s.amount) : '<span class="faint">–</span>'}</span><span class="v">${n ? H.sg(n.amount) : '<span class="faint">–</span>'}</span></div>`; }).join('')}`
        : '<div class="empty">This kind of country keeps no stockpile</div>'}
    </section>`;
  }

  // ------------------------------------------------------------------ war check
  function joinerRow(j, max, cls) {
    return `<div class="row jr ${cls || ''}" data-emp="${j.id}" tabindex="0" role="button">
      ${flag({id: j.id, flag: true, you: j.reason === 'You'}, 26)}
      <span class="nm">${esc(j.name)}<small>${esc(j.reason)}</small></span>
      <span class="v b1">${pw(j.power)}</span>${H.bar(j.power / max, cls === 'mine' ? '' : 'hot')}
    </div>`;
  }
  function warBox(c, e) {
    const w = c.war, out = w.stays_out || [];
    const sure = w.enemy_power, mine = w.ally_power;
    const max = Math.max(sure, mine, 1e-9);
    const rowsMax = Math.max(...w.enemies.map(j => j.power), ...out.map(j => j.power), ...w.allies.map(j => j.power), 1e-9);
    const stations = w.enemies.reduce((s, j) => { const x = find(e, j.id); return s + (x ? x.station_power || 0 : 0); }, 0);
    const verdict = sure > mine ? `They outgun you <b>${ratioText(sure, mine)}</b>` : `You outgun them <b>${ratioText(mine, sure)}</b>`;
    return `<section class="box dbl ewar">${H.ttl('War check: if you declare war on ' + c.name, w.blocked.length ? "CAN'T DECLARE NOW" : 'DECLARABLE')}
      ${w.blocked.length ? `<div class="wblk"><span class="stamp">BLOCKED</span><span>${w.blocked.map(esc).join(' · ')}</span></div>` : ''}
      <div class="wbal">
        <div class="wside mine"><span>YOUR SIDE</span><b>${pw(mine)}</b></div>
        <div class="wbar" aria-hidden="true"><i class="m" style="width:${(mine / max * 50).toFixed(2)}%"></i><i class="s" style="width:${(sure / max * 50).toFixed(2)}%"></i></div>
        <div class="wside them"><span>THEIR SIDE</span><b>${pw(sure)}</b></div>
      </div>
      <div class="wvd">${verdict}${(w.notes || []).map(n => `<span class="sep">·</span>${esc(n)}`).join('')}</div>
      <div class="wcols">
        <div><div class="sub">THEY FIGHT<span class="r">${w.enemies.length}</span></div>${w.enemies.map(j => joinerRow(j, rowsMax)).join('')}</div>
        <div><div class="sub">STAY OUT<span class="r">${out.length}</span></div>${out.length ? out.map(j => joinerRow(j, rowsMax, 'out')).join('') : '<div class="empty">Nobody else is tied to them</div>'}</div>
        <div><div class="sub">WITH YOU<span class="r">${w.allies.length}</span></div>${w.allies.map(j => joinerRow(j, rowsMax, 'mine')).join('')}</div>
      </div>
      <div class="wnote">Warships only, as the game counts fleet power. Their starbases and defence platforms add <b>${pw(stations)}</b> on defence.</div>
    </section>`;
  }

  // ------------------------------------------------------------------ side: wars and federations
  function warsBox(e) {
    const wars = [...e.wars].sort((a, b) => (b.involves_you - a.involves_you) || ((b.attacker_power + b.defender_power) - (a.attacker_power + a.defender_power)));
    const side = ps => ps.map(p => `<span class="wp" data-emp="${p.id}" role="button" tabindex="0" title="${esc(p.name)}${p.call && p.call !== 'Main party' ? ' · ' + esc(p.call) : ''} · ${A.num(p.power, 0)}">${flag({id: p.id, flag: true}, 20)}</span>`).join('');
    return `<section class="box ewrs">${H.ttl('Wars now', `${wars.length}`)}
      ${wars.length ? wars.map(w => {
        const t = Math.max(w.attacker_power + w.defender_power, 1e-9);
        return `<div class="wr${w.involves_you ? ' you' : ''}">
          <div class="wrt"><b>${esc(w.name)}</b><span>${esc(w.goal || '')}${w.start_date ? ` · since ${esc(w.start_date)}` : ''}</span></div>
          <div class="wrf"><span class="wfl">${side(w.attackers)}</span><span class="v b1">${pw(w.attacker_power)}</span><span class="wvs">VS</span><span class="v b1">${pw(w.defender_power)}</span><span class="wfl r">${side(w.defenders)}</span></div>
          <div class="wbb" aria-hidden="true"><i style="width:${(w.attacker_power / t * 100).toFixed(1)}%"></i></div>
        </div>`;
      }).join('') : '<div class="empty">The galaxy is at peace</div>'}
    </section>`;
  }
  function fedBox(e) {
    return `<section class="box efed">${H.ttl('Federations', `${e.federations.length}`)}
      ${e.federations.length ? e.federations.map(f => `<div class="fd">
        <div class="ft"><b>${esc(f.name)}</b><span class="v b1">${pw(f.total_power)}</span></div>
        <div class="fm">${f.members.map(m => `<span class="fmm${f.president && f.president.id === m.id ? ' pres' : ''}" data-emp="${m.id}" role="button" tabindex="0" title="${f.president && f.president.id === m.id ? 'President' : 'Member'}">${flag({id: m.id, flag: true}, 18)}<span>${esc(m.name)}</span></span>`).join('')}
        ${f.associates.map(m => `<span class="fmm asc" data-emp="${m.id}" role="button" tabindex="0" title="Associate: a non-aggression pact with every member. They don't fight for the federation, and it doesn't fight for them">${flag({id: m.id, flag: true}, 18)}<span>${esc(m.name)}</span><i>ASSOC.</i></span>`).join('')}</div>
      </div>`).join('') : '<div class="empty">No federations</div>'}
    </section>`;
  }

  // ------------------------------------------------------------------ view
  function render(el, st) {
    const e = data(st);
    if (!e) { el.innerHTML = '<div class="temp">NO EMPIRE DATA IN THIS SAVE.</div>'; return; }
    const c = pick(e);
    if (S.emp == null) S.emp = c.id;
    if (!c.war) S.ewar = false;
    const strongest = (e.groups.find(g => g.key === 'regular') || {empires: []}).empires[0];
    const atWar = e.wars.filter(w => w.involves_you).length;
    el.innerHTML = `<div class="emv">
      <header class="vh"><h1><span>EMPIRES</span></h1><span class="vs">Met <b>${e.met}</b> of ${e.listed} · <b>${esc(st.report.header.date || '–')}</b></span><span class="vr"></span>
        <div class="vx"><div class="tots">
          <div class="ro key"><b title="${A.num(e.you.power || 0, 0)}">${pw(e.you.power)}</b><span>Your fleet · #${e.you.power_rank || '–'}</span></div>
          ${strongest ? `<div class="ro"><b>${pw(strongest.power)}</b><span>Strongest empire</span></div>` : ''}
          <div class="ro"><b>${e.wars.length}</b><span>Wars in the galaxy</span></div>
          <div class="ro"><b class="${atWar ? 'hot' : ''}">${atWar}</b><span>Your wars</span></div>
        </div></div></header>
      ${list(e)}
      <div class="edos">${header(c, e.you)}${S.ewar && c.war ? warBox(c, e) : ''}
        <div class="egr">${fleetBox(c)}${designBox(c)}${speciesBox(c)}${planetBox(c)}${resBox(c)}</div>
      </div>
      <div class="eside">${warsBox(e)}${fedBox(e)}</div>
    </div>`;
    wire(el);
  }
  function wire(el) {
    el.querySelectorAll('[data-emp]').forEach(r => {
      const go = () => select(+r.dataset.emp, false);
      r.addEventListener('click', ev => { ev.preventDefault(); go(); });
      r.addEventListener('keydown', ev => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); go(); } });
    });
    const t = $('.etabs', el);
    if (t) t.addEventListener('click', ev => {
      const b = ev.target.closest('button[data-eg]'); if (!b) return;
      S.egrp = b.dataset.eg; LS.egrp = S.egrp;
      const g = data(S.st).groups.find(x => x.key === S.egrp);
      const first = g && (g.empires.find(x => x.met) || g.empires[0]);
      if (first) { S.emp = first.id; LS.emp = first.id; }
      S.ewar = false; MF.saveLS();
      MF.renderView('empires', false); MF.writeHash();
    });
    const w = $('[data-ewar]', el);
    if (w) w.addEventListener('click', () => { S.ewar = !S.ewar; MF.renderView('empires', false); MF.writeHash(); if (S.ewar) { const b = $('.ewar', el); if (b) b.scrollIntoView({block: 'nearest'}); } });
  }

  MF.views.empires = {render};
})();
