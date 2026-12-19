# Using the dashboard

The dashboard follows your newest save and autosave and refreshes within seconds of the game writing one. It has nine views, and everything can be driven from the keyboard. It prints in your empire's own flag colours, with your real flag pattern on the overview.

## Getting around

- **Keys:** `1`–`9` switch views, `O` opens wire control, `E` shows your version and what's new, `/` searches, `Esc` closes, `?` shows every shortcut.
- Click anything for its details: a colony, a megastructure, an empire, a tech.
- **Wire control** (the table at the top right, or `O`) pins an older save or goes back to following the newest, switches whose empire you see, and changes how durations and other empires are shown. It also switches the paper to Blackout, the dark one. Your display choices are remembered in the browser.

## Overview and needs attention

![Overview: alerts, resources, research, fleets and colonies at a glance](screenshots/overview.png)

**Needs attention** lists alerts that follow the game's own thresholds: resources about to run out, war exhaustion in your wars, unstable or crime-ridden colonies, housing and amenity shortages, idle research, capacity over the limit, and pops idle while jobs stay open. Repeated problems collapse into one line.

## Economy

![Economy view](screenshots/economy.png)

Every resource's income and spending by source, which colonies make or use it, and your policies and edicts. Pick a resource to see where it comes from and goes.

## Planets and new worlds

![New worlds](screenshots/new-worlds.png)

Each colony's stability, housing, amenities, jobs, pops and districts. **New worlds** lists the worlds in your borders to settle now, those to terraform first and into what, and the strongest worlds you could have.

## Megastructures

![Megastructures](screenshots/megastructures.png)

Yours, stage by stage, with output, upkeep, value and payback. What to build next, ranked by value, with the best sites in your borders, your neighbours' and the rest of the galaxy, plus what's still locked and what unlocks it.

## Military

![Military](screenshots/military.png)

Your order of battle: fleet power per fleet, hull mix, stations, civilian fleets, starbases and outposts.

## Empires and war check

![War check](screenshots/war-check.png)

Every empire grouped as normal, fallen or marauder, with fleet power, hulls, ship designs and their loadouts, species and habitability, planets and resources.

**War check** shows who would fight on each side if you declared war on one of them, following the game's own rules for federations, defensive pacts, guarantees, overlords and subjects.

![Your intel only](screenshots/intel.png)

**Your intel only:** wire control can set other empires to show everything, only what your intel on them would show in-game, or nothing at all. With intel only, each empire also shows an intel ladder of what unlocks next.

## Galaxy map

The whole galaxy from your save, in layers for what you're using it for:

- **Threats:** who to fortify against, who to watch and who to ignore, with fallen empires, marauders and the Great Khan in the picture.
- **Defence:** where your forts stand, which are defence ports, shipyards or anchorages, and the chokepoints and backups worth holding.
- **Politics:** wars and who is getting ready for one, with each side marked.
- **Resources** and **Megastructures** (worth taking or not).
- **Monsters:** strength, what hurts them, and what your empire can do with them.
- **Gates:** wormholes, L-Gates, gateways and Hyper Relays. Both ends of a wormhole carry the same number; point at one to see where it leads. Relays next to each other are joined by teal relay lanes.

| | |
|---|---|
| ![Map: threats](screenshots/map-threats.png) **Threats**: who to fortify against, watch or ignore, what to do next, and what's coming. | ![Map: defence](screenshots/map-defence.png) **Defence**: your forts by role, and the chokepoints and backups to hold. |
| ![Map: politics](screenshots/map-politics.png) **Politics**: every war and war plan, and who stands on which side. | ![Map: monsters](screenshots/map-monsters.png) **Monsters**: how strong they are, what hurts them, and what your empire can do with them. |

Pick a layer on the left. Click a system, empire, move or creature to zoom to it; `Esc` closes the system card, which shows what's in the system and the safest route there.

The key above the map lists what the layer draws, in groups that stay in place while you move the map, pick something or flip a switch; what you pick is added at the end. Where the words don't fit, a group shows just its icons: point at it, or click it, for the words.

Lanes are drawn the way the game draws them, with your own lanes stronger and lanes into borders closed to you red and broken. When several marks share a system they sit side by side on a small plate above it; where there's no room, point at the star to see them all. **System names**, at the right of the key, turns every name on, most important first; each name fades in as you zoom to where it fits, so names stay put while you move the map.

