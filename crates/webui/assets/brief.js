/* Copy brief: the window that writes your empire up for an AI chat, section by section and part by
 * part. Keys: 1–9 sections · M markdown · J JSON · P preview · Enter copies.
 * The server writes the save's sections (POST /api/export with every switch); this file adds the
 * Overview's alerts and the galaxy map as the map view shows it. No size is guessed: the server's
 * parts are measured by POST /api/export/sizes, the alerts and map from their own text.
 * "Other empires" (everything · your intel · none) starts from wire control's setting and changes
 * the Empires section, the map, and every name of an empire you haven't met. */
(function () {
  'use strict';
  const A = window.Overseer, MF = window.MF, X = window.GAL, esc = A.esc, H = MF.H;
  if (!X) return;

  // ================================================================== the galaxy map, written out
  /* mapText(d, o, fmt, view): d = galaxy data for that "Other empires" view (GAL.loadView),
   * o = {area: 'yours'|'near'|'galaxy', jumps, lanes, gates, res, bases, threats, moves, coming, defence, politics, megas, monsters, clans,
   *   srv: {bases, wars, megas}: what the server's sections already say, so the map says it only once},
   * fmt = 'md' | 'json'. Each part also comes back alone in .parts, for the size beside its switch. */
  const k = v => v == null ? '?' : Math.abs(v) >= 1e6 ? (v / 1e6).toFixed(1).replace(/\.0$/, '') + 'M' : Math.abs(v) >= 1000 ? (v / 1000).toFixed(Math.abs(v) >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'k' : String(Math.round(v));
  const pct = v => Math.round(v * 100) + '%';
  const join = (v, w = 'and') => v.length < 2 ? (v[0] || '') : v.slice(0, -1).join(', ') + ' ' + w + ' ' + v[v.length - 1];
  const cap = s => s ? s[0].toUpperCase() + s.slice(1) : s;
  const plural = (n, w, ws) => `${n} ${n === 1 ? w : (ws || w + 's')}`;
  /* the monster checks read GAL.data: point it at this view's galaxy while writing */
  function mapText(d, o, fmt, view) {
    const keep = X.data;
    X.data = d;
    try { return brief(d, o, fmt, view); } finally { X.data = keep; }
  }

  function brief(d, o, fmt, view) {
    o = Object.assign({area: 'near', jumps: 3}, o || {});
    const srv = o.srv || {};
    const me = X.ME, mode = view || 'all';
    const sname = i => { const s = d.sys.get(+i); return s ? s.n : `System ${i}`; };
    const ename = id => id == null ? 'unclaimed' : X.isMe(id) ? 'you' : ((d.empires[String(id)] || {}).name || 'an unknown empire');
    const jumpsOf = i => d.jumps.has(+i) ? d.jumps.get(+i) : null;
    const inArea = i => o.area === 'galaxy' ? d.sys.has(+i) : o.area === 'yours' ? jumpsOf(i) === 0 : (jumpsOf(i) != null && jumpsOf(i) <= o.jumps);
    const area = d.systems.filter(s => inArea(s.id));
    const away = i => { const j = jumpsOf(i); return j == null ? 'not reachable by lane from you' : j === 0 ? (X.nomad() ? 'where you are' : 'in your space') : plural(j, 'jump') + ' from you'; };
    const boardName = id => { const b = d.boardBy.get(String(id)); return b ? (b.label || b.name) : (d.evBy.get(id) || {}).title || ename(id); };
    const tName = t => t === 'khan' ? 'the Great Khan' : t === 'worms' ? 'the Voidworm plague' : d.evBy.has(t) ? d.evBy.get(t).title : boardName(t);

    const P = {};   // part -> {md, json}
    const said = new Set();   // long facts already written by an earlier part, not to be repeated

    // ---- hyperlanes and borders: one line per system in the area, grouped by owner
    if (o.lanes) {
      const by = new Map();
      for (const s of area) { const key = s.o == null ? 'none' : String(s.o); if (!by.has(key)) by.set(key, []); by.get(key).push(s); }
      const order = [...by.keys()].sort((a, b) => (X.isMe(b) - X.isMe(a)) || (a === 'none') - (b === 'none') || by.get(b).length - by.get(a).length);
      const closed = d.closedSet;
      const nb = (s, t) => {
        const ts = d.sys.get(t); if (!ts) return null;
        const same = String(ts.o) === String(s.o);
        const tag = same ? '' : ts.o == null ? ' [unclaimed]' : ` [${ename(ts.o)}${closed.has(String(ts.o)) ? ', closed to you' : ''}]`;
        return ts.n + tag + (inArea(t) ? '' : ' (outside the area)');
      };
      let md = '### Hyperlanes and borders\n\n_Each line is a system and the systems its hyperlanes lead to. A neighbour in someone else\'s space carries its owner in brackets; "closed to you" means your ships may not enter._\n';
      const json = [];
      for (const key of order) {
        const list = by.get(key).sort((a, b) => a.n.localeCompare(b.n));
        md += `\n#### ${key === 'none' ? 'Unclaimed' : cap(ename(key))}${X.isMe(key) ? '' : ''} (${plural(list.length, 'system')})\n\n`;
        for (const s of list) {
          const n = s.l.map(t => nb(s, t)).filter(Boolean);
          md += `- ${s.n}: ${n.join(', ') || 'no hyperlanes'}\n`;
          json.push({system: s.n, owner: key === 'none' ? null : ename(key), lanes: s.l.filter(t => d.sys.has(t)).map(t => sname(t))});
        }
      }
      P.lanes = {md: md + '\n', json};
    }

    // ---- wormholes, L-gates, gateways and hyper relays
    if (o.gates) {
      const G = d.gates, N = G.notes || {};
      const worms = d.wormPairs.filter(w => inArea(w.a) || inArea(w.b));
      const lg = G.lgate.filter(g => inArea(g.sys)), gw = G.gateway.filter(g => inArea(g.sys)), rl = G.relay.filter(inArea);
      let md = '### Wormholes, gates and relays\n\n';
      md += `- Wormholes (${worms.length}${o.area === 'galaxy' ? '' : ' with an end in the area'}): ${worms.map(w => `${sname(w.a)} [${ename(d.sys.get(w.a).o)}] ↔ ${sname(w.b)} [${ename(d.sys.get(w.b).o)}]`).join('; ') || 'none'}.${worms.length && N.worm ? ' ' + N.worm : ''}\n`;
      md += `- L-Gates (${lg.length}): ${lg.map(g => `${sname(g.sys)} (${g.active ? 'open' : 'sealed'}, ${g.owner ? ename(g.owner) : 'unclaimed'})`).join('; ') || 'none'}.${lg.length && N.lgate ? ' ' + N.lgate : ''}\n`;
      md += `- Gateways (${gw.length}): ${gw.map(g => `${sname(g.sys)} (${g.ruined ? 'ruined' : 'working'}, ${g.o ? ename(g.o) : 'unclaimed'})`).join('; ') || 'none'}.${gw.length && N.gateway ? ' ' + N.gateway : ''}\n`;
      md += `- Hyper relays (${rl.length}): ${rl.map(sname).join(', ') || 'none'}.${rl.length ? ' Ships jump between relays in neighbouring systems.' : ''}\n\n`;
      P.gates = {md, json: {wormholes: worms.map(w => [sname(w.a), sname(w.b)]), lgates: lg.map(g => ({system: sname(g.sys), open: g.active, owner: g.owner ? ename(g.owner) : null})),
        gateways: gw.map(g => ({system: sname(g.sys), ruined: g.ruined, owner: g.o ? ename(g.o) : null})), relays: rl.map(sname), notes: N}};
    }

    // ---- what each system makes, holds untapped, and the worlds in it
    if (o.res) {
      const rn = key => d.resName.get(key) || key.replace(/_/g, ' ');
      const list = (m, f) => Object.entries(m).filter(([, v]) => f(v)).sort((a, b) => b[1] - a[1]).map(([r, v]) => `${rn(r)} ${k(v)}`).join(', ');
      let md = '### Resources by system\n\n_Makes: what it makes a month now (colonies, stations and megastructures). Untapped: orbital deposits no station works yet. Worlds: planets you could live on, with their habitability for your main species._\n\n';
      const json = [];
      for (const s of area.sort((a, b) => (jumpsOf(a.id) || 0) - (jumpsOf(b.id) || 0) || a.n.localeCompare(b.n))) {
        const x = d.sxBy.get(s.id) || {}; if (x.low) continue;
        const makes = d.makes.get(s.id) || {}, unt = {};
        for (const [r, [a, b]] of Object.entries(x.dep || {})) if (a - b >= 1 && !X.collects(x, r)) unt[r] = a - b;
        const worlds = (x.pl || []).filter(p => p.hab != null && p.hab > 0 && !p.o).map(p => `${p.n} (${p.c}, size ${p.s}, ${p.hab}%)`);
        const cols = (x.pl || []).filter(p => p.o != null && p.pop).map(p => `${p.n} (${X.isMe(p.o) ? 'your' : ename(p.o) + "'s"} colony, ${k(p.pop)} pops)`);
        const a = list(makes, v => v >= 0.5), u = list(unt, () => true);
        if (!a && !u && !worlds.length && !cols.length) continue;
        md += `- ${s.n} [${ename(s.o)}, ${away(s.id)}]:${a ? ' makes ' + a + '.' : ''}${u ? ' Untapped: ' + u + '.' : ''}${worlds.length ? ' Worlds: ' + worlds.join(', ') + '.' : ''}${cols.length ? ' Colonies: ' + cols.join(', ') + '.' : ''}\n`;
        json.push({system: s.n, owner: s.o == null ? null : ename(s.o), jumps: jumpsOf(s.id), makes, untapped: unt, worlds, colonies: cols});
      }
      P.res = {md: md + '\n', json};
    }

    // ---- starbases: everyone's upgraded ones in the area, outposts counted
    if (o.bases) {
      const ups = [], outs = new Map();
      for (const s of area) {
        const sb = (d.sxBy.get(s.id) || {}).sb; if (!sb) continue;
        if (sb.lvl === 'Outpost') { outs.set(sb.o, (outs.get(sb.o) || 0) + 1); continue; }
        ups.push([s, sb]);
      }
      ups.sort((a, b) => (X.isMe(b[1].o) - X.isMe(a[1].o)) || (jumpsOf(a[0].id) || 0) - (jumpsOf(b[0].id) || 0));
      const cnt = v => { const m = new Map(); for (const [, n] of v) m.set(n, (m.get(n) || 0) + 1); return [...m].map(([n, c]) => c > 1 ? `${c}× ${n}` : n).join(', '); };
      let md = `### Starbases\n\n_Upgraded starbases in the area, yours first${srv.bases ? ' (their modules and buildings are under Starbases above)' : ''}. Role: what its modules make it (a bastion holds a chokepoint; a shipyard builds; an anchorage raises naval capacity)._\n\n`;
      for (const [s, sb] of ups) {
        // yours: the Starbases section already lists modules, buildings and platforms
        const brief1 = srv.bases && X.isMe(sb.o);
        md += `- ${s.n} [${ename(sb.o)}${X.isMe(sb.o) ? '' : ', ' + away(s.id)}]: ${sb.unseen ? 'level and modules beyond your intel' : `${sb.lvl}, ${sb.role.name}${sb.role.mix ? ' (' + sb.role.mix + ')' : ''}, defence ${k(sb.def)}${brief1 ? '' : `${sb.plat ? `, ${sb.plat} defence platforms` : ''}${sb.mods.length ? '; modules ' + cnt(sb.mods) : ''}${sb.blds.length ? '; buildings ' + cnt(sb.blds) : ''}`}`}\n`;
      }
      // nomads' stations stand in systems they don't own; yours are in the Starbases section
      const noms = (d.nomads || []).filter(n => inArea(n.sys) && !(srv.bases && X.isMe(n.o))), kinds = new Map();
      for (const n of noms) { const w = `${ename(n.o)}: ${n.k === 'ark' ? 'arkship' : 'waystation'}`; if (!kinds.has(w)) kinds.set(w, []); kinds.get(w).push(sname(n.sys)); }
      if (kinds.size) md += `- Nomads' stations, which own no system: ${[...kinds].map(([w, l]) => `${w}${l.length > 1 ? 's' : ''} at ${l.join(', ')}`).join('; ')}\n`;
      if (outs.size) md += `- Outposts: ${[...outs].sort((a, b) => X.isMe(b[0]) - X.isMe(a[0]) || b[1] - a[1]).map(([o2, n]) => `${ename(o2)} ${n}`).join(', ')}\n`;
      P.bases = {md: md + '\n', json: {starbases: ups.map(([s, sb]) => ({system: s.n, owner: ename(sb.o), level: sb.unseen ? null : sb.lvl, role: sb.unseen ? null : sb.role.name, defence: sb.unseen ? null : sb.def, platforms: sb.plat, modules: sb.mods.map(m => m[1]), buildings: sb.blds.map(b => b[1])})), outposts: Object.fromEntries([...outs].map(([o2, n]) => [ename(o2), n]))}};
    }

    // ---- who to fortify against, watch or ignore
    if (o.threats) {
      const facts = b => { const seen = new Set(String(b.why).replace(/\.$/, '').split(/\.\s+|,\s+/)); return (b.facts || []).map(f => String(f).replace(/\.$/, '')).filter(f => !seen.has(f) && seen.add(f) && !/^Their side's fleet/.test(f)); };
      const card = b => { const f = facts(b); return `- **${b.label || b.name}**${b.kind === 'fallen' ? ' (fallen empire)' : b.kind === 'marauders' ? ' (marauders)' : ''}${b.jumps != null ? `, ${plural(b.jumps, 'jump')} away` : ''}: ${String(b.why).replace(/\.$/, '')}.${f.length ? ' ' + f.join('. ') + '.' : ''}${b.pw && !f.some(x => /^Fleet/.test(x)) ? ` Fleet ${b.pw.toLowerCase()} next to yours.` : ''}${b.act && !(o.moves && d.moves.some(m => m.title === String(b.act).replace(/\.$/, ''))) ? ` What to do: ${String(b.act).replace(/\.$/, '')}.` : ''}\n`; };
      let md = `### Who to fortify against, watch or ignore\n\n_Your fleet: ${k(d.you.power)}. Fortify: could and might attack you. Watch: strong or unpredictable, not a danger yet. Ignore: can't or won't reach you._\n\n`;
      for (const [lv, title] of [['fortify', 'Fortify against'], ['watch', 'Watch']]) {
        const l = d.levels[lv]; if (!l.length) continue;
        md += `#### ${title} (${l.length})\n\n${l.map(card).join('')}\n`;
      }
      const ig = d.levels.ignore;
      if (ig.length) md += `#### Ignore (${ig.length})\n\n${ig.map(b => `- ${b.label || b.name}: ${b.why}`).join('\n')}\n\n`;
      for (const b of d.levels.fortify.concat(d.levels.watch)) for (const f of [b.why].concat(b.facts || [])) said.add(String(f).replace(/\.$/, ''));
      for (const b of ig) said.add(String(b.why).replace(/\.$/, ''));
      P.threats = {md, json: d.board.map(b => ({name: b.label || b.name, level: b.level, kind: b.kind, power: b.pw ? null : (b.side || b.power), power_word: b.pw || null, jumps: b.jumps, why: b.why, facts: b.facts, todo: b.act || null}))};
    }

    // ---- moves: what to do, what to consider, what to skip
    if (o.moves && d.moves.length) {
      const V = {do: 'Do', consider: 'Consider', skip: 'Skip'};
      let md = '### Moves: what to do next\n\n';
      for (const m of d.moves) {
        md += `- **${m.title}** (${V[m.verdict] || m.verdict}, ${m.when}): ${m.one}${m.facts && m.facts.length ? ' ' + m.facts.join('. ') + '.' : ''}`;
        if (m.rows && m.rows.length) md += ' ' + m.rows.map(r => `${r.name} (${r.owner}, ${plural(r.jumps, 'jump')}): ${r.why}`).join('; ') + '.';
        md += '\n';
      }
      P.moves = {md: md + '\n', json: d.moves.map(m => ({title: m.title, verdict: m.verdict, when: m.when, summary: m.one, facts: m.facts, rows: m.rows || undefined}))};
    }

    // ---- coming: events that can strike, and the timeline
    if (o.coming) {
      let md = '### Coming: events and timeline\n\n';
      for (const e0 of d.events) {
        const e = Object.assign({}, e0, {facts: (e0.facts || []).filter(f => !(String(f).length >= 40 && said.has(String(f).replace(/\.$/, ''))))});
        md += `- **${e.title}** (${e.level}, ${e.when}${e.jumps != null ? `, ${plural(e.jumps, 'jump')} from you` : ''}${e.power ? `, fleet ${e.pw ? e.pw.toLowerCase() : k(e.power)}` : ''}): ${e.odds ? e.odds + '. ' : ''}${(e.facts || []).join('. ')}${e.facts && e.facts.length ? '.' : ''}${e.do && e.do.length ? ' What to do: ' + e.do.join('; ') + '.' : ''}\n`;
      }
      if (d.timeline.length) md += `\nTimeline:\n${d.timeline.map(t => `- ${t.date}: ${t.title}${t.note ? ' (' + t.note + ')' : ''}`).join('\n')}\n`;
      P.coming = {md: md + '\n', json: {events: d.events.map(e => ({title: e.title, level: e.level, when: e.when, odds: e.odds, jumps: e.jumps, power: e.power, facts: e.facts, todo: e.do})), timeline: d.timeline.map(t => ({date: t.date, what: t.title, note: t.note}))}};
    }

    // ---- defence plan: where forts go, and the forts you have
    if (o.defence) {
      const fp = d.fortplan;
      const W = {now: 'Build now', next: 'Next, over your limit', event: 'If an event fires'};
      const role = r => `${r.role === 'front' ? 'front line' : 'backup'} against ${tName(r.t)}, keeps ${plural(r.colonies, 'colony', 'colonies')} (${k(r.pops)} pops) behind it`;
      let md = `### Defence plan\n\n- Starbases: ${k(fp.used)} of ${k(fp.cap)} used, ${fp.free} free. Each one over the limit raises the upkeep of all of them.\n`;
      const sites = fp.sites.filter(x => x.when !== 'event' || x.roles.some(r => r.role === 'front'));
      for (const w of ['now', 'next', 'event']) {
        const l = sites.filter(x => (x.when === 'now' && x.slot === 'over' ? 'next' : x.when) === w); if (!l.length) continue;
        md += `- ${W[w]}: ${l.map(x => `${sname(x.sys)} (${x.roles.map(role).join('; ')}${x.heavy ? '; worth a heavy fort' : ''}${x.val ? '; in it: ' + (x.val === 'stations' ? 'mining and research stations' : 'a ' + x.val) : ''})`).join(' · ')}\n`;
      }
      if (d.forts.length) md += `- Forts you have: ${d.forts.map(f => `${f.name} (${f.level}, ${f.role.name}${f.def ? ', defence ' + k(f.def) : ''}${f.job === 'holds' ? ', holds a choke against ' + join(f.vs) : f.vs.length ? ', faces ' + join(f.vs) : ''}${f.soft ? '; holds a choke but is not built as a bastion' : ''})`).join('; ')}\n`;
      for (const t of d.def) {
        md += `- Against ${t.name} (${t.rating}): ${t.line1.length ? 'hold the front at ' + join(t.line1.map(sname)) : 'no front fort needed'}${t.backup.length ? ', backup at ' + join(t.backup.map(sname)) + ` (keeps ${plural(t.backup_saves.colonies, 'colony', 'colonies')} safe if the front falls)` : ''}${t.between.length ? `; ${plural(t.between_sum.systems, 'system')} and ${plural(t.between_sum.colonies, 'colony', 'colonies')} sit between the two` : ''}${t.given_up.length ? `; ${plural(t.given_up_sum.systems, 'system')} would be given up` : ''}.\n`;
      }
      P.defence = {md: md + '\n', json: {starbases: {used: fp.used, cap: fp.cap, free: fp.free}, sites: fp.sites.map(x => ({system: sname(x.sys), when: x.when, slot: x.slot, heavy: x.heavy, holds: x.val, roles: x.roles.map(r => ({against: tName(r.t), role: r.role, colonies: r.colonies, pops: r.pops}))})),
        forts: d.forts.map(f => ({system: f.name, level: f.level, role: f.role.name, defence: f.def, job: f.job, against: f.vs})), lines: d.def.map(t => ({against: t.name, rating: t.rating, front: t.line1.map(sname), backup: t.backup.map(sname), between: t.between.map(sname), given_up: t.given_up.map(sname)}))}};
    }

    // ---- politics: wars, plans, federations, pacts, subjects, rivals, blocs
    if (o.politics) {
      const p = d.pol, side = v => v.map(x => `${x.name} ${x.w ? x.w.toLowerCase() : k(x.power)}${x.call && x.call !== 'Main party' ? ' (' + x.call + ')' : ''}`).join(', ');
      const pair = ([a, b]) => `${ename(a)} – ${ename(b)}`;
      let md = '### Politics\n\n';
      if (p.wars.length && srv.wars) md += `Wars: ${plural(p.wars.length, 'war')}, listed under Empires › Wars now.\n\n`;
      else if (p.wars.length) md += `Wars:\n${p.wars.map(w => `- ${w.name}${w.you ? ' (YOU ARE IN IT)' : ''}: ${w.goal}, since ${w.since}. Attackers ${side(w.a)} vs defenders ${side(w.d)}. War exhaustion ${w.ex[0]}% / ${w.ex[1]}%.`).join('\n')}\n\n`;
      if (p.plans.length) md += `Wars being planned:\n${p.plans.map(x => `- ${ename(x.a)} plans war on ${ename(x.b)} for ${x.date}${x.note ? '. ' + x.note : ''}`).join('\n')}\n\n`;
      const fedOf = name => p.feds.find(f => f.name === name);
      if (p.feds.length && !(p.blocs && p.blocs.length)) md += `Federations:\n${p.feds.map(f => `- ${f.name}: ${f.members.map(ename).join(', ')}${f.assoc.length ? '; associates ' + f.assoc.map(ename).join(', ') : ''}; fleet ${f.w ? f.w.toLowerCase() : k(f.power)}`).join('\n')}\n\n`;
      if (p.pacts.length) md += `Defensive pacts: ${p.pacts.map(pair).join('; ')}\n`;
      if (p.alliances.length) md += `Alliances: ${p.alliances.map(pair).join('; ')}\n`;
      if (p.subjects.length) md += `Overlord – subject: ${p.subjects.map(pair).join('; ')}\n`;
      const myRiv = p.rivals.filter(([a, b]) => X.isMe(a) || X.isMe(b));
      if (p.rivals.length) md += `Rivalries: ${p.rivals.map(pair).join('; ')}\n`;
      if (p.blocs && p.blocs.length) md += `\nBlocs (empires bound to fight together, by war check's rules):\n${p.blocs.map(b => { const f = b.fed && fedOf(b.fed); return `- ${b.fed || ename(b.lead) + "'s bloc"} (${b.ties.join(', ')}): ${b.members.map(ename).join(', ')}; fleet ${b.w ? b.w.toLowerCase() : k(b.power)}${f && f.assoc.length ? `; associates ${f.assoc.map(ename).join(', ')} (non-aggression only: they don't fight)` : ''}`; }).join('\n')}\n`;
      const mine = p.defends && p.defends[me];
      if (mine) md += `\nBound to defend you: ${mine.side.filter(x => !X.isMe(x.id)).map(x => `${ename(x.id)} (${x.why})`).join(', ') || 'nobody'}.\n`;
      P.politics = {md: md + '\n', json: {wars: p.wars, plans: p.plans.map(x => ({attacker: ename(x.a), target: ename(x.b), date: x.date, note: x.note})), federations: p.feds.map(f => ({name: f.name, members: f.members.map(ename), associates: f.assoc.map(ename), power: f.power})),
        pacts: p.pacts.map(x => x.map(ename)), alliances: p.alliances.map(x => x.map(ename)), subjects: p.subjects.map(x => x.map(ename)), rivals: p.rivals.map(x => x.map(ename)),
        blocs: (p.blocs || []).map(b => ({name: b.fed || null, lead: ename(b.lead), ties: b.ties, members: b.members.map(ename), power: b.power}))}};
    }

    // ---- megastructures in the area, with the map's verdict
    if (o.megas) {
      const V = {good: 'Worth it', ok: 'Pays its way', waste: 'Costs more than it makes', ruined: 'Ruined', utility: 'No output'};
      const l = d.megas.filter(m => inArea(m.sys) && !(srv.megas && X.isMe(m.o))).sort((a, b) => (X.isMe(b.o) - X.isMe(a.o)) || ['good', 'ok', 'waste', 'utility', 'ruined'].indexOf(a.verdict) - ['good', 'ok', 'waste', 'utility', 'ruined'].indexOf(b.verdict));
      let md = `### Megastructures on the map\n\n${srv.megas ? '_Other empires\' and unclaimed ones; yours are under Megastructures above._\n\n' : ''}`;
      md += l.map(m => `- ${m.name} at ${sname(m.sys)} [${ename(m.o)}${X.isMe(m.o) ? '' : ', ' + away(m.sys)}]${m.building != null ? ' (being built)' : ''}: ${V[m.verdict] || m.verdict}. ${m.why}${m.net != null ? ` Output minus upkeep: ${m.net >= 0 ? '+' : ''}${k(m.net)} a month.` : ''}`).join('\n') || '- None in the area';
      P.megas = {md: md + '\n\n', json: l.map(m => ({name: m.name, system: sname(m.sys), owner: ename(m.o), verdict: m.verdict, why: m.why, net: m.net}))};
    }

    // ---- monsters, and marauder clans (empires in the game, not monsters, but fought and dealt with the same way):
    // strength, what hurts them, and what your empire can do about them
    const ST = {open: 'You can', later: 'Not yet', used: 'Done', closed: 'Not for you'};
    const beasts = (list, title, none) => {
      const l = list.filter(c => c.fleets.some(f => inArea(f.sys))).sort((a, b) => b.hostile - a.hostile || b.power - a.power);
      let md = `### ${title}\n\n`;
      const json = [];
      for (const c of l) {
        const all = [...new Set(c.fleets.map(f => f.sys))].filter(s => d.sys.has(s));
        const where = all.filter(inArea).sort((a, b) => (jumpsOf(a) ?? 99) - (jumpsOf(b) ?? 99)), rest = c.fleets.filter(f => !inArea(f.sys)).length;
        const L = (d.lore || {})[c.type] || {};
        // fleet power counts warships only, as the game does; stations sit still and are said apart
        const moving = c.fleets.filter(f => !f.station).length, fixed = c.fleets.length - moving;
        const strength = [moving ? `fleet ${k(c.power)} in ${plural(moving, 'group')}` : '', fixed ? `${plural(fixed, 'station')} that ${fixed === 1 ? "doesn't" : "don't"} move (${k(c.stations || 0)})` : ''].filter(Boolean).join(', plus ');
        let t = `- **${c.name}** (${c.hostile ? 'hostile' : 'not hostile'}${c.moves ? ', roams' : ', stays put'}): ${strength || 'no fleet'} at ${where.slice(0, 5).map(s => `${sname(s)} (${away(s)})`).join(', ')}${where.length > 5 ? ` and ${where.length - 5} more systems` : ''}${rest ? `; ${plural(rest, 'more group')} elsewhere` : ''}.`;
        const P2 = c.pools, tot = P2 ? P2.hull + P2.armor + P2.shield : 0;
        if (c.hostile && tot > 0) {
          t += ` Made of ${pct(P2.shield / tot)} shields, ${pct(P2.armor / tot)} armour, ${pct(P2.hull / tot)} hull (${k(tot)} in all)${P2.evasion >= 20 ? `, dodges ${Math.round(P2.evasion)}% of shots` : ''}.`;
          const hw = (c.hit_with || []).filter(h => h.value > 0).sort((a, b) => b.value - a.value);
          if (hw.length) t += ` Hit it with ${hw.slice(0, 3).map(h => `${h.label.toLowerCase()} (×${h.value.toFixed(2)}${h.have ? `, you have ${h.part}` : ''})`).join(', ')}${hw.length > 3 ? `; weakest against it: ${hw[hw.length - 1].label.toLowerCase()} (×${hw[hw.length - 1].value.toFixed(2)})` : ''}.`;
          const pr = c.protect || {}, pro = [];
          if (pr.pass_shield >= .6) pro.push(`${pct(pr.pass_shield)} of its damage goes straight through shields`); else if (pr.shield >= 1.5) pro.push(`its weapons do ×${pr.shield.toFixed(1)} to shields`); else if (pr.shield && pr.shield <= .6) pro.push(`its weapons do only ×${pr.shield.toFixed(1)} to shields`);
          if (pr.pass_armor >= .6) pro.push(`${pct(pr.pass_armor)} goes straight through armour`); else if (pr.armor >= 1.5) pro.push(`its weapons do ×${pr.armor.toFixed(1)} to armour`); else if (pr.armor && pr.armor <= .6) pro.push(`its weapons do only ×${pr.armor.toFixed(1)} to armour`);
          if (pr.missile >= .25) pro.push(`${pct(pr.missile)} of its damage is missiles (point defence helps)`);
          if (pr.craft >= .15) pro.push(`${pct(pr.craft)} is strike craft (flak helps)`);
          if (pr.short >= .3) pro.push(`${pct(pr.short)} is close range (keep your distance)`);
          if (pro.length) t += ` Protecting your ships: ${pro.join('; ')}.`;
        }
        if (L.what) t += ' ' + L.what;
        const opts = [];
        if (L.options && L.options.length && X.optCheck) {
          if (X.creBody) X.creBody(c);   // sets the creature the checks look at
          const shut = [], passed = new Map();
          for (const op of L.options) {
            const e = X.optCheck(op, c.type);
            opts.push({name: op.name, state: ST[e.st] || e.st, why: e.why, gives: op.gives});
            // what your empire can never do is named once, not explained
            if (e.st === 'closed') { shut.push(op.name); continue; }
            // and so is a road you closed with an earlier choice ("You chose Study them instead")
            const instead = (e.why || []).map(w => /^You chose (.+) instead$/.exec(w)).find(Boolean);
            if (instead) { passed.set(instead[1], [...(passed.get(instead[1]) || []), op.name]); continue; }
            t += `\n  - ${op.name} [${ST[e.st] || e.st}${e.why && e.why.length ? ': ' + e.why.join('; ') : ''}]: ${op.gives}`;
          }
          for (const [chose, ops] of passed) t += `\n  - Closed when you chose ${chose}: ${ops.join(', ')}`;
          if (shut.length) t += `\n  - Not for your empire: ${shut.join(', ')}`;
        }
        if (L.kill && L.kill.gives) t += `\n  - If you kill it: ${L.kill.gives}${L.kill.risk && !/^none/i.test(L.kill.risk) ? ' Watch out: ' + L.kill.risk : ''}`;
        md += t + '\n';
        json.push({name: c.name, hostile: c.hostile, roams: c.moves, power: c.power, stations: c.stations || 0, where: where.map(sname), pools: c.pools, weapons: (c.hit_with || []).map(h => ({weapon: h.label, damage: h.value, you_have: h.have ? h.part : null})), options: opts, kill: L.kill || null});
      }
      if (!l.length) md += `- ${none}\n`;
      return {md: md + '\n', json};
    };
    if (o.monsters) P.monsters = beasts(d.creatures, 'Monsters', 'None in the area');
    if (o.clans) P.clans = beasts(d.marauders || [], 'Marauder clans', 'No marauder clan in the area');

    const scope = o.area === 'galaxy' ? `the whole galaxy (${plural(d.systems.length, 'system')})` : o.area === 'yours' ? `your space (${plural(area.length, 'system')})` : `your space and everything within ${plural(o.jumps, 'jump')} of it (${plural(area.length, 'system')})`;
    const head = `## Galaxy map\n\n_As the map view shows it on ${d.date}${mode === 'intel' ? ', as far as your intel reaches' : mode === 'off' ? ', with other empires hidden' : ''}. Area: ${scope}. Jumps count hyperlanes from your nearest system, ignoring borders._\n\n`;
    const ORDER = ['threats', 'moves', 'coming', 'defence', 'politics', 'lanes', 'gates', 'bases', 'res', 'megas', 'monsters', 'clans'];
    const on = ORDER.filter(p => P[p]);
    if (fmt === 'json') {
      const j = {area: o.area === 'galaxy' ? 'galaxy' : o.area === 'yours' ? 'your space' : `within ${o.jumps} jumps of your space`, view: mode};
      for (const p of on) j[p] = P[p].json;
      return {text: j, parts: Object.fromEntries(on.map(p => [p, JSON.stringify(P[p].json).length]))};
    }
    return {text: on.length ? head + on.map(p => P[p].md).join('') : '', parts: Object.fromEntries(on.map(p => [p, P[p].md.length])), head: head.length};
  }

  // ================================================================== the parts
  /* cfg: the export option it switches (export.toml's group.name) · f: always in its section ·
   * off: off when export.toml doesn't say (the map's parts) · grp: the heading it sits under */
  const TREE = [
    {key: 'summary', name: 'Empire summary', always: true, parts: [
      {k: 'head', name: 'Empire, government, ethics, civics, origin', f: 1},
      {k: 'setup', name: 'Game setup', d: 'Galaxy size, difficulty, crises, rules', cfg: 'sections.game_setup', whole: 'game_setup'}]},
    {key: 'overview', name: 'Needs attention', parts: [
      {k: 'level', seg: [['serious', 'CRITICAL + SERIOUS'], ['warning', '+ WARNINGS'], ['info', '+ NOTES']], name: 'Alerts'}]},
    {key: 'economy', name: 'Economy', parts: [
      {k: 'res', name: 'Resources', d: 'Stock, income, expenses, net', f: 'economy'},
      {k: 'stats', name: 'Empire size and capacity', d: 'Colonies, pops, naval and starbase capacity', cfg: 'economy.show_empire_stats'},
      {k: 'budget', name: 'Budget by source', d: 'Income and expenses per budget line', cfg: 'economy.show_budget_breakdown'},
      {k: 'mup', name: 'Megastructure upkeep', d: 'And what is being built', cfg: 'economy.show_megastructures'},
      {k: 'colprod', name: 'Colony output', d: 'Net a month, colony by colony', cfg: 'economy.show_colony_production'},
      {k: 'pol', name: 'Policies and edicts', cfg: 'economy.show_policies_and_edicts'}]},
    {key: 'planets', name: 'Planets', parts: [
      {k: 'which', colonies: 1, name: 'Colonies'},
      {k: 'hab', name: 'Habitability', grp: 'Each colony', cfg: 'planets.show_habitability'},
      {k: 'dist', name: 'Districts and zones', grp: 'Each colony', cfg: 'planets.show_districts'},
      {k: 'bld', name: 'Buildings', grp: 'Each colony', cfg: 'planets.show_buildings'},
      {k: 'cons', name: 'Construction queue', grp: 'Each colony', cfg: 'planets.show_construction'},
      {k: 'popg', name: 'Pops by species and stratum', grp: 'Each colony', cfg: 'planets.show_pop_groups'},
      {k: 'jobs', name: 'Jobs', grp: 'Each colony', cfg: 'planets.show_jobs'},
      {k: 'ejobs', name: 'Empty unlimited jobs', d: 'Civilian and other jobs nobody works', grp: 'Each colony', cfg: 'planets.show_empty_unlimited_jobs'},
      {k: 'prod', name: 'Production and upkeep', grp: 'Each colony', cfg: 'planets.show_production'},
      {k: 'nw', name: 'Worlds to settle now', grp: 'New worlds', cfg: 'colonization.show_settle'},
      {k: 'tf', name: 'Worlds to terraform first', grp: 'New worlds', cfg: 'colonization.show_terraform'},
      {k: 'best', name: 'Strongest worlds you could have', grp: 'New worlds', cfg: 'colonization.show_best'}]},
    {key: 'people', name: 'People', parts: [
      {k: 'strata', name: 'Empire totals by stratum', d: 'The whole empire: count, happiness, last month\'s growth', f: 'people'},
      {k: 'species', name: 'Species', d: 'Pops, share, happiness', cfg: 'people.show_species'},
      {k: 'rights', name: 'Every species right', d: 'Off keeps living standard and citizenship', cfg: 'people.show_rights', needs: 'species'},
      {k: 'ethics', name: 'Ethics and drift', d: 'Now, where drift takes them, worlds pulled away', cfg: 'people.show_ethics'},
      {k: 'factions', name: 'Factions', d: 'Approval and what it does, ones about to form', cfg: 'people.show_factions'},
      {k: 'demands', name: 'Why each faction approves', d: 'Demands met and not met, and modifiers', cfg: 'people.show_demands', needs: 'factions'},
      {k: 'fixes', name: 'What to fix', d: 'What is costing approval and unity, and how to fix it', cfg: 'people.show_fixes'},
      {k: 'levers', name: 'Pushing your ethics', d: 'Every lever toward your ethics, in use or not', cfg: 'people.show_levers'}]},
    {key: 'megastructures', name: 'Megastructures', parts: [
      {k: 'stages', name: 'Yours, stages still to build', d: 'What each next stage makes, costs and pays back', cfg: 'megastructures.show_stages'},
      {k: 'next', name: 'What to build next', d: 'Best value first', cfg: 'megastructures.show_build_next'},
      {k: 'locked', name: 'Not available yet', d: 'And what unlocks each', cfg: 'megastructures.show_locked'},
      {k: 'places', name: 'Best places', d: 'For the ones that need a particular spot', cfg: 'megastructures.show_places'}]},
    {key: 'military', name: 'Military', parts: [
      {k: 'mil', name: 'Military fleets', d: 'Ships, power, admiral, location', grp: 'Fleets', cfg: 'fleets.show_military'},
      {k: 'fdesigns', name: 'Ship designs per fleet', d: 'Weapons and modules, long', grp: 'Fleets', cfg: 'fleets.show_designs', needs: 'mil'},
      {k: 'civ', name: 'Civilian fleets', d: 'Science and construction ships', grp: 'Fleets', cfg: 'fleets.show_civilian'},
      {k: 'orders', name: 'Current orders', d: 'What each fleet is doing', grp: 'Fleets', cfg: 'fleets.show_orders'},
      {k: 'stations', name: 'Station count', d: 'Mining and research stations', grp: 'Fleets', cfg: 'fleets.show_stations_summary'},
      {k: 'sb', name: 'Your starbases', d: 'Modules, buildings, platforms', grp: 'Starbases', cfg: 'sections.starbases', whole: 'starbases'},
      {k: 'outposts', name: 'Outposts as rows', d: 'Instead of a one-line count', grp: 'Starbases', cfg: 'starbases.include_outposts', needs: 'sb'},
      {k: 'sbcons', name: 'Starbase construction', grp: 'Starbases', cfg: 'starbases.show_construction', needs: 'sb'}]},
    {key: 'empires', name: 'Empires', parts: [
      {k: 'list', name: 'Empires you have met', d: 'Government, fleet, colonies, relation', f: 'empires'},
      {k: 'warcheck', name: 'War check', d: 'If you declared war on each: who fights', cfg: 'empires.show_war_check'},
      {k: 'feds', name: 'Federations', cfg: 'empires.show_federations'},
      {k: 'wars', name: 'Wars now', cfg: 'empires.show_wars'},
      {k: 'species', name: 'Species and climate', cfg: 'empires.show_species'},
      {k: 'econ', name: 'Their economies', d: 'Stockpiles, net, biggest colonies', cfg: 'empires.show_economy'},
      {k: 'designs', name: 'Their ship designs', d: 'Long', cfg: 'empires.show_designs'},
      {k: 'unmet', name: 'Empires you haven\'t met', d: 'The save knows them; the game wouldn\'t show them', cfg: 'empires.include_unmet', all: 1}]},
    {key: 'research', name: 'Research', parts: [
      {k: 'areas', name: 'Each area now', d: 'Speed, cost for you, time left', f: 'research'},
      {k: 'options', name: 'Options on offer', cfg: 'research.show_options'},
      {k: 'queue', name: 'Queue', cfg: 'research.show_queue'},
      {k: 'stored', name: 'Stored points', cfg: 'research.show_stored_points'},
      {k: 'trad', name: 'Traditions', cfg: 'sections.traditions', g: 'research'},
      {k: 'done', name: 'Every tech researched', d: 'Long', cfg: 'research.show_researched_list'}]},
    {key: 'map', name: 'Galaxy map', parts: [
      {k: 'area', area: 1, name: 'Area'},
      {k: 'lanes', name: 'Hyperlanes and borders', d: 'Every lane in the area, for route questions', off: 1, grp: 'The galaxy'},
      {k: 'gates', name: 'Wormholes, gates, relays', grp: 'The galaxy'},
      {k: 'bases', name: 'Starbases', d: 'Everyone\'s, with their role', grp: 'The galaxy'},
      {k: 'res', name: 'Resources by system', d: 'What each makes, untapped deposits, worlds', off: 1, grp: 'The galaxy'},
      {k: 'threats', name: 'Who to fortify against', d: 'Fortify, watch, ignore, and why', grp: 'Verdicts'},
      {k: 'moves', name: 'Moves', d: 'What to do, consider, skip', grp: 'Verdicts'},
      {k: 'coming', name: 'Coming', d: 'Events and timeline', grp: 'Verdicts'},
      {k: 'defence', name: 'Defence plan', d: 'Where forts go, the ones you have', grp: 'Verdicts'},
      {k: 'politics', name: 'Politics and blocs', d: 'Wars, plans, pacts, federations', grp: 'Verdicts'},
      {k: 'megas', name: 'Megastructures', d: 'Worth taking or not', grp: 'Verdicts'},
      {k: 'monsters', name: 'Monsters', d: 'Strength, what hurts them, what you can do', grp: 'Verdicts'},
      {k: 'clans', name: 'Marauder clans', d: 'Their fleets, raids, mercenaries, what you can do', grp: 'Verdicts'}]}
  ];
  const SEC = new Map(TREE.map(s => [s.key, s]));
  const part = id => { const [s, p] = id.split('.'); const S = SEC.get(s); return S && S.parts.find(q => q.k === p); };
  // the option group each part belongs to (planets' colony parts and new worlds are two groups)
  for (const s of TREE) for (const p of s.parts) if (p.cfg && !p.g) p.g = p.whole || p.cfg.split('.')[0];
  const PRESETS = [
    ['all', 'EVERYTHING', 'Every section with its usual parts'],
    ['econ', 'ECONOMY', 'Budget, colonies, megastructures, research'],
    ['war', 'WAR', 'Fleets, empires, threats, defence, lanes'],
    ['grow', 'EXPANSION', 'New worlds, resources, megastructures to take'],
    ['custom', 'CUSTOM', 'Your own picks']];
  const VIEWW = {all: 'EVERYTHING', intel: 'YOUR INTEL', off: 'NONE'};

  // ================================================================== choices
  /* kept in the page's storage: sections, the parts you changed from export.toml, colonies,
     alert level, map area, format, the starting point. "Other empires" starts from wire control
     each time the window opens. */
  const LS = MF.LS;
  const C = Object.assign({sec: {}, part: {}, level: 'warning', area: 'near', jumps: 3, cols: null, fmt: 'md', preset: 'all', custom: null, pv: false},
    LS.copyBrief || {});
  if (LS.copyFmt === 'json' && !LS.copyBrief) C.fmt = 'json';
  let view = null;
  const keep = () => { LS.copyBrief = C; MF.saveLS(); };
  const viewNow = () => view || (MF.pref ? MF.pref('intel') : 'all');
  const fixedLike = p => p.f || p.seg || p.area || p.colonies;
  const pathGet = (v, path) => { const [g, n] = path.split('.'); return v && v[g] ? v[g][n] : undefined; };
  const defOn = p => { const v = p.cfg && Z() ? pathGet(Z().defaults, p.cfg) : undefined; return typeof v === 'boolean' ? v : !p.off; };
  const blocked = p => (p.all && viewNow() !== 'all') ? 'Only with Other empires: Everything' : (p.needs && !isOn(part(SECKEY(p) + '.' + p.needs))) ? 'Needs ' + part(SECKEY(p) + '.' + p.needs).name : '';
  const SECKEY = p => TREE.find(s => s.parts.includes(p)).key;
  function isOn(p) {
    if (!p) return false;
    if (fixedLike(p)) return true;
    const id = SECKEY(p) + '.' + p.k, v = C.part[id];
    return (typeof v === 'boolean' ? v : defOn(p)) && !blocked(p);
  }
  const secOn = s => s.always || C.sec[s.key] !== false;
  function setPart(id, v) { C.part[id] = v; custom(); }
  /* what a starting point switches: sections on, and the parts it changes from export.toml */
  function presetState(id) {
    const sec = {}, prt = {};
    const only = (secs, parts) => { for (const s of TREE) if (!s.always) sec[s.key] = secs.includes(s.key); Object.assign(prt, parts || {}); };
    const mapOnly = on => Object.fromEntries(SEC.get('map').parts.filter(p => !p.area).map(p => ['map.' + p.k, on.includes(p.k)]));
    if (id === 'econ') only(['overview', 'economy', 'planets', 'megastructures', 'research']);
    if (id === 'war') only(['overview', 'military', 'empires', 'map'], mapOnly(['lanes', 'gates', 'bases', 'threats', 'moves', 'coming', 'defence', 'politics', 'monsters', 'clans']));
    if (id === 'grow') only(['overview', 'planets', 'megastructures', 'map'], Object.assign(
      Object.fromEntries(['hab', 'dist', 'bld', 'cons', 'popg', 'jobs', 'ejobs', 'prod'].map(x => ['planets.' + x, false])),
      mapOnly(['lanes', 'res', 'megas', 'moves'])));
    return {sec, part: prt};
  }
  /* the choices as they come out: every section and switch, whatever was set or left as usual */
  function shape(sec, prt, cols) {
    const o = {cols: cols ? cols.slice().sort((a, b) => a - b).join() : 'all'};
    for (const s of TREE) {
      o[s.key] = s.always || sec[s.key] !== false;
      for (const p of s.parts) if (!fixedLike(p)) { const v = prt[s.key + '.' + p.k]; o[s.key + '.' + p.k] = typeof v === 'boolean' ? v : defOn(p); }
    }
    return JSON.stringify(o);
  }
  /* a change by hand: Custom, unless it lands back on one of the starting points */
  function custom() {
    const now = shape(C.sec, C.part, C.cols);
    C.preset = (PRESETS.map(p => p[0]).find(id => id !== 'custom' && shape(presetState(id).sec, presetState(id).part, null) === now)) || 'custom';
    // Custom remembers your last own picks; landing on a starting point leaves them alone
    if (C.preset === 'custom') C.custom = {sec: Object.assign({}, C.sec), part: Object.assign({}, C.part), cols: C.cols ? C.cols.slice() : null};
    keep();
  }
  function preset(id) {
    if (id === 'custom') {
      if (C.custom) { C.sec = Object.assign({}, C.custom.sec); C.part = Object.assign({}, C.custom.part); C.cols = C.custom.cols ? C.custom.cols.slice() : null; }
    } else {
      const p = presetState(id);
      C.sec = p.sec; C.part = p.part; C.cols = null;
    }
    C.preset = id;
    keep();
  }

  // ================================================================== what the server measured
  let gen = null;
  const sizes = {}, texts = {}, maps = {};
  const Z = () => sizes[viewNow() + '|' + C.fmt] && sizes[viewNow() + '|' + C.fmt].v;
  const post = (url, body) => fetch(url, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body)})
    .then(r => r.ok ? r.text() : r.text().then(t => { throw new Error(t || r.statusText); }));
  function fresh() {
    const st = A.state(), g = st ? st.gen : null;
    if (g === gen) return;
    gen = g;
    for (const o of [sizes, texts, maps]) for (const x of Object.keys(o)) delete o[x];
  }
  /* the colonies left out belong to one empire of one campaign: anywhere else every colony is in again */
  function whose() {
    const st = A.state(); if (!st) return;
    const k = st.save.name.replace(/[^\\/]*$/, '') + '|' + (st.viewing ? st.viewing.country : '');
    if (C.colsOf === k && (!C.cols || Array.isArray(C.cols))) return;
    C.colsOf = k; C.cols = null; if (C.custom) C.custom.cols = null;
    keep();
  }
  function loadSizes() {
    const key = viewNow() + '|' + C.fmt;
    if (!sizes[key]) {
      const x = sizes[key] = {p: post('/api/export/sizes', {format: C.fmt, view: viewNow()}).then(t => { x.v = JSON.parse(t); return x.v; })
        .catch(e => { x.err = e; delete sizes[key]; throw e; })};
    }
    return sizes[key].p;
  }
  function loadMap() {
    const v = viewNow();
    if (!maps[v]) {
      const x = maps[v] = {p: X.loadView(v).then(d => { x.d = d; return d; }, e => { x.err = e; return null; })};
    }
    return maps[v].p;
  }
  const mapD = () => maps[viewNow()] && maps[viewNow()].d;

  // ---- sizes, all measured
  const colsAll = () => (Z() && Z().colonies) || [];
  const colsOn = () => colsAll().filter(c => !C.cols || !C.cols.includes(c.id));
  const turn = p => (isOn(p) ? 1 : 0) - (defOn(p) ? 1 : 0);   // +1 put in, -1 taken out, 0 as usual
  const zPart = p => {
    const z = Z(); if (!z) return 0;
    if (p.grp === 'Each colony') return colsOn().reduce((t, c) => t + (c.parts[p.cfg] || 0), 0);
    if (p.whole) return groupSize(p.whole);
    return z.parts[p.cfg] || 0;
  };
  function groupSize(g) {
    const z = Z(); if (!z) return 0;
    let n = z.sections[g] || 0;
    if (g === 'planets') {
      n -= colsAll().filter(c => !colsOn().includes(c)).reduce((t, c) => t + c.size, 0);
      for (const p of SEC.get('planets').parts) if (p.grp === 'Each colony') n += turn(p) * colsOn().reduce((t, c) => t + (c.parts[p.cfg] || 0), 0);
      return Math.max(0, n);
    }
    for (const s of TREE) for (const p of s.parts) if (p.cfg && p.g === g && !p.whole) n += turn(p) * (z.parts[p.cfg] || 0);
    return Math.max(0, n);
  }
  const fixedSize = g => { const z = Z(); if (!z) return 0; let n = z.sections[g] || 0; for (const s of TREE) for (const p of s.parts) if (p.cfg && p.g === g && !p.whole && defOn(p)) n -= z.parts[p.cfg] || 0; return Math.max(0, n); };
  const anyOn = (s, ks) => ks.some(x => isOn(s.parts.find(p => p.k === x)));
  function secSize(s) {
    const z = Z();
    if (s.key === 'overview') return alertsOut(C.fmt).size;
    if (s.key === 'map') { const m = mapOut(true); return m ? m.size : 0; }
    if (!z) return 0;
    if (s.key === 'summary') return z.base + (isOn(s.parts[1]) ? z.sections.game_setup : 0);
    if (s.key === 'planets') return (colsOn().length ? groupSize('planets') : 0) + (anyOn(s, ['nw', 'tf', 'best']) ? groupSize('colonization') : 0);
    if (s.key === 'military') return (anyOn(s, ['mil', 'civ', 'stations']) ? groupSize('fleets') : 0) + (isOn(s.parts.find(p => p.k === 'sb')) ? groupSize('starbases') : 0);
    return groupSize(s.key);
  }
  function partSize(s, p) {
    const z = Z();
    if (p.seg) return alertsOut(C.fmt).size;
    if (s.key === 'map') { const m = mapOut(false); return !m ? 0 : p.area ? m.head : (m.parts[p.k] || 0); }
    if (!z) return 0;
    if (p.k === 'head') return z.base;
    if (p.f) return fixedSize(p.f);
    if (p.colonies) return colsOn().length ? groupSize('planets') : 0;
    return zPart(p);
  }

  // ---- the Overview's alerts and the map, written here
  const RANK = {critical: 0, serious: 1, warning: 2, info: 3}, LW = {critical: 'CRITICAL', serious: 'SERIOUS', warning: 'WARNING', info: 'NOTE'};
  function alertsOut(fmt) {
    let l = [];
    try { l = A.alerts(A.state()).filter(a => RANK[a.lv] <= RANK[C.level]); } catch (e) { l = []; }
    const more = a => String(a.more || '').split('\n').map(x => x.trim()).filter(Boolean);
    if (fmt === 'json') {
      const j = l.map(a => ({level: a.lv, text: a.text, why: a.why || null, details: more(a)}));
      return {json: j, size: JSON.stringify(j).length + 21};
    }
    const md = l.length
      ? `## Needs attention (${l.length})\n\n${l.map(a => `- ${LW[a.lv]}: ${a.text}${a.why ? '. ' + a.why : ''}${more(a).map(m => '\n  - ' + m).join('')}`).join('\n')}\n\n`
      : '## Needs attention\n\n- Nothing at this level.\n\n';
    return {md, size: md.length};
  }
  /* chosen: only the parts switched on (the text); else every part (the sizes beside them) */
  function mapOut(chosen) {
    const d = mapD(); if (!d) return null;
    const o = {area: C.area, jumps: C.jumps};
    for (const p of SEC.get('map').parts) if (!p.area) o[p.k] = chosen ? isOn(p) : true;
    // what the server's sections already say: the map then says it once (sizes count the map alone)
    if (chosen) o.srv = {bases: secOn(SEC.get('military')) && isOn(part('military.sb')), wars: secOn(SEC.get('empires')) && isOn(part('empires.wars')), megas: secOn(SEC.get('megastructures'))};
    const key = JSON.stringify([gen, viewNow(), C.fmt, o]);
    if (!mapOut.c || mapOut.c.k !== key) {
      if (!mapOut.all) mapOut.all = {};
      if (!mapOut.all[key]) {
        const m = mapText(d, o, C.fmt, viewNow());
        mapOut.all[key] = C.fmt === 'json' ? {json: m.text, parts: m.parts, head: 0, size: JSON.stringify(m.text).length + 14}
          : {md: m.text, parts: m.parts, head: m.head || 0, size: m.text.length};
        const ks = Object.keys(mapOut.all); if (ks.length > 24) delete mapOut.all[ks[0]];
      }
      mapOut.c = {k: key, v: mapOut.all[key]};
    }
    return mapOut.c.v;
  }

  // ---- the request for the server's part, and the whole brief
  function cfgFor() {
    const s = {header: true, notes: true};
    const o = {sections: s};
    for (const sec of TREE) for (const p of sec.parts) {
      if (!p.cfg || p.cfg.startsWith('sections.')) continue;
      const [g, n] = p.cfg.split('.'); (o[g] = o[g] || {})[n] = secOn(sec) && isOn(p);
    }
    const on = key => secOn(SEC.get(key)), has = (key, ks) => on(key) && anyOn(SEC.get(key), ks);
    s.game_setup = isOn(SEC.get('summary').parts[1]);
    s.economy = on('economy');
    s.planets = on('planets') && colsOn().length > 0;
    s.colonization = has('planets', ['nw', 'tf', 'best']);
    s.people = on('people');
    s.megastructures = on('megastructures');
    s.fleets = has('military', ['mil', 'civ', 'stations']);
    s.starbases = has('military', ['sb']);
    s.empires = on('empires');
    s.research = on('research');
    s.traditions = has('research', ['trad']);
    return o;
  }
  const request = () => ({format: C.fmt, view: viewNow(), cfg: cfgFor(), colonies: C.cols && Z() ? colsOn().map(c => c.id) : null});
  function assemble(server) {
    const al = secOn(SEC.get('overview')) ? alertsOut(C.fmt) : null, mp = secOn(SEC.get('map')) ? mapOut(true) : null;
    if (C.fmt === 'json') {
      const j = JSON.parse(server);
      if (al) j.needs_attention = al.json;
      if (mp) j.galaxy_map = mp.json;
      return JSON.stringify(j) + '\n';
    }
    let t = server;
    if (al) {
      // after the summary and game setup: before the first section (or the notes)
      const i = t.indexOf('\n## ');
      t = i < 0 ? t.replace(/\n*$/, '\n\n') + al.md : t.slice(0, i + 1) + al.md + t.slice(i + 1);
    }
    if (mp && mp.md) {
      const i = t.indexOf('\n## Notes\n');
      t = i < 0 ? t.replace(/\n*$/, '\n\n') + mp.md : t.slice(0, i + 1) + mp.md + t.slice(i + 1);
    }
    return t;
  }
  let W = null, text = '', textKey = '', req = 0, timer = 0, err = '';
  function schedule() { clearTimeout(timer); timer = setTimeout(run, 120); }
  async function run() {
    if (!W || !W.isConnected) return;
    fresh();
    const id = ++req;
    try {
      await Promise.all([loadSizes(), loadMap()]);
      if (id !== req) return;
      const r = request(), key = JSON.stringify([gen, r, C.level, secOn(SEC.get('overview')), secOn(SEC.get('map')) && mapOut(true) ? mapOut.c.k : 0]);
      if (key !== textKey) {
        paint();   // the sizes are in: draw them while the text is set
        const server = texts[JSON.stringify(r)] || (texts[JSON.stringify(r)] = await post('/api/export', r));
        if (id !== req) return;
        text = assemble(server); textKey = key; err = '';
      }
    } catch (e) {
      if (id !== req) return;
      err = e.message || String(e); text = ''; textKey = '';
    }
    paint();
  }

  // ================================================================== drawing
  const kk = v => v >= 1000 ? (v / 1000).toFixed(v >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'k' : String(Math.round(v));
  const box = on => `<span class="bx">${on ? H.g('check') : ''}</span>`;
  const sizeOf = n => Z() || mapD() ? kk(n) : '…';
  function partCtl(s, p) {
    if (p.seg) return `<div class="cb-ctl"><span class="cb-cl">${esc(p.name.toUpperCase())}</span><span class="seg mini">${p.seg.map(([v, l]) => `<button data-lvl="${v}" class="${C.level === v ? 'on' : ''}" aria-pressed="${C.level === v}">${l}</button>`).join('')}</span><span class="cb-sz">${kk(partSize(s, p))}</span></div>`;
    if (p.area) {
      const d = mapD(), n = !d ? '?' : C.area === 'galaxy' ? d.systems.length : d.systems.filter(x => { const j = d.jumps.get(x.id); return j != null && j <= (C.area === 'yours' ? 0 : C.jumps); }).length;
      return `<div class="cb-ctl"><span class="cb-cl">AREA</span><span class="seg mini">${[['yours', 'YOUR SPACE'], ['near', 'NEAR YOU'], ['galaxy', 'WHOLE GALAXY']].map(([v, l]) => `<button data-area="${v}" class="${C.area === v ? 'on' : ''}" aria-pressed="${C.area === v}">${l}</button>`).join('')}</span>${C.area === 'near' ? `<span class="seg mini">${[1, 2, 3, 5].map(j => `<button data-jumps="${j}" class="${C.jumps === j ? 'on' : ''}" aria-pressed="${C.jumps === j}">${j} ${j === 1 ? 'JUMP' : 'JUMPS'}</button>`).join('')}</span>` : ''}<span class="cb-sys">${n} systems</span></div>`;
    }
    if (p.colonies) {
      const all = colsAll(), on = colsOn(), every = on.length === all.length;
      return `<div class="cb-ctl cb-colsel"><span class="cb-cl">COLONIES</span><button class="cb-all ${every ? 'on' : ''}" data-allcols role="checkbox" aria-checked="${every}">${box(every)}ALL ${all.length || ''}</button>${all.map(c => { const o = on.includes(c); return `<button class="cb-col ${o ? '' : 'off'}" data-col="${c.id}" role="checkbox" aria-checked="${o}" title="${kk(c.size)} characters">${box(o)}${esc(c.name)}</button>`; }).join('')}</div>`;
    }
    const sz = partSize(s, p);
    if (p.f) return `<div class="cb-pt fixed"><span class="bx lock">${H.g('check')}</span><b>${esc(p.name)}</b><span class="cb-sz">${sizeOf(sz)}</span></div>`;
    const on = isOn(p), why = blocked(p), id = s.key + '.' + p.k;
    return `<button class="cb-pt ${on ? '' : 'off'}" data-part="${id}" role="checkbox" aria-checked="${on}"${why ? ` disabled title="${esc(why)}"` : p.d ? ` title="${esc(p.d)}"` : ''}>${box(on)}<b>${esc(p.name)}</b><span class="cb-sz">${why ? '–' : sizeOf(sz)}</span></button>`;
  }
  function partsHtml(s) {
    let h = '', g = null;
    for (const p of s.parts) {
      if (p.grp && p.grp !== g) { g = p.grp; h += `<div class="cb-grp">${esc(g.toUpperCase())}</div>`; }
      h += partCtl(s, p);
    }
    return h;
  }
  function note(s) {
    const v = viewNow();
    if (s.key === 'map' && maps[v] && maps[v].err) return `<p class="cb-note">${H.lv('warning')}The map could not be read: ${esc(maps[v].err.message)}</p>`;
    if (v === 'all' || (s.key !== 'empires' && s.key !== 'map')) return '';
    return `<p class="cb-note">${v === 'intel' ? 'As far as your intel on each empire goes' : 'Other empires left out: only yours'}</p>`;
  }
  function body() {
    if (C.pv) return `<div class="wb cb-pvw"><div class="sub">PREVIEW · WHAT GETS COPIED<span class="r"><button class="cb-back" data-pv="0">◂ BACK TO THE PARTS <kbd>P</kbd></button></span></div><pre class="pv" id="cbPre"></pre></div>`;
    return `<div class="wb cb"><div class="cb-pre">${PRESETS.map(([id, l, d]) => `<button class="cb-p ${C.preset === id ? 'on' : ''}" data-preset="${id}" aria-pressed="${C.preset === id}"${id === 'custom' && !C.custom ? ' disabled' : ''}><b>${l}</b><small>${esc(d)}</small></button>`).join('')}</div>
      <div class="cb-cols">${TREE.map((s, i) => {
        const on = secOn(s);
        return `<section class="cb-s ${on ? '' : 'off'}"><header><button data-sec="${s.key}" ${s.always ? 'disabled' : ''} role="checkbox" aria-checked="${on}">${s.always ? `<span class="bx lock">${H.g('check')}</span>` : box(on)}<b>${esc(s.name.toUpperCase())}</b></button>${s.always ? '' : `<kbd>${i}</kbd>`}<span class="cb-sz">${on ? sizeOf(secSize(s)) : '–'}</span></header>
          ${note(s)}<div class="cb-parts">${partsHtml(s)}</div></section>`;
      }).join('')}</div></div>`;
  }
  function foot() {
    const ready = !!text && !err, n = ready ? text.length : TREE.reduce((t, s) => t + (secOn(s) ? secSize(s) : 0), 0);
    return `<div class="cb-foot"><div class="cb-gl"><span class="lab">OTHER EMPIRES</span><span class="seg mini">${['all', 'intel', 'off'].map(v => `<button data-view="${v}" class="${viewNow() === v ? 'on' : ''}" aria-pressed="${viewNow() === v}">${VIEWW[v]}</button>`).join('')}</span>
      <span class="lab">FORMAT</span><span class="seg mini">${[['md', 'M', 'MARKDOWN'], ['json', 'J', 'JSON']].map(([v, kb, l]) => `<button data-fmt="${v}" class="${C.fmt === v ? 'on' : ''}" aria-pressed="${C.fmt === v}"><kbd>${kb}</kbd> ${l}</button>`).join('')}</span>
      <button class="cb-pvb ${C.pv ? 'on' : ''}" data-pv="${C.pv ? 0 : 1}" aria-pressed="${C.pv}"><kbd>P</kbd> PREVIEW</button></div>
      <div class="cb-fr"><div class="cb-meter ${ready ? '' : 'cb-wait'}">${err ? `${H.lv('critical')}<span class="cb-err">${esc('COULD NOT WRITE THE BRIEF: ' + err)}</span>`
        : `<b>${n ? n.toLocaleString('en-US') : '…'}</b><span class="lab">CHARACTERS<br>≈ ${kk(n / 4)} TOKENS</span>`}</div>
      <button class="go-btn" id="cbGo" data-autofocus ${ready ? '' : 'disabled'}>${ready ? `${H.g('copy')}COPY <kbd>ENTER</kbd>` : 'SETTING TYPE…'}</button></div></div>`;
  }
  function paint() {
    if (!W) return;
    const wb = W.querySelector('.wb'), sc = wb ? wb.scrollTop : 0, f = document.activeElement, fk = f && W.contains(f) ? keyOf(f) : null;
    W.innerHTML = MF.winTitle('TRANSMIT', 'COPY BRIEF', 'EMPIRE STATUS → CLIPBOARD') + body() + foot();
    const nb = W.querySelector('.wb'); if (nb) nb.scrollTop = sc;
    const pre = W.querySelector('#cbPre'); if (pre) pre.textContent = text || (err ? '' : 'Setting type…');
    // keep the keyboard where it was
    if (fk) { const b = mouse ? null : [...W.querySelectorAll('button')].find(x => keyOf(x) === fk); (b && !b.disabled ? b : W).focus({preventScroll: true}); }   // after a mouse click Enter copies, as the button says
  }
  let mouse = false;
  const keyOf = b => ['part', 'sec', 'preset', 'view', 'fmt', 'lvl', 'area', 'jumps', 'col', 'pv'].map(x => b.dataset && b.dataset[x] != null ? x + '=' + b.dataset[x] : '').join('') + (b.id || '') + (b.hasAttribute && b.hasAttribute('data-allcols') ? 'all' : '');
  function change() { text = ''; textKey = ''; paint(); schedule(); }
  function click(e) {
    const b = e.target.closest('button'); if (!b || !W.contains(b) || b.disabled) return;
    mouse = e.detail > 0;   // a mouse click, not Enter or Space on a focused choice
    const d = b.dataset;
    if (d.close != null) return;
    if (b.id === 'cbGo') return copy();
    if (d.pv != null) { C.pv = d.pv === '1'; keep(); return paint(); }
    if (d.sec) { C.sec[d.sec] = !secOn(SEC.get(d.sec)); custom(); return change(); }
    if (d.part) { setPart(d.part, !isOn(part(d.part))); return change(); }
    if (d.preset) { preset(d.preset); return change(); }
    if (d.lvl) { C.level = d.lvl; keep(); return change(); }
    if (d.area) { C.area = d.area; keep(); return change(); }
    if (d.jumps) { C.jumps = +d.jumps; keep(); return change(); }
    if (d.view) { view = d.view; return change(); }
    if (d.fmt) { C.fmt = d.fmt; keep(); return change(); }
    if (d.col) {
      const id = +d.col, out = C.cols || [];
      C.cols = out.includes(id) ? out.filter(x => x !== id) : out.concat(id);
      if (!C.cols.length) C.cols = null;
      custom(); return change();
    }
    if (b.hasAttribute('data-allcols')) { C.cols = colsOn().length === colsAll().length ? colsAll().map(c => c.id) : null; custom(); return change(); }
  }
  async function copy() {
    if (!text || err) return;
    await A.copyText(text);
    const go = W && W.querySelector('#cbGo');
    if (go) { go.classList.add('done'); go.innerHTML = `${H.g('check')}COPIED`; }
    MF.toast(`Brief copied · ${text.length.toLocaleString('en-US')} characters · paste it into any AI chat`);
  }

  // ================================================================== what core.js calls
  MF.brief = {
    /* the window opens: draw it, "Other empires" back to wire control's setting */
    render() {
      W = document.getElementById('w-copy');
      if (!W) return;
      view = null; fresh(); whose();
      text = ''; textKey = ''; err = '';   // never the last save's, or the last choice's, while the new one is set
      W.onclick = click;
      paint(); run();
    },
    /* a new save, or something changed under the window */
    refresh() { if (W && W.isConnected) { fresh(); whose(); text = ''; textKey = ''; paint(); run(); } },
    copy,
    /* the window's keys (not in a field); true when used */
    key(e, t) {
      const n = +e.key;
      if (e.key >= '1' && e.key <= '9' && TREE[n]) { C.sec[TREE[n].key] = !secOn(TREE[n]); custom(); change(); return true; }
      if (e.key === 'm' || e.key === 'M') { C.fmt = 'md'; keep(); change(); return true; }
      if (e.key === 'j' || e.key === 'J') { C.fmt = 'json'; keep(); change(); return true; }
      if (e.key === 'p' || e.key === 'P') { C.pv = !C.pv; keep(); paint(); return true; }
      if (e.key === 'Enter' && !(t && t.closest && t.closest('button:not(#cbGo)'))) { copy(); return true; }
      return false;
    },
    // for the tests in the page
    _: {TREE, cfgFor, request, text: () => text, sizes: () => Z(), secSize, partSize, view: viewNow}
  };
})();