**Blocs**, next to it, colours the empires by who would fight together, on any layer. Each bloc wears its leader's colour inside one heavy line, with a plate naming it, what ties it (federation, subjects, defence pact or guarantee), how many empires it holds and their combined fleet; empires that stand alone fade back. Point at an empire to light exactly the empires that would defend it; the tooltip adds how many would fight, their fleet against your side's, and whether a truce stops you declaring. For each one and why they would join, open war check in Empires. It follows the same rules as war check, so a one-way tie shows as one: attacking a subject brings in its overlord, but not always the other way round.

With other empires set to your intel only, the map shows just what your empire knows: unexplored systems without their lanes, empires you haven't met unnamed, and fleets you can't see as the game's word for them (Inferior, Superior…). Blocs then show only the ties your intel has uncovered, while war check still lists everyone a declaration would bring in.

## Research and tech tree

| | |
|---|---|
| ![Research](screenshots/research.png) **Research**: real cost and time left, per area. | ![Tech tree](screenshots/tech-tree.png) **Tech tree**: a tech's cost, effects and dangers. |

**Research** shows what each tech costs *your* empire and how long it will take at your research income and speed bonuses.

The **tech tree** runs left to right with real icons. It shows which techs you can get, why some may be unavailable, what each tech does and unlocks, and for dangerous techs what the danger is. Click a tech to light its path back to the start in gold and its next steps in blue. The round button on a card folds the branch after it. Drag to move, `Ctrl` + wheel to zoom, and **Hide researched** shows only what you can still get.

`techtree.html` is an offline copy of the tree: a single self-contained file that works without the app. Make it with the `techtree` [command](configuration.md#commands).

## Wire control

![Wire control](screenshots/wire-control.png)

The small table in the masthead (or `O`):

- **Which save to read:** follow the newest, or pick any save from a list by day.
- **Whose side to see:** view the game as any empire. In multiplayer it asks once which empire is yours.
- **How things are shown:** durations in years and months or in decimal years; the paper, Day or the dark Blackout; other empires in full, only as far as your intel reaches, or hidden, in the Empires view and on the map.

Its foot shows your version and how updates arrive.

## The status brief

![Copy brief](screenshots/copy-brief.png)

**Copy brief** (or the `export` [command](configuration.md#commands)) copies your empire's state as one document, Markdown or JSON, that you can paste into any AI chat or keep for yourself. Pick the sections; [`export.toml`](configuration.md#the-status-brief) controls the detail. In order:

1. **Header and game setup**: empire, date, every galaxy setting and the DLC in use (always included).
2. **Economy**: stockpiles, monthly income and spending by source, net production per colony, policies and edicts.
3. **Megastructures**: yours with output, upkeep, value and the next stage's gain; what to build next with caps and best sites; what's still locked.
4. **Research**: research per month per area, current research with its cost for you and time left, offered techs, dangerous techs and why, traditions.
5. **Planets**: every colony, including pops being purged.
6. **New worlds**: what to settle, what to terraform first, the strongest worlds you could have.
7. **Fleets** and **Starbases**.
8. **Empires**: everyone you've met, federations, wars, who would fight on each side if you declared war on each one, species.

Markdown is the compact choice for chats (about 80,000 characters for a late-game empire). JSON holds the same content, compact on one line, for tools.

## Updates

![Updates](screenshots/updates.png)

When a new version is out, a **Late edition** stamp appears in the masthead. The edition window (`E`) shows what's new and installs it in one click. See [Updates](install.md#updates) for the Ask, Auto and Off settings.

## Your empire, your colours

The dashboard takes its colours from your empire's flag, and the overview shows your real flag pattern, whether it's stripes, a circle or a plain field. Red is kept for bad news only. These are four empires from the same game:

| | |
|---|---|
| ![United Nations of Earth: blue](screenshots/colors-une.png) **United Nations of Earth**: a democracy in blue. | ![Saiiban Accord: green](screenshots/colors-hive.png) **Saiiban Accord**: a hive mind in green. |
| ![Xanid Suzerainty: purple](screenshots/colors-xanid.png) **Xanid Suzerainty**: purple on gold. | ![United Akkano Autocracy: orange](screenshots/colors-akkano.png) **United Akkano Autocracy**: orange and violet. |

### Blackout, for the dark

Blackout is a dark version of the paper: charcoal pages, bone-coloured text, and the same black chips and empire colours, made light enough to read on it. Switch to it in wire control (`O`) under **Paper**.

![Blackout: the dark paper](screenshots/blackout.png)
