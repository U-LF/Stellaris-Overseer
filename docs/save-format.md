# Stellaris save format: fields used by Stellaris Overseer

Every gamestate field the tool reads is listed here, with a real snippet and
what it means. The snippets come from the fixture saves in `tests/fixtures/`
(written by Stellaris 4.6.1, campaign "Commonwealth of Man", player country 0)
and were checked again against a 4.6.2 autosave.

If a field below is missing from a save, the export prints **"not found in
save"**. It never estimates or computes a replacement value.

## Container

A `.sav` file is a ZIP archive with two Clausewitz text files:

| Entry       | Contents |
|-------------|----------|
| `meta`      | Small header: version, save name, date, DLCs. |
| `gamestate` | Full game state (≈35 MB at game start, ≈63 MB by 2264). |

The tool copies the `.sav` to a private temp folder, waits while the file is
still changing, retries on a truncated ZIP or a sharing violation, and only
then unzips it. The original file is never opened for parsing.

## Conventions

* **IDs are typed per entity.** Each database block (`planets.planet`,
  `colony`, `fleet`, `ships`, `pop_groups`, ...) has its own ID space.
  Example from the fixture: `1526726656` is the star *Deneb* in
  `planets.planet`, but the capital colony in `colony`. The code wraps every
  ID in its own Rust type (`PlanetId`, `ColonyId`, `FleetId`, ...).
* `4294967295` (u32::MAX) means "none" (no entity).
* `<id>=none` inside a database block marks a deleted entity.
* High bits of an ID act as a reuse counter (`16777218` = `0x01000002`). The
  tool treats IDs as opaque numbers and never decodes them.
* Dates are `"YYYY.MM.DD"`; `"0.01.01"` means "never".
* Names are **templates**, not plain text. See [Names](#names).

---

## meta

```
version="Corona Borealis v4.6.1"
version_control_revision=69
name="Commonwealth of Man 35"
date="2264.06.07"
required_dlcs= { "Ancient Relics Story Pack" "Apocalypse" ... }
```

| Field | Meaning | Used for |
|-------|---------|----------|
| `version` | Game version that wrote the save. | Header; game-data cache key; picks the save layout (below). |
| `name` | Save name shown in the load menu. | `info` command. |
| `date` | In-game date. | Header. |
| `required_dlcs` | DLCs active in the save. | JSON export only. |
| `mods` | Names of the mods the game was played with. Missing without mods. | Finding the text of names those mods add (see [Names](#names)). |

From a 4.6.2 save played with mods:

```
mods= { "Better Empire Names: Revengeance 2: Electric Boogaloo" "Cybrxkhan's Assortment of Namelists for Stellaris" ... }
```

Note: 4.6.2 saves still say `version="Corona Borealis v4.6.2"`, but the 4.6.1
fixtures were loaded by the 4.6.2 install. The tool always reads game
definitions from the **installed** game and warns when the two versions
differ.

### Save layout by version

The numbers in `version` ("4.5.4" from "Cygnus v4.5.4") decide how the
gamestate is read where versions store things differently:

| Version | Layout | Read as |
|---------|--------|---------|
| 4.6 and later | current | Districts go through `zone_slots`, which must be there. Colonies and empires are read exactly as recorded. Later versions are read this way until a change needs a layout of its own. |
| before 4.6 | before 4.6 (checked with 4.5.4) | Districts list their zones themselves (see *districts / zone_slots / zones / buildings*). Pop totals missing from colonies and empires are added up from their parts. |

If `version` has no number, the save itself decides: with a `zone_slots` block
it is read as current, without one as before 4.6.

## gamestate: top level

```
version="Corona Borealis v4.6.1"
date="2264.06.07"
player= { { name="unknown" country=0 } }
```

| Field | Meaning |
|-------|---------|
| `player[0].country` | The human player's country ID (**auto-detected player**). |
| `player[0].name` | Multiplayer name (`"unknown"` in single player). |

In multiplayer the block has one entry per human player, in the save's order,
each with its own `name` and `country`. The dashboard lists them all and asks
once per campaign which one is yours; with no answer it shows the first.
Every country listed here is human; difficulty bonuses go to the others.

`ideologies.ideologies.<id>` holds the galaxy's ideologies (Willpower DLC; empty
when none have been founded): `type` (`materialist`, `xenophobe_militarist`, ...),
`custodian`, `adopting_countries` (the CountryIds that adopted it) and
`tenet_info[].tenet`, a key of the top-level `tenets` block, whose entries have
the tenet's `type` (`common/ideologies/tenets`) and `tier` (from 1).

`situations.situations.<id>` holds every empire's situations: `country`, `type`
(`common/situations`), `stage` (counted from 0; a nomad's Operational Reserves at
`stage=3` are in the fourth, High) and `approach`.

Database blocks used: `country`, `colony`, `planets.planet`, `pop_groups`,
`pop_jobs`, `districts`, `zone_slots` (4.6 on), `zones`, `buildings`,
`construction.queue_mgr.queues`, `construction.item_mgr.items`, `species_db`,
`fleet`, `ships`, `ship_design`, `leaders`, `starbase_mgr.starbases`,
`galactic_object`, `megastructures`.

---

## country.&lt;id&gt; (the player's empire)

```
name= { key="EMPIRE_DESIGN_humans2" }
adjective= { key="PRESCRIPTED_adjective_humans2" }
ethos= { ethics= { "ethic_xenophobe" "ethic_fanatic_militarist" } }
government= {
    type="gov_military_dictatorship"
    authority="auth_dictatorial"
    civics= { "civic_nationalistic_zeal" "civic_distinguished_admiralty" }
    origin="origin_lost_colony"
    ...
}
capital=1526726656
founder_species_ref=2483027970
empire_size=254
used_naval_capacity=280
starbase_capacity_used=8
starbase_capacity=8
owned_planets= { 1526726656 129 173 176 187 203 }
tradition_categories= { "tradition_discovery" "tradition_prosperity" "tradition_supremacy" }
traditions= { "tr_discovery_adopt" "tr_discovery_to_boldly_go" ... }
ascension_perks= { "ap_technological_ascendancy" "ap_executive_vigor" }
flag= {
    icon= { category="human" file="flag_human_4.dds" }
    background= { category="backgrounds" file="stripe.dds" }
    colors= { "red" "black" "null" "null" }
}
```

| Field | Meaning | Notes |
|-------|---------|-------|
| `name`, `adjective` | Empire name templates. | Resolved via localisation. |
| `ethos.ethics` | Ethic keys. | |
| `government.type` / `.authority` / `.civics` / `.origin` | Government. | |
| `capital` | **ColonyId** of the capital. | Not a planet ID. |
| `founder_species_ref` | SpeciesRef of the founder species. | |
| `empire_size` | Empire size as shown in game. | |
| `used_naval_capacity` | Naval capacity in use. | The **maximum** is not stored anywhere in the save; the app works it out from the game files (see [Naval capacity](#naval-capacity-worked-out)). |
| `navy_coverage` | Navy size ÷ empire sprawl, for the Power Projection and "Naval Coverage shortage" modifiers. | **Not** naval capacity used ÷ maximum, though it looks like it. |
| `starbase_capacity_used`, `starbase_capacity` | Starbase capacity used / max. | |
| `owned_planets` | **ColonyIds** of the empire's colonies. | Colony count = number of entries. |
| `tradition_categories` | Adopted tradition trees. | Absent at game start. |
| `traditions` | Picked traditions, including `*_adopt` and `*_finish`. | Absent at game start. |
| `ascension_perks` | Picked ascension perks. | Absent until the first perk. |
| `flag.icon` | The emblem: `category` is a folder under `flags/`, `file` a DDS in it. | `flags/human/flag_human_4.dds`. |
| `flag.background` | The background pattern, the same way (`flags/backgrounds/stripe.dds`). | |
| `flag.colors` | Up to four colour names from `flags/colors.txt` (`"null"` = unused). | The background's red, green and blue channels pick colours 1, 2 and 3; see "Empire flag" below. |

### country.&lt;id&gt;.modules.standard_economy_module.resources: stockpile

```
resources= {
    energy=19202.87476  minerals=10747.23608  food=4201.31414
    physics_research=383.6955  society_research=485.83136  engineering_research=383.6955
    influence=855.5  unity=1269.12306  trade=4169.31095
    consumer_goods=2216.90958  alloys=4638.95114  minor_artifacts=310
}
```

The current stockpile of every resource the empire holds. Strategic resources
(`volatile_motes`, `exotic_gases`, `rare_crystals`, `sr_*`, `minor_artifacts`,
...) appear only once the empire has some. A resource missing from the block
is reported as "not found in save", not as 0.

The three research entries are **Stored Research**: the game's concept text says
it comes from certain events or builds up while no research is selected, and each
month an amount equal to the monthly gain is used up. So they are often missing,
in every version: the player had none in a 4.5.4 save and in three of eight 4.6.2
saves, while other empires in the same saves did. No save checked writes a
stockpile entry as 0 (none of 2,054 entries in four 4.5.4 and 4.6 saves).

### country.&lt;id&gt;.budget: monthly income and expenses

```
budget= {
    current_month= {
        income=   { country_base= { energy=20 minerals=20 ... } planet_technician= { energy=282.45095 } ... }
        expenses= { ships= { energy=38.64 alloys=17.64 } planet_buildings= { energy=104.4 } ... }
        balance=  { country_base= { energy=20 ... } ships= { energy=-38.64 ... } ... }
        trade_income= { } trade_expenses= { } trade_balance= { }
    }
    last_month= { ...same layout... }
    income_high_water_mark= { current= { ... } length=8 history= { ... } }
}
```

| Field | Meaning |
|-------|---------|
| `current_month.income.<category>.<resource>` | Monthly income by budget category. |
| `current_month.expenses.<category>.<resource>` | Monthly expense by category (positive numbers). |
| `current_month.balance.<category>.<resource>` | Net per category (income minus expense). |

The export **adds up** the recorded per-category values for each resource:
income = Σ income, expense = Σ expenses, net = Σ balance. This only totals
numbers already in the save; it does not apply any game modifiers. In the
2264 fixture these totals give energy +541.42 / −579.53 / net −38.11.
`last_month.balance` totals are shown as "Net last month".

The economy export also lists every budget line (the **income/expenses by
source** tables), in the order the save writes them. Category keys are
localised under their own key (`planet_jobs` → "Jobs", `orbital_mining_deposits`
→ "Mining Deposits", `station_gatherers` → "Mining Stations",
`megastructures` → "Megastructures"). One category is literally named `none`
and can hold real amounts (2266 save: `none= { society_research=8 }`); it is
shown as "Uncategorised" so the lines always add up to the totals.

There is **no income line per megastructure**. A megastructure's output is
applied by the game through modifiers on the body it is built on and lands in
other lines. Example from the player's 2266 autosave: after the Dyson Swarm at
Angetenar finished, `income.orbital_mining_deposits.energy` went from 227.65
(2264) to 274.9, and the star (planet 2830) carries
`timed_modifier= { items= { { modifier="dyson_swarm_1_mod" days=-1 } } }` and
`deposits= { 16782972 }` (`deposit.16782972 = { type="d_energy_8" deposit_holder= { type=0 id=2830 } }`).
Megastructure **upkeep** does have its own line: `expenses.megastructures`.

An empire's station bonus isn't in the save either, but every empire's income shows it:
(`orbital_mining_deposits` or `orbital_research_deposits` − what the bodies' own bonuses add)
÷ the deposits, minus 1. Count the bodies the empire **controls**
(`planets.planet.<id>.controller`), not those in its space: in a war the income has the
stations it occupies in it. Done that way it is one figure for all resources (+75% for all
seven in a 2303 save, where counting by space gave 113% to 302%), but for bonuses that
only one resource gets.

### country.&lt;id&gt;.active_policies and edicts

```
active_policies= { { policy="economic_policy" selected="economic_policy_military" date="2240.11.30" }
                   { policy="trade_policy" selected="trade_policy_default" } ... }
edicts= { { edict="research_subsidies" date="-5070.07.21" perpetual=yes start_date="2235.12.18" } ... }
```

| Field | Meaning |
|-------|---------|
| `active_policies[].policy` / `.selected` | Policy and the chosen option. Names: `policy_<policy>` and the option key. |
| `active_policies[].date` | When it was last changed (not always present). |
| `edicts[].edict` | Edict key. Name: `edict_<edict>`. |
| `edicts[].perpetual` | `yes` for edicts that do not expire. Their `date` is a placeholder (`-5070.07.21`) and is ignored. |
| `edicts[].start_date` / `.date` | Start date / end date for timed edicts. |

### country.&lt;id&gt;.tech_status: research

```
tech_status= {
    technology="tech_solar_panel_network"  level=1
    technology="tech_corvettes"            level=1
    ...
    physics_queue= { { progress=1650.82958 technology="tech_cold_fusion_power" date="2262.11.15" } }
    society_queue= { { technology="tech_universal_marcophage" date="2264.06.07" } }
    engineering_queue= { { progress=3073.92014 technology="tech_starbase_4" date="2261.08.01" } }
    stored_techpoints_for_tech= { tech_gene_tailoring=1228 tech_thrusters_2=577 ... }
    stored_techpoints= { 0 110.28592 0 }
    alternatives= {
        physics= { "tech_auxiliary_fire_control" "tech_physics_2" ... }
        society= { ... }
        engineering= { ... }
    }
    potential= { "tech_arcane_deciphering"="13" ... }
    always_available_tech="tech_gene_tailoring"
    auto_researching_physics=no
    last_increased_tech="tech_galactic_administration"
}
```

| Field | Meaning |
|-------|---------|
| `technology` + `level` (repeated pairs) | Researched techs; `level` > 1 for repeatables. |
| `<area>_queue[i].technology` | Research queue per area. Entry 0 is the tech being researched. |
| `<area>_queue[i].progress` | Research points already put into it. Missing means no progress yet. |
| `<area>_queue[i].date` | Date the entry was queued/started. |
| `stored_techpoints_for_tech.<tech>` | Points kept from a tech you switched away from. |
| `alternatives.<area>` | **The current research options** offered in each area. |
| `always_available_tech` | Techs that stay in the options pool (e.g. from events). |
| `auto_researching_<area>` | Auto-research toggle. |
| `potential` | Tech → number string. The meaning of the number is not documented; see Phase 2 notes below. |

At game start the `*_queue` blocks are absent (nothing is being researched)
and `potential` is missing. The export then says "nothing being researched
(no `<area>_queue` in save)".

The save does **not** store a tech's total cost after modifiers. The export
shows progress as recorded, next to the *base* cost from the game files,
labelled as such.

### country.&lt;id&gt;.fleets_manager.owned_fleets

```
fleets_manager= { owned_fleets= { { fleet=0 } { fleet=1 } { fleet=2 } { fleet=3 } { fleet=586 } ... } }
```

FleetIds owned by the country. This list includes starbases, mining stations,
research stations and observation posts, which are fleets too (see `fleet`).

### Naval capacity, worked out

Saves keep the naval capacity in use but not the maximum, so the app adds it
up from the game files the way the game does:

```
max = (NAVAL_CAPACITY_BASE + Σ country_naval_cap_add)
      × (1 + Σ country_naval_cap_mult)
      × galaxy naval_capacity_mult            (clamped to 0 – NAVAL_CAPACITY_MAX)
      − federation fleet contribution
```

| Source | Read from |
|--------|-----------|
| Base 50, maximum 9999 | `common/defines` `NAVAL_CAPACITY_BASE`, `NAVAL_CAPACITY_MAX`. |
| Techs, traditions, ascension perks, civics, ethics, authority, policies, edicts, council and ruler traits | The same `country` fields the research speed uses. |
| Jobs | Each worked job counts its workforce plus `bonus_workforce`, ÷ 100. Soldiers +4 (+1 with Ground Defense Planning, +1 for nomads, and more from bellicose councilors, Readiness and shipwright zones); civilians and bureaucrats +0.125 per step of Militarist; others from their `common/pop_jobs` `country_modifier` and `triggered_country_modifier`, inline scripts filled in. |
| Starbase modules and buildings | `starbase_mgr.starbases[].modules` / `.buildings`, each module's `country_modifier` and `triggered_country_modifier` (Anchorage +5, +3 more beside a Naval Logistics Office). |
| Planet buildings, megastructures | Their `country_modifier`. |
| Difficulty | `galaxy.difficulty`: the AI gets `difficulty_<d>` (Captain +25%), humans `difficulty_<d>_player` (Cadet +50%, Civilian +100%). With `scaling` on, the AI's bonus grows from 0 at the start to full at `mid_game_start` (`scaling_mid`) or `end_game_start` (`scaling_late`) years in. |
| Vacant naval council seat | `NAVAL_CAPACITY_NO_LEADER_PENALTY` (−25%). |
| Federation | Member perks (`members_modifier`) and president perks (`leader_modifier`); the fleet contribution law (`federation_fleet_contribution_factor` 0.1 / 0.2 / 0.3) takes that share of the maximum, less any president discount. |

Checked against the game: a 4.6.2 save from 2303 shows 529 in game, and the
app works out 529 (525 if jobs left out their `bonus_workforce`).

A bonus whose condition can't be settled from the save is left out and
listed, so the maximum never includes a guess. Relics (Khan's Throne, Core of
the Reckoning) and subject agreements that move naval capacity to the overlord
aren't counted yet.

---

### country.&lt;id&gt;.modules: species rights and factions

```
standard_species_rights_module= {
    default= { living_standard="living_standard_normal" citizenship="citizenship_full" military_service=... slavery=... purge=... population_control=... colonization_control=... migration_control=... }
    primary= { ... }  built_species= { ... }
    species_rights= { { species_index=158 living_standard="living_standard_servitude" citizenship="citizenship_robot_servitude" ... } ... }
}
standard_pop_factions_module= {
    pop_factions= { 60 62 74 75 }
    last_created="2230.12.15"
    potential={ type="progressive" } potential={ type="prosperity" } potential={ type="xenoist" }
    total_potential_members=46860
}
```

| Field | Meaning |
|-------|---------|
| `species_rights[].species_index` | The SpeciesRef (`species_db` id) the rights are for. Each record also has `former_*` and `last_changed_*` fields, which are not used. |
| `living_standard`, `citizenship`, `military_service`, `slavery`, `purge`, `population_control`, `colonization_control`, `migration_control` | The right set for that species, as a localisation key (`living_standard_normal` is "Decent Conditions", `citizenship_purge` is "Undesirables"). |
| `default` | The rights of a species with no record of its own. |
| `pop_factions` | Your factions' ids (`pop_factions.<id>`). |
| `potential` (repeated) | Faction types the game lists as able to form. |
| `last_created` | When your last faction formed. |
| `total_potential_members` | Pops who could join some faction: the base of the 3% minimum below. |
| `potential_count` | 42 numbers in an order that isn't known. Not used. |

### pop_factions.&lt;id&gt;

```
62= {
    country=0  type="supremacist"
    name= { key="%ADJ%" variables= { ... } }
    support_percent=0.09485  faction_approval=0.15
    last_month_pops=2322  pops_change=507
    timed_modifier= { items= { { modifier="suppressed_faction" days=... } } }
}
```

| Field | Meaning |
|-------|---------|
| `type` | Faction type (`common/pop_faction_types`); its `guiding_ethic` gives the ethic. |
| `name` | Name template. Some names use `%ADJ%` with a word whose rest has an empty `$1$` slot ("$1$ of Technocratic Reform"); the word fills it: "Council of Technocratic Reform". |
| `support_percent` | Share of your empire's political power behind it (0–1). |
| `faction_approval` | Approval, 0–1. |
| `last_month_pops` / `pops_change` | Members, and how many joined or left last month. |
| `timed_modifier.items[].modifier="suppressed_faction"` | You suppress this faction. |
| `timed_modifier.items[].modifier` | Every modifier on the faction (`suppressed_faction`, `embraced_another_faction`, ...): the faction check reads their `faction_approval` from `common/static_modifiers`. |
| `support_power` | The political power behind it (`support_percent` is its share). Faction unity a month is split between factions by `support_power` × approval. |
| `flags` | Faction flags (keys; `has_pop_faction_flag`). On 4 factions of a 4.6.2 save, none of them the player's. |
| `ideology` | The faction's ideology (Willpower). Not in saves without that DLC (none of a 4.6.2 save's factions); a demand that needs one then counts as not met. |

## colony.&lt;ColonyId&gt;: colony state

Key = ColonyId (from `country.owned_planets`).

```
1526726656= {
    pop_groups= { 317 316 315 1291846254 }
    pop_jobs= { 897 898 ... 16781497 923 3952 922 5448 }
    districts= { 723 724 725 }
    governor=251658458
    stability=79.629
    crime=0
    amenities=11348.66  amenities_usage=7645.15  free_amenities=3703.51
    free_housing=2765   total_housing=10500     housing_usage=7735
    num_pops=7928       num_sapient_pops=7928
    final_designation="col_capital"
    species_refs= { 2483027970 158 }
    species_information= { 2483027970= { num_pops=7542 } 158= { num_pops=386 } }
    upkeep=   { energy=64.8195 food=75.37 trade=13.392 consumer_goods=102.87675 alloys=2.09 }
    produces= { energy=282.45095 minerals=67.11277 physics_research=18.45122 ... unity=63.28309 trade=215.21222 }
    profits=  { energy=217.63145 ... food=-75.37 ... }
    buildings_cache= { 16777829 33555255 3 806 ... }
    carrier= { type=planet reference=7 }
}
```

| Field | Meaning |
|-------|---------|
| `carrier.reference` (when `type=planet`) | **PlanetId** of the planet this colony is on. |
| `carrier.reference` (when `type=ship`) | **ShipId** of the arkship this colony is on: a nomad's. See [Nomads](#nomads). |
| `pop_groups` | PopGroupIds living here. |
| `pop_jobs` | PopJobIds (job slots) on this colony. |
| `districts` | DistrictIds. |
| `governor` | LeaderId of the planetary governor. |
| `stability`, `crime` | As shown in game. |
| `amenities` / `amenities_usage` / `free_amenities` | Amenities produced / used / surplus. |
| `total_housing` / `housing_usage` / `free_housing` | Housing max / used / free. |
| `num_pops` | Total pops. Not in saves from before 4.6 (none of 131 colonies in a 4.5.4 save); only there the sum of `species_information.<SpeciesRef>.num_pops` is used, which equals `num_pops` on every colony of the 4.6.1 save. `num_sapient_pops` can't stand in: it leaves out pre-sapients. 4.6 saves are read as recorded. |
| `final_designation` | Planet designation key (e.g. `col_capital`). |
| `species_information.<SpeciesRef>.num_pops` | Pops per species. |
| `produces`, `upkeep`, `profits` | Planet production, upkeep, and net (produces − upkeep) as the game recorded them. |
| `buildings_cache` | BuildingIds on the colony. |
| `last_month_growth_data.growth_and_size` | `month_start_size` and `growth`: pops at the start of last month and the net change since. `month_start_size + growth = num_pops` on all 15 colonies of a 4.6.2 save. It is net: births, assembly, migration, purges and deaths together. The `current_month_growth_details` breakdown next to it does **not** add up to it, so the app shows only the net. |

**Not in the save:** the maximum number of districts per type. The export
prints "max: not found in save".

## planets.planet.&lt;PlanetId&gt;: the celestial body

```
7= {
    colony=1526726656
    planet_class="pc_continental"
    planet_size=20
    name= { key="NAME_Unity" }
    coordinate= { x=-56.82324 y=85.08466 origin=101 randomized=no }
    owner=0  controller=0
    build_queue=1526726657
}
```

| Field | Meaning |
|-------|---------|
| `colony` | ColonyId back-reference. |
| `planet_class` | Class key (e.g. `pc_continental`, `pc_gaia`). |
| `planet_size` | Planet size. |
| `name` | Name template. |
| `coordinate.origin` | **SystemId** of the star system. |
| `build_queue` | ConstructionQueueId of the planet's build queue. |

## pop_groups.&lt;PopGroupId&gt;

```
317= {
    key= { species=2483027970 category="worker" }
    planet=1526726656
    size=3206
    habitability=1
    happiness=0.85488
    power=80.15  crime=9.30509  amenities_usage=2949.52  housing_usage=3206
    ethos= { ethics= { "ethic_militarist" ... } pops= { 1571 805 415 415 } }
}
```

| Field | Meaning |
|-------|---------|
| `key.species` | SpeciesRef. |
| `key.category` | Stratum (`ruler`, `specialist`, `worker`, ...). |
| `planet` | **ColonyId** (despite the name). |
| `size` | Number of pops in this group. |
| `habitability` | Habitability of this species on this planet (0–1, shown as %). |
| `happiness` | Happiness (0–1, shown as %). Left out when it is exactly 100%: no 1 is written in about 1,600 groups of two 4.6.2 saves, nor in a 4.5.4 one or eleven other 4.6.2 ones, though many sit at 97 to 99%. A group the game hasn't worked out yet lacks it as well, but has no `power` either. Never present for pre-sapients (`category="pre_sapients"`, none of 289 groups in a 4.5.4 and ten 4.6 saves): the game gives them no political power, so their happiness never counts. Shown as "-". |
| `ethos.ethics` / `ethos.pops` | The ethics this group's pops hold, by name, and how many pops hold each. They add up to the pops with an ethic; summed over your groups they match the country's `ethics_distribution` slot by slot (within 1%, as the country figure is cached monthly). |
| `ethics_attraction` | One value per ethic, in the slot order below: how strongly the group is drawn to each. Values are already cut off: an ethic under `POP_ETHOS_MIN_ATTRACTION` (2.1 in 4.6.2) is stored as 0. The game rewrites it only when the group shifts, so it can be up to about a year old. |
| `total_attraction` | The sum of `ethics_attraction` (66 of 66 groups). |
| `wanted_factions.wanted_factions` / `.pops` | The factions this group's pops want, as `{ faction=<id> }` for one that exists or `{ type="<faction type>" }` for one that doesn't yet, with the pops wanting each. Lined up with `ethos`. |
| `factions.objects` / `.pops` | The faction ids its pops are in now, and how many. Pops in no faction are left out. Summed over groups, each faction's pops equal its `last_month_pops`. |
| `approval_modifier` | `faction_approval_<level>`, the happiness modifier its members get from their factions' approval. Missing when the group is in no faction. |
| `timed_modifier.items[]` | Modifiers on the group, with `days` left. `pop_recently_conquered` (on every group of a freshly taken world, `days=3580` on five worlds of a 4.6.2 save taken about 20 days before) carries `pop_happiness` −0.2 and `pop_government_ethic_attraction` −0.25 in `common/static_modifiers`: People counts these pops and says so above the worlds drifting away. |

**Slot order of the per-ethic arrays** (`ethics_attraction` here, and the
country's `ethics_distribution`, `ethics_attraction`, `pops_ethics_change`):
the ethics in `common/ethics/00_ethics.txt` definition order. In 4.6.2 that is
25 slots: for each axis absolute, fanatic, regular (authoritarian,
egalitarian, xenophobe, xenophile, militarist, pacifist, spiritualist,
materialist), then gestalt. Checked by matching the named `ethos` sums
against `ethics_distribution` in a 4.6.2 save. **Saves from before 4.6 have
17 slots**: absolute ethics came with 4.6, and the order is the same without
them (checked the same way in a 4.5.4 save: egalitarian 7,073 in the array
against 7,085 named, materialist 5,719 against 5,726, xenophile 4,493 against
4,498, and the rest). An array of any other length is not read.

The export takes **habitability per species** from these groups. If groups of
the same species disagree, it shows the range.

## pop_jobs.&lt;PopJobId&gt;

```
923= {
    type="miner"
    workforce=992  max_workforce=1200  workforce_limit=1080  bonus_workforce=148.8
    pop_groups= { { pop_group=317 amount=992 } }
    planet=1526726656
}
897= { type="civilian" workforce=-1 max_workforce=-1 ... planet=1526726656 }       # unlimited, nobody in it
18=  { type="civilian" workforce=1984 max_workforce=-1 workforce_limit=-1
       pop_groups= { { pop_group=39 amount=1985 } } planet=15 }                  # unlimited, 1985 pops in it
```

| Field | Meaning |
|-------|---------|
| `type` | Job key (localised as `job_<type>`). |
| `workforce` | Pops currently working this job (**filled**). |
| `max_workforce` | Job capacity (**available**). |
| `workforce_limit` | Player-set limit. Below `max_workforce` when restricted. |
| `bonus_workforce` | Extra effective workforce from modifiers (kept in JSON only). |
| `pop_groups[].pop_group` / `.amount` | Which pop groups fill it, and how many pops each. |
| `planet` | **ColonyId**. |

Jobs with `max_workforce=-1` (`civilian`, `servant`, `peasant`, ...) are
unlimited "catch-all" jobs. Their `workforce` is `-1` while nobody works them
and the filled count otherwise (it can differ from Σ `amount` by 1 due to
rounding in the game). **Civilians** = Σ `amount` assigned to such jobs.
**Unemployed** = pop group `size` − Σ `amount` assigned to any job. Both are
plain totals of recorded numbers. In the 2264 fixture every capital pop is
assigned (7928 of 7928).

Some jobs are not work. Pops in `purge` are being purged; they are counted as
**Being purged** and not as workers or civilians. Jobs whose type ends in
`_unemployment` (`slave_unemployment`, `bio_trophy_unemployment`,
`cruise_passenger_unemployment`) hold pops with no work, so their `amount` is
added to **Unemployed**. Seen in the 2303 save: four conquered colonies whose
pops all sat in `civilian` and `purge` while their fixed jobs stood empty.

## districts / zone_slots / zones / buildings

```
districts:   723= { zone_slots= { 184549615 134217970 134217971 } type="district_city" level=8 }
zone_slots:  184549615= { zone_slot="slot_city_government" zone=723 }
zones:       723= { type="zone_default" buildings= { 16777829 33555255 3 806 16778258 33555156 } }
buildings:   16777829= { type="building_major_capital" position=0 }
```

The chain is: colony → district (type, `level`) → zone slots → zone (type) →
buildings. A slot whose `zone` is 4294967295, missing, or `none` is empty.
Zone IDs, district IDs and zone-slot IDs are separate ID spaces (zone 723 ≠
district 723).

Before 4.6 there are no zone slots: the save has no `zone_slots` block (any it
has is ignored, as the version decides), and a
district lists its zones itself, one per slot, with 4294967295 for an empty one
(seen in a 4.5.4 save):

```
districts:   0= { zones= { 0 1 2 } type="district_city" level=8 }
             6= { zones= { 4294967295 } type="district_mining" level=1 }
```

The chain is then colony → district → zone → buildings, and slots have no names.

## construction

```
construction= {
    queue_mgr= { queues= {
        7350= { items= { 452984921 1409286206 1442840593 335544415 } owner=0
                location= { type=2 id=7029 } simultaneous=1 type=planet }
    } }
    item_mgr= { items= {
        452984921= { queue=7350 paying_country=0 progress=231.25 progress_needed=360
                     resources= { minerals=360 }
                     buildable_planet_building= { building="building_factory_1" planet=203 zone=16777594 } }
        1442840593= { queue=7350 ... buildable_district= { district="district_city" planet=203 } }
        1207959584= { queue=10955 ... buildable_starbase_upgrade= { starbase_upgrade="starbase_level_starhold" starbase=555 } }
    } }
}
```

| Field | Meaning |
|-------|---------|
| `queues.<id>.items` | Items in queue order. |
| `queues.<id>.simultaneous` | How many items build at once. |
| `queues.<id>.location.id` | PlanetId (type=planet queue) or ShipId of the starbase station (type=starbase). |
| `items.<id>.progress` / `progress_needed` | Build progress so far / total, in build-time units (days at normal speed). |
| `items.<id>.resources` | Cost paid. |
| `items.<id>.buildable_*` | What is built: `buildable_planet_building.building`, `buildable_district.district`, `buildable_starbase_upgrade.starbase_upgrade`, `buildable_starbase_module.starbase_module`, `buildable_starbase_building.starbase_building`, `buildable_army.army_type`, `buildable_zone.zone`, ... The `planet` inside is a **ColonyId**. A queued zone also names its `district` (an id) and `zone_slot`; the zone is what's built. |

The export shows "remaining = progress_needed − progress (base days)". The
actual time depends on build-speed modifiers, which the save does not store.

## species_db.&lt;SpeciesRef&gt;

```
2483027970= {
    name= { key="PRESCRIPTED_species_name_humans2" }
    plural= { key="PRESCRIPTED_species_plural_humans2" }
    adjective= { key="PRESCRIPTED_species_adjective_humans2" }
    class="HUM"
    traits= { trait="trait_organic" trait="trait_adaptive" ... }
}
```

| Field | Meaning |
|-------|---------|
| `sapient` | `no` for pre-sapient species (23 of a 4.6.2 save's species). Missing means sapient. |
| `base_ref` | The species a subspecies came from. Two of your species can share a name (in a 4.6.2 save, Human 2483027970 and Human 281 with `base_ref=2483027970`); People then names the subspecies by the traits it has beyond its base, e.g. "Human (Geleboric Mutations)". |

## fleet.&lt;FleetId&gt;

```
3= {
    name= { key="HUMAN2_FLEET_StrikeForceWyvern" }
    ships= { 3 5 5506 ... }
    ship_class=shipclass_military
    movement_manager= { coordinate= { x=17.3 y=-19.3 origin=561 } ... }
    order_id=15
    current_order= { ... }              # only when the fleet has an order
    properties= { weapon=yes mobile=yes valid_for_combat=yes ... }
    fleet_stance=evasive               # civilian fleets
    hit_points=4020
    military_power=2645.35937
}
```

| Field | Meaning |
|-------|---------|
| `name` | Name template. |
| `ships` | ShipIds. |
| `ship_class` | `shipclass_military`, `shipclass_science_ship`, `shipclass_constructor`, `shipclass_colonizer`, `shipclass_transport`, `shipclass_starbase`, `shipclass_mining_station`, `shipclass_research_station`, `shipclass_observation_station`, `shipclass_military_station` (defense platforms), ... |
| `properties.civilian` / `.station` | Fleet type: `station=yes` = station/starbase/platform; `civilian=yes` = civilian; otherwise military. |
| `movement_manager.coordinate.origin` | **SystemId** of the fleet's current location; 4294967295 while it is between systems. |
| `movement_manager.target_coordinate.origin` | **SystemId** it is moving to. Read only while the fleet is between systems, and shown as "in transit to". It is the last system of `movement_manager.path` (checked on every such fleet in a 4.5.4 and a 4.6.2 save). |
| `military_power` | Fleet power as shown in game. The game's own fleet power for an empire counts only `shipclass_military` fleets: a marauder clan's defence platforms (`shipclass_military_station`) and starbases (`shipclass_starbase`) carry `military_power` too, and are counted apart as stations (checked on the Kazam Freebooters in a 4.6.2 save: 99,462 from seven warfleets, matching the Empires view, and 163k with their platforms and starbases). |
| `current_order` | The order block: the first key names the order (e.g. `build_megastructure_fleet_order`, `automate_fleet_order` with a `sub_order`). Missing = no current order. |

## ships.&lt;ShipId&gt;

```
3= {
    fleet=3
    name= { key="PREFIX_NAME_FORMAT" variables= { ... } }
    ship_design_implementation= { design=251662546 upgrade=4294967295 growth_stage=0 }
    section= { design="CORVETTE_MID_S3" slot="mid" weapon= { index=0 template="SMALL_DISRUPTOR_1" component_slot="SMALL_GUN_01" ... } ... }
    leader=33554529                     # the fleet admiral sits on one ship
    hitpoints=200  max_hitpoints=200 ...
}
```

| Field | Meaning |
|-------|---------|
| `fleet` | FleetId. |
| `name` | The ship's own name, listed under its design on the Military page. |
| `ship_design_implementation.design` | ShipDesignId of the design the ship is built to now. |
| `ship_design_implementation.growth_stage` | Which of the design's `growth_stages` the ship is at (0 except for bio-ships). |
| `section.weapon` | The weapons on the ship itself, without its shields, armour or core parts, so what a ship carries is read from its design. Checked on the 2264 save's 2,993 warships: every weapon is in the design's own slots, but for one mass driver on one ship. |
| `leader` | LeaderId of the commander on this ship (the fleet's **admiral**). |

## ship_design.&lt;ShipDesignId&gt;

```
251662546= { name= { key="HUMAN2_SHIP_Cannonball" } growth_stages= { {
    ship_size="corvette"
    section= { template="CORVETTE_MID_S3" slot="mid"
        component= { slot="SMALL_GUN_01" template="SMALL_DISRUPTOR_1" }
        component= { slot="SMALL_UTILITY_1" template="SMALL_ARMOR_3" } ... }
    required_component="CORVETTE_FUSION_REACTOR"
    required_component="HYPER_DRIVE_2" ... } } }
```

`growth_stages[0].ship_size` is the ship class (corvette, destroyer, cruiser,
science, constructor, ...). It is localised by its key (e.g. `corvette` →
"Corvette"). `section.component.template` is each part fitted and
`required_component` its core parts (reactor, drive, thrusters, sensors, combat
computer), named and sorted by `common/component_templates`. The Military page
shows them for each of your fleets, putting ships together when their design's name,
hull and parts are all the same: an older version of a design keeps its name under
another ShipDesignId, and gets a row of its own.

## leaders.&lt;LeaderId&gt;

```
33554529= {
    name= { full_names= { key="%LEADER_2%" variables= { { key="1" value= { key="HUMAN2_CHR_Gerardo" } }
                                                        { key="2" value= { key="HUMAN2_CHR_Ruiz" } } } } }
    class="commander"  level=3
    traits="leader_trait_roamer_2"  traits="leader_trait_resilient"
}
```

`bonus_skill_level` (when present) adds to `level` for the leader's skill.
`ethic` is the leader's ethic (`ethic_materialist`), `species` a SpeciesRef,
`country` the empire it belongs to, and `location.type` where it serves.
`country.<id>.owned_leaders` lists the empire's hired leaders. The
**recruitment pool** is the leaders whose `country` is the empire but who are
not in `owned_leaders` (in a 4.6.2 save they also carry
`recruitment_date="0.01.01"`); the faction check offers them as council
candidates, at the usual unity cost to recruit.

`country.<id>.government` holds the council: `council_positions` (the seat
ids), `council_agenda` (the agenda now running, `agenda_display_of_power`),
`council_agenda_progress` (how far along), and one
`council_agenda_cooldowns= { council_agenda="..." start_date="..." }` per
agenda resting after it finished.
The council is in `council_positions.council_positions.<id>`: `type` is the
position (`common/governments/councilors`; its `modifier` is × the skill),
`leader` the seated leader, `country` the owner. `country.<id>.ruler` is the
ruler's **LeaderId**.

## starbase_mgr.starbases.&lt;StarbaseId&gt;

```
475= {
    level="starbase_level_starhold"
    type="sshipyard"
    modules= { 0=shipyard 1=shipyard 2=shipyard 3=shipyard }
    buildings= { 0=crew_quarters 1=fleet_academy }
    build_queue=10866  shipyard_build_queue=11177
    station=6019
}
```

| Field | Meaning |
|-------|---------|
| `level` | Starbase level key. Its name comes from `common/starbase_levels` → `ship_size` → localisation (`starbase_starhold` = "Starhold"). |
| `modules.<slot>` | Module keys (localised as `sm_<key>`). |
| `buildings.<slot>` | Building keys (localised as `sm_<key>`). |
| `station` | **ShipId** of the starbase's station ship. |

Starbases have **no owner field**. Ownership is derived as:
starbase.`station` → ship.`fleet` → that FleetId is in the player's
`fleets_manager.owned_fleets`. The system comes from
`galactic_object.<id>.starbases`. Defense platforms are the player's fleets
with `ship_class=shipclass_military_station` in the same system.

## Nomads

Nomads (the Nomads DLC) own no systems and settle no planets. Read from a 4.5.4
save with two AI nomads in it, and two 4.6.2 multiplayer saves of one campaign,
12 years apart, with a player's nomad empire and four AI ones.

| Path | Meaning |
|------|---------|
| `country.<id>.is_nomadic` | `yes` for a nomad, missing for everybody else. |
| `colony.<id>.carrier` | `{ type=ship reference=<ShipId> }`: the colony lives on that arkship, so it has no PlanetId. |
| `ships.<id>.name` / `.planet_class` / `.planet_size` / `.build_queue` | The arkship's own name, `pc_ark`, its size, and the colony's build queue: what `planets.planet.<id>` holds for a settled colony. |
| `ships.<id>.coordinate.origin` | SystemId the arkship is in. It moves, and is in no system's `starbases` list. |
| `starbase_mgr.starbases.<id>.level` | `starbase_level_civilian_arkship_*` for an arkship's own starbase, `starbase_level_waystation_*` for a waystation. |
| `ships.<station>.resources` | What a waystation has collected and holds, by resource (`station` is the starbase's ShipId). An arkship or logistic ship has to pick it up. No budget line counts it, before or after. |
| `starbase_mgr.starbases.<id>.variables.waystation_collection_fill` | How full it is, 0 to 1, as the game last noted it. At 1 whatever is full stops piling up. |
| `country.<id>.waystation_networks_manager.connected_countries` | The empires its waylines count for: itself and those it has a Wayline Pact with. |
| `waystation_networks.<id>.waystations` | StarbaseIds joined into one wayline. A megastructure nomads can build needs a waystation joined to one of level 2 or more (a Wayport). |

**What a waystation gathers a month** is in no field; it follows from the rules:

1. *What the stations make.* Every body with a mining or research station
   (`planets.planet.<id>.shipclass_orbital_station`, whoever owns it) makes its
   deposit × (1 + the bonus of the empire that controls the body + the body's own
   (`station_*_produces_mult` of its modifiers: +1 at a stage 4 Arc Furnace) − 0.25
   in the space of an empire without a Wayline Pact). Bodies without a station make
   nothing. This is the figure the game shows under the system's name.
2. *What the modules take.* `collected_system_resources` of each module
   (`common/starbase_modules`) lists the resources, and its
   `starbase_collected_system_<resource>_add` what it makes itself (hydroponics 10
   food; an observatory by its star, `common/script_values/08_script_values_nomads.txt`).
3. *Collection Efficiency.* The sum of both × (1 + the level's
   `starbase_collected_system_resources_mult` (`common/ship_sizes/00_waystations.txt`)
   + the empire's `starbase_collected_system_resources_mult` and `..._<resource>_mult`).

The −0.25 comes from the modules' `triggered_system_modifier`, for the resources
that module collects, and is off for whoever `benefits_from_waystation_network`: a
Wayline Pact, a shared federation, or a subject. It lowers what the owner of the
space earns as well.

Checked against the game's own tooltips (2376.10.16, `198` alloys under a system's
name and `+401` in its waystation) and nine waystations that had filled up for years:
hydroponics and observatories, which nobody else's bonus touches, date each stock, and
the other resources come to the same number of months (95.2 energy, 96.1 rare crystals
and 96.6 physics at one; 83 to 87 for all five at another). Trade, which has no cut,
fits without it where everything else fits with it. Not counted: what Nebula
Refineries, observatories and trader offices add to a whole wayline, which reaches only
empires with a pact.

None of it is in the budget: three nomads with a dozen furnaces and swarms book none.
Ships do bring it in: over the 12 years between the two saves energy, minerals, motes,
gases, crystals and dark matter grew by about the monthly balance plus what the
waystations gather.

**Operational Reserves.** A nomad's energy and minerals sit in one store, one for one.
The game keeps it as the situation `situation_nomad_economy`
(`situations.situations.<id>`): `progress` is what is stored, the last
`stage_durations[].end` what fits, `stage` 0 to 3 Critical, Low, Medium and High. The
`energy` and `minerals` in `standard_economy_module.resources` run on far past that and
mean nothing.

**An arkship's figures.** The game's tooltip for the capital adds the empire's base
income (`budget.*.income.country_base`), and each colony pays trade for what it uses
more of than it makes: `deficit_trade_conversion_mult` of each resource
(`common/strategic_resources`; 0.125 for energy, 0.25 for consumer goods, 0.5 for
alloys). Neither is in `colony.<id>.profits`; the budget has the sum of the second as
`planet_resource_deficit` (1,103.06 in one save, and 1,103.06 by the rates).

Research a ship picks up goes into `standard_economy_module.resources` and from
there into the tech, without the research speed bonus: 4607.33 × 1.97 + 269.41
is the 9345.85 one tech gained in a month.

Nomads ignore closed borders, unless they were expelled:
`country.<id>.flags.expelled_from_<CountryId>` (the flag the game's scripts set;
not seen in a save yet). They may dig and enter rifts in
unowned systems, and in an empire's with a research agreement
(`can_excavate_outside_borders` and `can_explore_rifts_outside_borders` in
`common/game_rules`).

## megastructures.&lt;MegastructureId&gt;

```
93= { save_on_death=1 type="dyson_swarm_1" coordinate= { x=0 y=0 origin=156 randomized=no }
      owner=0 graphical_culture="humanoid_01" planet=2830 orbitals= { }
      build_queue=4294967295 dismantle_progress=0 dismantle_finish_date="0.01.01" }
26= { type="gateway_ruined" coordinate= { ... origin=156 } owner=0 planet=4294967295 bypass=7 ... }
```

| Field | Meaning |
|-------|---------|
| `type` | Megastructure type; the stage is part of the key (`dyson_swarm_1`, `_2`, ...). Name: localisation of the key ("Dyson Swarm: Array"). |
| `owner` | CountryId. The export lists those owned by the player. |
| `coordinate.origin` | **SystemId** it is in. |
| `planet` | **PlanetId** of the star/planet it is built at (none for gateways). |
| `build_queue` | ConstructionQueueId when an upgrade is queued, else none. |
| `upgrade.upgrade_to` | The next stage's type while an upgrade is under way. |
| `upgrade.progress` | Days of that upgrade done. |
| `upgrade.halted` | Non-zero when the upgrade is paused. |
| `overclock_type` | The process an Arc Furnace runs (`common/megastructure_overclock_types`); from stage III one of them smelts alloys. |

From the game files (`common/megastructures`): `build_time` (days),
unconditional `resources.upkeep` (shown as "base upkeep", before modifiers),
and `use_planet_resource = yes` (output comes from the body it is built on).

### Megastructures being built: fleet.&lt;FleetId&gt;.current_order

A megastructure under construction is not in `megastructures` yet; it is the
construction ship's order:

```
current_order= { build_megastructure_fleet_order= {
    type="dyson_swarm_1" coordinate= { x=0 y=0 origin=156 randomized=no } planet=2830
    resources= { unity=1000 alloys=500 } progress=566 in_progress=yes ... } }
```

| Field | Meaning |
|-------|---------|
| `type` | Megastructure type being built. |
| `coordinate.origin` | SystemId of the build site. |
| `planet` | Usually the PlanetId of the target star. While the ship is still travelling (`in_progress` absent, `progress=0`) it can hold an id from another namespace (seen: the capital's ColonyId), so the export only uses it if that planet is in the build system. |
| `progress` | Days of construction done (compared with the game-file `build_time`). |
| `in_progress` | `yes` once the ship is building. |
| `resources` | Cost paid. |

## galactic_object.&lt;SystemId&gt;

```
561= { name= { key="Kiram" } planet=6382 planet=6383 ... starbases= { 475 } star_class="sc_g" ... }
```

| Field | Meaning |
|-------|---------|
| `name` | System name template. |
| `starbases` | StarbaseIds in the system. |

**Who owns a system.** The save stores no owner on the system. The owner is
found through its starbase: `starbases` → `starbase_mgr.starbases.<id>.station`
(a ShipId) → `ships.<id>.fleet` → the country whose
`fleets_manager.owned_fleets` holds that fleet. A system with no starbase is
unclaimed. A system can hold two: enclaves, voidworms and the Caravaneers can
have a station (a `level` with `enclave`, `voidworm` or `caravaneer` in it) in an
empire's system. The empire's own starbase decides then. Nomads never own a
system: their waystations (`starbase_level_waystation_*`) stand in the list of
whoever's system they are in, sometimes alone, and don't count.

### Planets inside the borders

For every planet and star in a system the player owns (and, for megastructure
sites, in every other system), the export reads from `planets.planet.<id>`:

| Field | Meaning |
|-------|---------|
| `planet_class`, `planet_size` | World type (`pc_arid`, `pc_gas_giant`, ...) and size. |
| `owner`, `controller` | CountryIds; a planet with an owner is someone's colony. |
| `moon_of` | PlanetId of the body it orbits, for moons. |
| `deposits` | DepositIds; `deposit.<id>.type` gives the deposit (`d_rich_mountain`, `d_minerals_3`, blockers such as `d_toxic_kelp`). |
| `timed_modifier.items[].modifier` | Planet modifiers in force. |
| `flags` | Planet flags (pre-FTL natives, special worlds). |
| `terraformed_by` | CountryId that terraformed it, when someone did. |
| `megastructures` | MegastructureIds built at it (`megastructures.<id>.type`). |
| `shipclass_orbital_station` | The orbital mining or research station on it, if any. |

Habitability for the player's species comes from the game files: the
species' traits (`common/traits`: `pc_<class>_habitability`,
`pop_environment_tolerance`, `habitability_floor_add`), the world type's own
tolerance (`common/planet_classes`), and the `pop_environment_tolerance` of
the planet's modifiers (`common/static_modifiers`) and deposits, kept
between the floor and 100%. Techs, traditions, civics and buildings are not
included, and the views say so. "Seen" habitability is the best
value the save records for that species on a colony of the same type
(`pop_groups.<id>.habitability`).

## Empires and diplomacy

### country.&lt;id&gt;: every empire

Empires are countries whose `type` is `default` (normal empires),
`fallen_empire` / `awakened_fallen_empire`, a marauder type
(`dormant_marauders`, `awakened_marauders`, `ruined_marauders`,
`marauder_raiders`), a crisis type, or `nomad`. Fauna, enclaves, pre-FTL
civilisations, factions and event countries are left out.

| Field | Meaning |
|-------|---------|
| `military_power` | Fleet power as the game shows it: warships only, and a nomad's arkships (`properties.station` and `.mobile` both `yes`). It leaves out special ships (`ship_class=shipclass_military_special`: Behemoths, Colossi, Star-Eaters): an empire with 41 million in Behemoths has 315,589 here. The Empires view and the map add them and say so. |
| `flags.declared_crisis` | The Galactic Community declared it the Crisis. |
| `economy_power`, `tech_power` | The game's own ratings. |
| `victory_rank` | Place in the victory score. |
| `num_pops` | Pops in the empire. Not in saves from before 4.6 (none of 81 countries in a 4.5.4 save); only there the Empires view uses the sum over its colonies in `owned_planets`, which equals `num_pops` for all 57 countries of the 4.6.1 save. Your own empire's report keeps it as not found and shows the sum beside it. |
| `used_naval_capacity` | Naval capacity in use. |
| `owned_planets`, `controlled_colonies` | PlanetIds it owns and colonies it holds. |
| `federation`, `associated_federation` | FederationId it is a member or an associate of. |
| `overlord`, `subjects` | Its overlord's CountryId and its subjects. |
| `fleets_manager.owned_fleets` | Its fleets: warships are fleets with `ship_class` `shipclass_military` or `shipclass_military_special`; a fleet with `properties.station` is a starbase. |
| `tech_status.technology` / `tech_status.level` | Its researched techs and each one's level, the same layout as the player's (see "tech_status: research"). The Research page rates every regular empire's techs from these (see "Research pace against other empires"). |
| `empire_size` | Its empire size, as for the player. |
| `budget.current_month.balance` | Its monthly budget, the same layout as the player's; the `*_research` totals are what it researches a month. |

A colony's `species_information` block lists `num_pops` per species, which
gives each empire's species mix. Ship hulls come from each ship's
`ship_design_implementation.design` and `growth_stage` →
`ship_design.<id>.growth_stages[n].ship_size`. What a design carries is
`growth_stages[n].section[].component[].template` plus
`required_component`, named from `common/component_templates`.

### country.&lt;id&gt;.relations_manager.relation

One entry per country this empire knows, with `country` and yes/no flags:
`contact`, `communications`, `is_rival`, `borders`, `closed_borders`,
`defensive_pact`, `non_aggression_pledge`, `commercial_pact`,
`research_agreement`, `migration_access`, `embassy`, `alliance`, `guarantee`
(this empire guarantees the other's independence). `truce` is a TruceId:
`truce.<id>` holds `start_date` and `truce_type`; the end date shown is the
start plus the `TRUCE_YEARS` define (10 in 4.6.2). `truce_type` is `war`, `alliance` or
`guarantee`; a war that ended without a winner has no entry in the event log, so the
history takes its end from the truce it left.

"Met" means the player's own relation with that country has `contact = yes`.
`intel_manager.intel` holds the player's intel level on each country.

With **Your intel only** on, the Empires view shows each fact only at the intel
level the game needs for it (from `common/intel_levels` and
`common/intel_categories`, 4.6.2): government 10/40/70,
diplomacy 20/50/80, economy, technology and military 30/60/90. Fleet power is
exact at military 90, a word (Overwhelming to Pathetic, as in-game) from
military 30, and hidden below. Empires you haven't met count as intel 0.

### federation.&lt;id&gt;

`name`, `leader` (the president's CountryId), `members` and `associates`
(CountryIds).

```
federation_progression = {
    federation_type = "default_federation"
    laws = { law_category_fleet_contribution = fleet_contribution_none ... }
    perks = { { level = 1 type = "default_federation_passive" } { level = 2 type = "federation_fleet_size_1" } ... }
}
```

`laws` maps each law category to the law in force, and `perks[].type` lists
the perks unlocked so far (keys in `common/federation_perks`). The fleet
contribution law sets how much naval capacity every member gives up to the
federation fleet.

### agreements.agreements.&lt;id&gt;: overlords and subjects

Only agreements with `active_status = active` count. `owner` is the overlord,
`target` the subject. `term_data.agreement_preset` names the kind of subject
(seen: `preset_vassal`, `preset_vassal_balanced`, `preset_vassal_oppressive_ai`,
`preset_prospectorium_mean_01`, `preset_scholarium_mean_03`), and
`term_data.discrete_terms[]` (`key` / `value`) holds the terms; the war ones
are `joins_overlord_wars` and `joins_subject_wars` (values such as
`joins_overlord_wars_defensive`, shown without the prefix).

### war.&lt;id&gt;

| Field | Meaning |
|-------|---------|
| `name`, `start_date` | War name template and start date. |
| `attackers[]`, `defenders[]` | `country`, `call_type` (why it joined; seen: `primary`, `overlord`, `subject`, `defensive`, `trade_deal`) and `caller` (the CountryId that called it in; none for the main parties). |
| `attacker_war_goal.type`, `defender_war_goal.type` | War goals (seen: `wg_subjugation`, `wg_conquest`, `wg_independence`, `wg_humiliation`, `wg_assert_overlordship_rebellion`). |
| `attacker_war_exhaustion`, `defender_war_exhaustion` | 0 to 1; the game forces a status quo at 1. |

### gamestate.galaxy: game setup

`galaxy = { template="huge" difficulty=... crises=0.75 ... }` holds the
settings chosen when the game was set up. Each key is named from the game's
setup screen text, and the values are shown as the game shows them (sizes,
multipliers, on/off, years). `meta.required_dlcs` lists the DLC the save uses.

## The galaxy map

The map view reads the whole galaxy, not just the player's empire
(`crates/save/src/extract/galaxy.rs`). Coordinates are mirrored on x so the
map faces the same way as the game's.

### galactic_object.&lt;SystemId&gt;: every system

```
5= { coordinate= { x=92.48 y=321.47 origin=4294967295 ... } name= { key="Botein" }
  planet=1658 planet=1659 ... star_class="sc_pulsar"
  hyperlane= { { to=805 length=39 } { to=335 length=25 } { to=220 length=24 } { to=95 length=15 } }
  flags= { marauder_system=62808000 marauder_capital_3=62808000 marauder_cluster=62808000 ... }
  starbases= { 86 } ... }
```

| Field | Meaning |
|-------|---------|
| `coordinate.x`, `coordinate.y` | Where the system sits on the galaxy map. |
| `hyperlane[].to`, `.length` | Lanes to other systems and their length; every lane is listed from both ends. |
| `star_class` | Star type. |
| `planet` (repeated) | PlanetIds in the system. |
| `bypasses` | BypassIds (wormholes, gateways, L-Gates, relays) in the system. |
| `flags` | System flags. Each marauder clan's home has `marauder_capital_N`; the voidworm home has `voidworms_system`. |
| `claims[]` | Each empire's claim on the system: `owner`, `date` and `claims` (the claim strength), e.g. `{ owner=32 date="2303.01.24" claims=10 }`. |

### bypasses.&lt;BypassId&gt;

```
24= { type="wormhole" active=yes linked_to=25 connections= { 25 } ... }
23= { type="lgate" active=no ... }
```

`type` (seen: `relay_bypass`, `wormhole`, `gateway`, `lgate`,
`shroud_tunnel`), `linked_to` (the BypassId a wormhole leads to) and `active`
(`no` while a gateway or L-Gate is still closed).

### nebula (top level, one per cloud)

`name`, `coordinate.x` / `.y` and `radius`.

### Countries, as the map uses them

For every country: `type`, `name`, `personality`, `flag.colors` (the colour
names; their map RGB is `map = rgb { }` in the game's `flags/colors.txt`),
`starting_system`, `military_power`, `fleets_manager.owned_fleets` and
`tech_status.technology` (empires and fallen empires only).

| Field | Meaning |
|-------|---------|
| `capital` | A **ColonyId**, not a planet. Its colony's `carrier.reference` (with `carrier.type = "planet"`) gives the planet. |
| `ai.prepare_war`, `ai.target`, `ai.prepare_war_date_start`, `ai.prepare_war_date` | An AI getting ready for war: whom, since when and until when. |
| `relations_manager.relation[]` | `closed_borders`, `is_rival` and `alliance` between every pair. Closed borders only matter between empires: the map ignores them for fauna and other non-empire countries. |

For the player's own country it also reads `ascension_perks`,
`crisis_progression.level` (written once for each level reached on a crisis
path; `common/crisis_levels` lists the menace perks each gives, all of them),
`timed_modifier.items[].modifier`, `events.special_project[].special_project`,
`founder_species_ref` → `species_db.<id>.class`, each relation's `contact`,
`hostile` and `killed_ships`, and `first_contact.contacts` →
`first_contacts.contacts.<id>.country` / `.status`. These decide which
creature options (study, hunt, tame…) the empire can still take.

#### Fallen empires

Read for every country whose `type` is `fallen_empire` or
`awakened_fallen_empire`, and checked in 4.6.2 saves and the 4.5.4 save we have
(only hive fragments there).

| Field | Meaning |
|-------|---------|
| `personality` | Which kind it is: `fallen_empire_xenophobe`, `…_xenophile`, `…_spiritualist`, `…_materialist`, `…_machine`, `…_hive_mind`; `awakened_…` once awake. The machine that turns on everyone is `berserk_fallen_empire_machine`. |
| `flags` | Which hive fragment it is (`fallen_empire_hive_growth`, `_war`, `_control`); `fallen_machine_empire_awaken_1` (will help against the Contingency) or `_2` (will attack everyone), rolled when the game begins; `fallen_empire_lost_war` (makes no more demands); `sleepers_awake_ancient_rival` (picked as the rival of the one that woke); `fe_task_<task>_origin` while a task it gave is open. |
| `relations_manager.relation[].modifier[]` | Its lasting opinion modifiers of that country: `modifier`, `start_date` and `value`, what is left of it. `opinion_accepted_fallen_empire_request` and so on record what has passed between them. An `opinion_insult` still below −99, or any `opinion_refused_fallen_empire_demand`, `opinion_angered_fallen_machine_empire` or `opinion_majorly_failed_fallen_empire_task`, is held against you. |
| `last_changed_country_type` | Once awake: the day it woke. |

Its pops and slaves are the sums of `num_pops` and `num_enslaved` in its
colonies' `species_information`. Robots in servitude are not in `num_enslaved`.

| Elsewhere | Meaning |
|-----------|---------|
| `saved_event_target` (top level, many) | Each has a `name`, a `type` and an `id`. `strongest_fragment` is the hive fragment that would wake. `fallen_empire_hive_forgotten` is the country whose fleets guard Last Thought, the system between the three; once it has none left, that fragment wakes ten times sooner. |
| `flags` (top level) | `sleepers_awake_happened`: one has woken on its own, and no other will. `guardians_of_the_galaxy_happened`: one woke to fight a crisis, and no other will. `sleepers_awake_rival_waking`: the rival of the first is on its way, which also rules out a crisis waking one. |
| planet `flags` `fallen_empire_world`, planet modifier `holy_planet` | A world that belonged to a fallen empire at the start, and a Holy World. |
| `country.<id>.relics` | `r_severed_head`: Zarqlan's Head, which lets its owner settle Holy Worlds. |

Its ships and designs are read the way creatures' are, to work out what hurts them.

#### What the player's empire knows

When wire control's **Other empires** is set to *Intel* or *Hidden*, the map
shows only what the shown empire knows. It reads these fields from that
empire's own `country.<id>` block. They are present in 4.6.2 saves and in the
4.5.4 save we have.

| Field | Meaning |
|-------|---------|
| `terra_incognita.systems` | The systems it has charted. This is what lifts the game's unexplored fog. Lanes into any other system are hidden, as the game does (`HIDE_HYPERLANES_OUTSIDE_TERRA_INCOGNITA = yes`). A 2200 start lists the 4 home systems; a 2303 save lists 788 of 989. |
| `highest_intel_level` | One number per system, in system-id order, 0–4: the best intel it ever had there. A system is charted exactly when this is above 0, in every save we checked. The map shows planet types and deposits from 2 (Medium: "planet types") up. |
| `intel_level` | The same list for intel right now. 3 (High: "fleet movement") or more means the system is inside its sensors: there it sees other starbases' guns. |
| `sensor_range_fleets` | The fleet ids its sensors see, its own included. Other fleets show only if they are in this list or remembered in `intel`. |
| `intel = { { object=<system> hostile = { { owner military_power … } } } }` | The hostile fleets it last saw in each system. A fleet out of sight stays on the map only where a remembered one of the same owner was. |

Intel on other empires (`intel_manager.intel`, as in
[every empire](#countryltidgt-every-empire), with the thresholds from
`common/intel_levels`) decides the rest, as in the Empires view:

- **under 30 military intel:** their fleet power is unknown, and so are their war plans;
- **30 to 89:** the game's relative word (Pathetic … Overwhelming) instead of a number;
- **90 and up:** the number;
- **10 government intel:** their capital;
- **20 diplomatic intel:** their federation;
- **50 diplomatic intel:** their pacts and subjects;
- **90 economic intel:** their colonies' pops and output.

Their technology is never shown, as in the game. An empire that has never met
yours gets no name. With *Hidden*, every other empire counts as unmet. A
starbase's guns are hidden unless it is in your sensors or your military
intel on its owner is 30 or more. Decisions that need a power the player
cannot see treat it as equal to theirs, so nobody is written off unseen.

### Fleets, starbases, colonies and the rest

| Where | Fields |
|-------|--------|
| `fleet.<id>` | `ship_class`, `military_power`, `movement_manager.coordinate.origin` (the system it is in), `movement_manager.orbit.orbitable.planet`, `ships`, `name`. Its owner is the country whose `owned_fleets` lists it. |
| `starbase_mgr.starbases.<id>` | `level`, `modules`, `buildings`, and `station` → `ships.<id>.fleet` for its owner, system and power. The map sorts starbases into defence forts, shipyards, anchorages and trade hubs by their modules and buildings. |
| `colony.<id>` | `carrier.reference` (the planet) and `produces`. **The colony has no owner field** (none of 270 colonies in a 4.6.2 save or 131 in a 4.5.4 save): the owner is the planet's `planets.planet.<id>.owner`. Pops come from `pop_groups` as in [colony](#colonyltcolonyidgt-colony-state). |
| `megastructures.<id>` | `type`, `owner`, `planet` and `coordinate.origin` (its system). |
| `archaeological_sites.sites.<id>` | `type` and `location.id` (the planet). A site with `last_excavator_country` and no `index` is finished. |
| `galactic_community.members` | Members of the Galactic Community. |

Creature ships (fleets of countries that are not empires), and the ships of
marauder clans (`dormant_marauders`, which are empires but are fought the same way), also read
`ships.<id>.max_hitpoints`, `max_armor_hitpoints`, `max_shield_hitpoints` and
`ship_design_implementation.design` → `ship_design.<id>`: the hull
(`ship_size`, in `growth_stages[0]` for creatures that grow) and the parts
(`section[].component[].template`, `required_component`). The hull also
tells voidworms apart: every `voidworms_*` hull counts towards the plague
(`voidworms_titan` three times), `voidworm_nest` does not, but the plague
needs at least one nest.

### Galaxy setup used for events

From `gamestate.galaxy`: `mid_game_start` and `end_game_start` (years after
the `START_YEAR` define), `crises`, `template` (galaxy size) and
`voidworms_scaling`. The Great Khan, marauder raids and the voidworm plague
use them, with the odds taken from the game's own events
(`marauder.500`, `marauder.100`, `grand_archive.2300`).

---

## Event log

### country.&lt;id&gt;.timeline_events

The game's own record of what happened to a country, oldest first. Every
country has one, not only the player's. In the saves checked it is never
trimmed: a 2303 save still has the entries of 2200, and an earlier save's log is
always exactly the beginning of a later one's.

```
timeline_events= {
    { date="2200.01.01" definition="timeline_event_year" }
    { date="2207.04.01" data={ 0 598 } types={ country planet } definition="timeline_first_colony" }
}
```

| Field | Meaning |
|-------|---------|
| `date` | When it happened. |
| `definition` | What happened (`timeline_first_rebellion`, `timeline_war_won`, `timeline_deficit`...). `timeline_event_year` is added every new year and says nothing; it is skipped. |
| `types`, `data` | What it is about, side by side: `country`, `planet`, `megastructure`, `species`, `galactic_object`, `storms`. Both are left out when it is about nothing in particular. |

Other fields the history reads: `country.<id>.victory_score`,
`country.<id>.last_changed_country_type` (a date: a fallen empire waking up has
no log entry), `planets.planet.<id>.colonize_date`, and `galaxy.name`, an id the
game gives a galaxy when it is made. It is the same in every save of a campaign.

### Telling a reloaded game apart

Loading an old save and playing on makes a second turn of events. A recorded
save belongs to the shown game's past when, for every country both have, its log
is the beginning of the shown one's, and the shown log's next entry is not older
than the save. A country with an empty log counts too: it was there, and
nothing had happened to it. Where the log can't tell (a few weeks played twice
with nothing logged), the files do: a save written after one with a later date means an older
save was loaded in between.

## Names

Names are stored as templates:

```
name= { key="PLANET_NAME_FORMAT" variables= {
    { key="PARENT"  value= { key="Canopus" } }
    { key="NUMERAL" value= { key="I" literal=yes } } } }
```

The tool resolves them with the game's English localisation:

* `key` is looked up in `localisation/english/**/*.yml`. `$VAR$` is replaced
  by the variable of the same name; other `$key$` references are looked up
  recursively (`PLANET_NAME_FORMAT: "$PARENT$ $NUMERAL$"`).
* A key the game doesn't have is looked up in the mods listed in `meta.mods`:
  each `.mod` file in the `mod` folder next to `save games` gives a mod's `name`
  and `path`, and its `localisation/**/*_l_english.yml` files are read. Text the
  game does have is never replaced. From a 4.6.2 save, where a mod has
  `the_c:0 "The"`:

  ```
  key="%ADJ%" variables={ {key="1" value={key="the_c" variables={ {key="1" value={key="Xdosudzians"}} }}} }
    -> "The Xdosudzians"
  ```
* `literal=yes`, or a key with no localisation entry (player-typed names such
  as `"Unity I"`), is used as is.
* Engine formats that have no localisation entry:
  `%LEADER_N%` joins variables `1`..`N` with spaces, `%SEQ%` fills `fmt` with
  ordinal/cardinal/roman forms of `num`, and `%ACRONYM%` takes the initials of
  `base`.
* `%ADJECTIVE%` is the `adjective` variable followed by variable `1`, and
  `%ADJ%` is variable `1`'s own key (a prefix word) followed by *its* variable
  `1`. From the 2268 autosave:

  ```
  key="%ADJECTIVE%" variables={ {key="adjective" value={key="SPEC_Tortoka"}} {key="1" value={key="Foundation"}} }
    -> "Tortoka Foundation"
  key="%ADJ%" variables={ {key="1" value={key="Great" variables={ {key="1" value={
      key="%ADJECTIVE%" ... adjective=SPEC_Uva-Xavani, 1=Coalition }} }}} }
    -> "Great Uva-Xavani Coalition"
  ```
  When variable `1` of `%ADJ%` is itself an engine format, it is shown whole after
  the `adjective` variable, if there is one. A war in a 4.6.2 save played with a
  war name mod:

  ```
  key="%ADJ%" variables={ {key="adjective" value={key="Covenant"}} {key="1" value={key="%ADJ%" variables={
      {key="1" value={key="Crusade" variables={ {key="1" value={key="%ADJ%" ... againstwnv, Lugbash }} }}} }}} }
    -> "Covenant Crusade against Lugbash"
  ```
* Colour codes (`§Y…§!`), icons (`£energy£`) and scripted text (`[Root.GetName]`)
  are removed.

## Phase 2: facts used to check which techs the empire can get

A tech's `potential` block (game files) decides whether the empire can ever
get it. The tool checks it against these recorded facts:

| Fact | Where in the save |
|------|-------------------|
| Ethics, civics, origin, authority, government | `country.ethos.ethics`, `country.government.{civics,origin,authority,type}` |
| Ascension perks | `country.ascension_perks` |
| Traditions | `country.traditions` (tradition keys such as `tr_discovery_adopt`) |
| Researched techs | `country.tech_status` (`technology=` entries) |
| Country flags | `country.flags` keys: `flags= { human_2=62808000 custom_start_screen=62808000 ... }` (value is the date it was set) |
| Galaxy-wide flags | top-level `flags` keys: `flags= { origin_shoulders_of_giants_used=62808000 ... }` |
| Policy flags | `country.policy_flags= { "diplo_stance_expansionist" ... }` |
| Country type | `country.type="default"` |
| Active DLCs | meta `required_dlcs` |

About `required_dlcs`: it lists the DLCs the save uses, **not** every DLC you
own (the 2264 fixture does not list Utopia, for example). So a DLC listed there
counts as active, and for other DLCs the `[dlc]` section of
stellaris-overseer.toml decides (`not_owned`, `assume_others_owned`).

Conditions the save cannot answer (for example `uses_ship_category`,
scope changes like `any_owned_planet = { ... }`, comparisons like
`days_passed > 100`) are "unknown". One more source of facts is used for
those: a tech that is **currently offered, being researched or researched** had
its `potential` met. Each `key = yes/no` at the top level of such a tech's
potential is taken as true for the empire (if two techs disagree, the key is
dropped). Example: Destroyers (`country_uses_bio_ships = no`) is researched,
so other techs requiring `country_uses_bio_ships = no` pass.

Checks on the 2264 fixture: of 683 techs, 303 have no conditions, 233 pass,
136 fail, 11 cannot be decided. No offered or researched tech fails its
conditions (this is a test).

### Tier rule

`common/technology/tier/*.txt` gives `previously_unlocked` per tier (tier 1: 0,
tiers 2 to 5: 6), described in the file as "how many techs in the previous tier
has to be researched before the tier is unlocked". The file does not say
whether this counts per research area. Both the 2264 fixture and the player's
2266 autosave fit the **per-area** reading. For example, Star Fortress (tier 3
engineering) is offered with exactly 6 tier-2 engineering techs researched. The
tool uses the per-area count and shows it ("you have N"). This is an
observation, not a game-file statement.

## Phase 2 notes: `tech_status.potential`

`potential` is a list of `"tech_key"="number"`. All current `alternatives`
appear in it. The meaning of the number is not documented, so the tool does
not use this list. Availability comes from game-file prerequisites and
conditions, the tier rule, and the save's researched/offered lists.

## Empire flag (game files, not the save)

The web UI draws the flag from `country.flag`. The background DDS is a mask:
where a pixel is red it takes flag colour 1, green colour 2, blue colour 3
(mixed by the channel values). Colour names resolve through
`flags/colors.txt` (`red = { flag = rgb { 158 22 22 } ... }`; some colours are
written as `hsv`). The emblem DDS (128×128, full colour) is drawn over the
whole flag. The `flags/<category>/map/` versions of emblems are white masks in
a different position and are not used.

The overview's wide banner is the background alone, coloured the same way and
widened to 3:1: the square pattern sits in the middle at full height and its
left and right edge columns run on to the sides, so stripes, circles and plain
fields keep their shape at any width.

**The dashboard's colour.** The page prints in one of the flag's colours, so
each empire's dashboard wears its own colours. The colour is picked from flag
colours 1 to 3 that have colour at all (OKLCH chroma 0.055 or more; black,
grey and white don't count), preferring the one whose lightness needs the
least change to sit between 0.34 and 0.54, with a small preference for colour
1. Its lightness is then lowered until bone-coloured text on it has a contrast
of at least 5:1. A flag with no such colour, or one in (nearly) the State Wire
red, keeps the State Wire red. Red that means "bad" (losses, alerts,
dangerous techs, rivals) is a separate, fixed colour.

## Game art (game files, not the save)

The web UI shows game art for resources, jobs, buildings, districts, zones,
planet classes, ethics, civics, authorities, origins, traditions, ascension
perks, megastructures and starbase parts. Names go to files in this order:
the sprite of that name in `interface/**/*.gfx` (`spriteType = { name
texturefile }`, first definition wins, animated sprites skipped), then the
category's icon folder under `gfx/interface/icons/`. A megastructure stage
without its own file (`dyson_sphere_1`) uses the family's file
(`dyson_sphere.dds`). Planet scenes are `species_preview_bg_<class without
pc_>`. The art is small (29 to 98 pixels for icons, 330×250 for planet
scenes), so the server enlarges it by a whole factor with a Catmull-Rom filter
(on premultiplied alpha, so transparent edges do not darken) until the long
side reaches 160 pixels for icons, 384 for the flag emblem and 990 for planet
scenes, and sends lossless PNG. The browser then only ever scales down, which
keeps edges sharp on high-density screens and at any zoom.

## Tech effects and dangerous techs (game files, not the save)

A tech's `modifier = { key = value }` block is what researching it changes.
The name shown is the localisation of `mod_<key>`, `MOD_<KEY>`, or for country
modifiers `mod_country_<key>` / `MOD_COUNTRY_<KEY>`. Names that depend on the
empire (`[GetFactorySwapPluralWithIcon]`, or a `$key$` with no entry) are not
used: job output and upkeep fall back to the job's name ("Artisan Jobs
output"), anything else to the key made readable. A key ending in `_mult` is a
share and shows as a percentage; `_add` is a flat number.

`is_dangerous = yes` marks a dangerous tech. The game stores no reason with
the flag. The rules that react to it are read from `common/policies`,
`common/ethics`, `common/governments/civics`, `common/traditions` and
`common/ascension_perks`: any `modifier` or `country_modifier` whose key
mentions `dangerous_tech` (in 4.6.2: the research policy options "Restrictions
Imposed", `dangerous_tech_draw_chance_mult = -1`, and "Refactored
Restrictions", and the Materialist ethic's
`guaranteed_rare_or_dangerous_tech_add`). The tech record marks the ones the
empire has, from the save's policies, ethics, civics, traditions and perks.

## Tech icons (game files, not the save)

A tech's icon is `gfx/interface/icons/technologies/<tech key>.dds`, unless the
tech definition has an `icon` field. A bare name in `icon` points to
`gfx/interface/icons/technologies/<name>.dds`, and a value with `/` in it is a
path from the game folder. With the game files for 4.6.2, every tech resolves
to a readable file (the test `every_tech_has_a_readable_icon_in_the_sheet`
checks this). The files are square DDS images, almost all 52×52 pixels,
stored as DXT1/DXT3/DXT5 or as uncompressed RGB(A). For the exported
`techtree.html` the tool scales the odd ones to 52×52 and packs all icons into
one JPEG in the game-data cache. The cache is rebuilt when the files in that
folder change. The web UI does not use the sheet: it asks for each icon as its
own enlarged PNG (see "Game art").

## Research cost for your empire (game files, not the save)

The save stores only base costs. What a tech costs the empire is
(game-file `cost` + `cost_per_level` × the levels researched) × (1 + difficulty
step × tier) × the galaxy's `technology` cost setting × (1 +
`EMPIRE_SIZE_TECH_COST_PENALTY` × (empire size − `EMPIRE_SIZE_BASE`)), with
both defines read from `common/defines` (0.002 and 100 in 4.6.2). Empire size
765 gives × 2.33.

The difficulty step is `TECH_COST_DIFFICULTY_SCALE_MULT` (0.025) × the galaxy's
`technology_difficulty_scale` ("Difficulty Adjusted Technology Costs": off 0, low
1, normal 2, high 3, extreme 4) × its `difficulty` (civilian 0 to grand admiral
6), after the developers' formula in dev diary 328. On grand admiral with the
normal setting a tier 5 tech costs 2.5 times as much. Checked on two 4.6.2 saves
(22 empires, 282 techs begun, grand admiral): in every tier the most points any
tech held were just under this price and over what one tier less would give,
bar one event tech whose points a script sets; and what one empire finished in
the 12 years between them comes to the research it made.

"Time left" is the cost still to pay divided by the progress a month: this
month's research income for that area (`budget.current_month`) × (1 +
`all_technology_research_speed` + `country_<area>_tech_research_speed` +
`category_<category>_research_speed_mult` for each of the tech's categories),
with the speeds summed from your empire's modifiers (see "Empire modifiers").
Checked on a 2302–2303 campaign: progress between the autosaves of 2302.07.01,
2303.01.01 and 2303.07.01 was 1.420–1.425 × the research income in each area,
and the modifiers sum to 0.42 (Discovery finisher +10%, the head of research's
seat +10% at skill 5, Administrative AI +5%, a scientist councillor's subclass
+5%, the ruler's subclass +5%, Inquisitive +2%, Paranoid −5%, and the
no-focus research policy +10% in each area). On the two 4.6.2 multiplayer saves
it fits only with the situation's stage (+10%) and the crisis path's menace perks
(+25% for one empire, +15% society for the other) counted.

## Research pace against other empires (game files and save)

The Research page compares the shown empire with every regular empire
(country `type` `default`; fallen empires, marauders and the like are left
out):

- **What techs are worth.** Each researched tech counts at its base `cost`
  from `common/technology`, and a repeatable tech once per level. This is
  how the game rates technology too: a country's `tech_power` is
  `TECH_BASE_POWER` (200) + this sum ÷ `TECH_POWER_COST_DIV` (100), which
  matched all 99 countries of the test saves exactly. A rare or late tech
  costs more, so it counts for more than a count of techs would give it.
- **Ahead or behind empires your size.** The usual worth for an empire of
  your size is a straight line fitted through the other empires' worth
  against their `empire_size`, or the middle of the three closest in size
  when fewer than four are known or your size is past 1.1 × the largest.
  Within 5% of that line is on pace. "About N techs" is the gap ÷ the middle
  base cost of the techs on offer in that area.
- **Fastest.** Research a month is the `*_research` total of each budget.
  "With your size penalty" divides it by the empire's own tech cost
  multiplier (see "Research cost for your empire"); "to make up for size" is
  your research × your multiplier.

With **Your intel only**, an empire counts only once you have met it, its
size only from intel 70 (the government level 3 threshold) and its research
only from intel 90 (economy level 3). The game never shows what another
empire's techs are worth (only how many it has in each area and a
"Relative Technological Power" word), so worth isn't compared there.

## War chest (game files and save)

The Military page's war chest sets what you make today against a war:

- **Logistics.** Warships pay trade a month by where they are: each hull's
  `common/ship_sizes` `resources.logistics.trade` (corvette 1, cruiser 4 in
  4.6.2) × `LOGISTIC_FLEET_UPKEEP_*_MULT` (none docked at your upgraded
  starbases, half in your space, full rate elsewhere, double in enemy
  space). Today's figure is the save's own `budget.current_month.expenses.ships.trade`;
  the at-war figure puts every warfleet in enemy space, scaled the way
  today's figure is. Checked on the 2303 campaign: 24 now, 208 at war.
- **Losses.** Rebuilding every warship costs each design's sections
  (`common/section_templates`) and every component on it
  (`growth_stages[n].section[].component[].template` and
  `required_component`, priced from `common/component_templates`) at their
  `resources.cost`. Hulls have no cost of their own. A cost block's `mult`
  (bio parts use `@alloy_to_food_cost_ratio`) and `trigger` count; the
  only triggers are `is_design_space_fauna` and `country_uses_bio_ships`,
  which is yes when a design uses a hull with `ship_category = bio_ship`.
  The empire's `ship_cost_mult` and `ship_<size>_cost_mult` apply; a
  shipyard's own discount doesn't. Each design is priced on its own: two
  designs can share a name and carry different parts. Checked by hand on
  the 2303 campaign's 41 warships: 34,829 alloys and 90.4 rare crystals.
  The save's ship records list only weapons, so they aren't used.
- **Claims.** A claim next to your border costs `CLAIM_COST_BASE` +
  `CLAIM_COST_DISTANCE` (50 + 25), plus `CLAIM_COST_STARBASE` for an
  upgraded starbase, `CLAIM_COST_COLONY` per colony and
  `CLAIM_COST_DISTANCE` per further jump, × (1 + every
  `country_claim_influence_cost_mult` the empire has), capped at
  `CLAIM_COST_MAX`. An attacker pays (1 + `CLAIM_COST_MULT_OFFENSIVE_WAR`)
  times that. The 2303 campaign's Fanatic Militarist (−20%), Nationalistic
  Zeal (−15%) and Interstellar Campaigns (−10%) give 41.25.
- **Running out.** What a shortage does comes from
  `common/static_modifiers` (`trade_deficit`: pops work 25% less, empire
  size × 2) and the staged `common/situations` deficits (energy: ships
  20% to 80% weaker and slower; alloys: from the second stage a third less
  armor and fire rate; consumer goods: research jobs a third to three
  quarters less).

Ethics' `triggered_country_modifier` blocks gated on `is_nomadic = no`
count too: Fanatic Militarist's claim discount, Xenophobe's starbase
influence discount. `country.<id>.is_nomadic=yes` marks a nomad (it is left out
for everybody else). Where only another empire's techs are at hand, they tell
too: every settled empire starts with `tech_starbase_1` and every nomadic
one with `tech_waystation_1` (their `starting_potential`), and a nomadic
empire that settles is given the starbase tech
(`common/scripted_effects/nomads_effects.txt`). The country `type` doesn't
tell: playable nomads are `default`, and `nomad` is the wandering traders.

## Empire modifiers (game files and save)

Many numbers apply the empire's own bonuses, summed the way the game adds
them (each source's numeric `modifier` fields add together):

- researched techs (`tech_status`), × the level for repeatables
  (`common/technology`, `modifier`);
- traditions and ascension perks (`common/traditions`, `common/ascension_perks`);
- civics and origin, ethics and authority (`modifier` / `country_modifier`);
- policies (`common/policies`, the chosen `option`'s `modifier`) and edicts;
- modifiers on the empire (`country.<id>.timed_modifier.items[].modifier`,
  looked up in `common/static_modifiers`), × their `multiplier` when they have
  one;
- its situations: `modifier` and `triggered_modifier` of the situation, its
  stage and its approach (`common/situations`);
- the tenets of the ideology it adopted, at their tier
  (`triggered_country_modifier` in `common/ideologies/tenets`);
- the menace perks of every crisis level it reached (`common/menace_perks`); of a
  perk's `swap_type`s the first whose `trigger` holds;
- a tech whose `technology_swap` holds for the empire counts with the swap's
  modifiers instead of its own, unless it has `inherit_effects = yes`;
- the council (`council_positions.council_positions`, entries whose `country`
  is the player): each seat's `modifier` × its leader's skill (`level` +
  `bonus_skill_level`), and the `councilor_modifier` of every trait of each
  seated leader and of the ruler (`country.<id>.ruler`), who sits on the council.

`triggered_*modifier` blocks count only when their `potential` holds for the
empire (conditions on a leader's `owner` are read as the empire). Planet, pop
and species triggered blocks are left to the planet they belong to. Other
empires get the same sum from their techs, traditions, perks, civics, ethics
and authority (their policies, edicts and council are not read).

## Habitability (game files and save)

A species' habitability on a planet is the planet class's base value for its
climate preference (`common/species_classes` / `planet_classes`), plus
`pop_environment_tolerance` from the empire, plus the species traits'
`pc_<class>_habitability` and tolerance, plus each trait's
`triggered_planet_growth_habitability_modifier` whose condition holds there
(`is_planet_class`, `has_climate`, `has_modifier`), plus the planet's own
modifiers and deposits. It is clamped between `HABITABILITY_FLOOR` plus any
`habitability_floor_add` and 1 plus any `habitability_ceil_add`. Checked on
the 2303.02.14 save: 52 of 55 recorded pop group values match
(`pop_groups.<id>.habitability`); the 3 that differ are pops on worlds
conquered days earlier, which the game had not updated yet. Each autosave
before it matched 13 of 13.

## Megastructure value (game files, not the save)

Each stage's build cost, build time, upkeep and output come from
`common/megastructures`. Where each one may go follows the placement
conditions in its file (a black hole with no habitable planet for the Matter
Decompressor, a neutron star or pulsar for the Quantum Catapult, a star with
a deposit for the Dyson Swarm, and so on); the code cites the file for each.
Dyson Swarm and Arc Furnace multiply the deposits of the body or system they
are built at, so their output is worked out from that place's own deposits
(`common/deposits`); the game books it under mining deposits, not under
megastructures, in `budget.current_month`. Arc Furnace processes come from
`common/megastructure_overclock_types` (from stage III one of them makes
alloys).

Build time, cost and upkeep apply the empire's
`megastructure_build_speed_mult` (time ÷ (1 + bonus)), `megastructures_cost_mult`
(and `megastructures_unity_cost_mult` for unity) and `megastructures_upkeep_mult`.
Upkeep checked on the 2303.02.14 save: the eight megastructures' upkeep sums to
exactly the budget's Megastructures line (50 alloys, 140 energy).

"Worth" is output minus upkeep, valued in trade, the market's currency
(`MARKET_RESOURCE = "trade"` in `common/defines`). One unit's price is its
base price (`common/strategic_resources`: `market_price` / `market_amount`) ×
(1 + today's change / 100). The change is the galactic market's
(`market.fluctuations`) when it is founded and you have access, else your
internal market's (`market.internal_market_fluctuations`); before trade fees.
"Pays back" is the build cost at those prices divided by worth. Effects that
are not resources (research speed, naval capacity, fleet speed) are named but
not priced.

Caps: some megastructures may only be built a set number of times. The game's
check is `counter <= limit`, where the limit is a script value that adds
`<name>_limit_add` modifiers from civics, origins and perks. At counter =
limit the game still lets one more start (its AI stops there), and the UI and
brief say so.

## market: today's prices

| Field | Meaning |
|---|---|
| `market.fluctuations` | One number per resource, in the order resources are defined in `common/strategic_resources` (27 in 4.6.2; the save does not name them). Percent change from the base price, bounded by `MARKET_MIN/MAX_FLUCTUATION_FROM_BASE_PRICE` (−80 to 400). |
| `market.galactic_market_resources` | Same order: 1 where the resource is traded on the galactic market. |
| `market.id`, `market.galactic_market_access` | Country ids, and at the same place 1 when that country can trade on the galactic market. |
| `market.internal_market_fluctuations` | Repeated `country = <id>` then `resources = { <resource> = <change> }`: each empire's internal market. |
| `market.enabled` | `yes` once the galactic market is founded. |
| `market.monthly_trades[]` | Everyone's monthly trades: `trade_data={ trade_type=market_buy resource="consumer_goods" country=1 }`, `amount`, and `price`, the price per unit it stops at (0 for any). **No budget line has them**: the game's top bar does. A purchase costs amount × price × (1 + fee), a sale brings amount × price × (1 − fee); the fee is `MARKET_TRADE_FEE_BASE` (0.3) + your `country_trade_fee`, at least `MARKET_TRADE_FEE_MIN` (0.05). Two saves of one campaign confirm it: buying 2,500 consumer goods a month against a balance of −2,306 to −2,469, the stock grew by 66 a month. |

## Who would fight a war (game files and save)

For a war declared on an empire, its side is: the target; its federation's
full members (`federation.members`); countries with a defensive pact with
it; countries guaranteeing it; its overlord when the agreement's
`joins_subject_wars` is defensive or all; and subjects whose
`joins_overlord_wars` is defensive or all. Calls chain: whoever joins brings
in its own partners (a save records this as `caller` pointing at a party that
was itself called in). Federation **associates** do not
join: in 4.6.2 an associate has only a non-aggression pact with the members
(the game's federation text), so neither side defends the other. Subjects
with Secret Fealty switch to the attacker. Truces block a declaration until
they end. Your own side is you plus subjects bound to join your wars.

The map's **blocs** come from the same sides: every empire is linked to the
empires that would defend it (and you to those bound to defend you), and
linked empires form one bloc. A bloc is led by its federation's president,
else its federation's strongest member, else the overlord with the most
subjects in it, else its strongest empire. With other empires set to your
intel only, blocs use only the ties your intel has uncovered, as the map's
Politics layer does: federations once their members are met and seen at
diplomacy intel 1, pacts, guarantees and subjects at diplomacy intel 2. War
check in the Empires view still lists everyone a declaration would bring in.

## Needs attention (game files and save)

The alerts follow the game's own thresholds:

- **Resources** (`common/alerts.txt`: shortage HIGH, low stockpile MEDIUM):
  a stock at 0 that is falling is critical; one that runs out within 6
  months is serious, within 24 months a warning. Slower drains are not shown.
  Storage caps are not in the save, so "stock full" is not checked.
- **War exhaustion** (`WAR_EXHAUSTION_HIGH_THRESHOLD` = 1.0): critical at
  100% on your side of a war you are in, a warning from 75%. Wars you are not
  in are not alerts.
- **Stability** (`LOW_PLANET_STABILITY` = 25 "used for alert",
  `BASE_PLANET_STABILITY` = 50): serious under 25, a warning under 50.
  **Crime** (`HIGH_PLANET_CRIME` = 50) is a warning from 50.
- **Housing** and **amenities** short, an **idle research area**, and naval or
  starbase capacity **over** the limit are warnings.
- **Jobs standing empty**: pops idle (civilian or unemployed) while paying
  jobs on the same colony stay open, when it is at least 5% of the colony's
  pops.
- Three or more colonies with the same problem become one line.
- **Faction approval** (`POP_FACTION_APPROVAL_VERY_LOW` = 0.2, `_LOW` = 0.4,
  and the `faction_approval_very_low` / `_low` static modifiers, −40% and
  −10% members' happiness): serious under 20%, a warning under 40%. A faction
  you suppress gets a note instead: suppressing is a choice, and it costs
  −50% approval by design.

## People (game files and save)

The People section adds up your pop groups (strata, species, ethics) and
reads rights and factions from the modules above. The rules come from the
game files:

- **Heading**: each group's pops drift toward the split
  `ethics_attraction[i] ÷ total_attraction` (`common/ethics/00_README.txt`,
  "Ethics recalculation"). The section sums it over your groups, weighted by
  size. A group shifts on average every 360 days
  (`POP_ETHOS_DIVERGENCE_INTERVAL` 18 days ÷ `POP_ETHOS_DIVERGENCE_RATE_MULT`
  0.05), moving 5 to 10% of the way (`POP_ETHOS_DIVERGENCE_SIZE_CHANGE_MIN`/`_MAX`; the
  step size is from reverse engineering of 4.5.2, with the same defines).
  Checked on a 4.6.2 autosave that had settled for two years: heading and
  "now" agree within 2 points for every ethic.
- **Your government's side**: an ethic's `category` (its axis) and
  `category_value` in `common/ethics`. Values below `ETHIC_NEUTRAL_CATEGORY`
  (3) are one side of the axis, above it the other. An ethic on the same side
  as one of your government's "holds it", the other side "opposes it".
  Governing ethics never change from drift: only embracing a faction (5000
  unity), an ideology or events shift them.
- **Worlds pulled away**: colonies where at least 10% of the heading is
  ethics your government opposes.
- **Suppress and promote**: the country modifiers `suppressed_<ethic>` and
  `promoted_<ethic>` (`common/static_modifiers`) carry
  `pop_ethic_<ethic>_attraction_mult` (−0.75 and +1 in 4.6.2).
- **Approval levels**: `POP_FACTION_APPROVAL_VERY_LOW` 0.2, `_LOW` 0.4,
  `_HIGH` 0.6, `_VERY_HIGH` 0.8; the effect on members is the
  `faction_approval_<level>` static modifier's `pop_happiness`. The save leaves `faction_approval` out at 0%: 26 factions had none in
  two saves 12 years apart. A faction without one that the game files put higher
  has just formed. A value
  exactly on a line belongs to the level above it: 511 of 512 groups'
  `approval_modifier` in a 4.6.2 save follow that rule. Percentages are
  rounded so they never cross a line (59.999% shows as 59%).
- **Factions able to form**: a type needs
  `POP_FACTION_MIN_POTENTIAL_MEMBERS` (500) pops wanting it and
  `POP_FACTION_MIN_POTENTIAL_MEMBERS_FRACTION` (3%) of
  `total_potential_members`, whichever is more. New factions form at most
  every `POP_FACTION_CREATION_COOLDOWN` (180) days.
- **Not in the save**: what makes up a pop group's attraction (the game's
  tooltip shows it).

### Faction approval and what to fix

The save has each faction's approval but not why. People rebuilds it from the
game files and checks the sum against the save:

- **Approval** = `POP_FACTION_APPROVAL_BASE` (0.5) + the points of every
  demand that applies + the `faction_approval` of modifiers, kept between 0
  and 1. Demands are in `common/pop_faction_types` (most of them in
  `common/inline_scripts/pop_faction_types/demands/<type>.txt` and
  `global.txt`): a demand counts when its `potential` holds, giving
  `fulfilled_effect` when its `trigger` holds and `unfulfilled_effect` when
  not, both ÷ 100. Effects of ±0.001 are placeholders and count as 0.
  Modifiers: the faction's own `timed_modifier`, and `faction_approval` from
  the empire's modifiers, authority, civics, origin, perks, traditions,
  edicts, policies, ethics and running council agenda.
- **Triggers** are evaluated on what the save holds: the ruler and
  councilors (their `ethic`, `species` and class), your policies, rights,
  flags, edicts, traditions and perks, your relations (`relations_manager`,
  including primitives and fallen empires), wars, subjects and naval use.
  A trigger that needs something the save lacks stays undecided.
- **Undecided demands**: every way they could go is tried (up to 8 open
  demands). A demand is shown as met or not met ("inferred") only when every
  way that adds up to the saved approval (within 0.6 points) agrees; the
  rest are listed as couldn't check, with the points left over. On a 4.6.2
  save all four factions add up; one has three such demands worth +10
  together.
- **Fixes**: each unmet demand that a player choice can change, with the
  approval it adds (the faction's level and members' happiness before and
  after) and the faction unity it adds (`pop_factions` unity in the budget
  ÷ Σ `support_power` × approval, × that faction's share). Council fixes name
  a leader from your leaders or the pool for a seat of their class
  (`common/governments/councilors`, `leader_class`), in an empty seat or in
  place of a councilor whose ethic someone else on the council still holds.
- **Levers**: every source in the game files with
  `pop_ethic_<ethic>_attraction(_mult)` or `pop_government_ethic_attraction`
  for your government's ethics: colony types (`common/colony_types`, the
  capital +100%), edicts and campaigns (`common/edicts`, with their
  `prerequisites` techs), council agendas (`common/council_agendas`, their
  `finish_modifier`), ascension perks, policies, traditions, civics,
  authorities, buildings, governors (+0.5 on their world) and councilors
  (+1 each, `count_councilors_with_ethic`), plus promoting or ending the
  suppression of a faction (`promoted_<ethic>` / `suppressed_<ethic>`,
  1000 unity to promote). Each is marked in use, open, not yet (with what it
  needs) or not open to your empire, from its `potential` and `allow`.

## Science (game files and save)

What the Map's Science layer reads. Checked on ten saves of one campaign (4.6.1 and 4.6.2), one 4.5.4 save and the test fixtures.

### archaeological_sites.sites.&lt;id&gt;

| Field | Meaning |
|---|---|
| `type` | the kind of dig (`common/archaeological_site_types`) |
| `location` | `{ type=2 id=<planet> }` |
| `index` | stages finished. The dig is over when it equals the number of stages of its type; the entry stays |
| `clues` | clues found in the stage being dug |
| `difficulty` | of the stage being dug; always the one the type gives it |
| `days_left` | until the next roll |
| `excavator_fleet` | the ship at it, 4294967295 for none |
| `last_excavator_country` | who dug last |
| `visible_to` | countries that can see it |
| `log` | every roll: `clues` (found), `total` (so far), `roll`, `bonus`, `difficulty`, `date` |

**The dig rule**, the same on all 158 rolls logged in the saves: every 90 days, faster with
`ship_archaeological_site_excavation_speed_mult`, roll + bonus + clues so far - difficulty. 5 or less finds
nothing, 6 to 10 one clue, 11 to 13 two, 14 or more finishes the stage. The bonus is the scientist's level plus
every `ship_archaeological_site_clues_add`: their traits, the council's, technologies and traditions.

### Anomalies

- `planets.planet.<id>.anomaly`: the category (`common/anomalies`).
- `country.<id>.events.anomalies`: the bodies whose anomaly that country can study. Nobody else can.
- `planets.planet.<id>.surveyed_by`: who surveyed the body. Missing means nobody has, also when the rest of the
  system is surveyed; it goes with bit 4 of `binary_flags` on all 10,153 bodies of one save.

### astral_rifts.rifts.&lt;id&gt;

| Field | Meaning |
|---|---|
| `coordinate.origin` | its system |
| `status` | `waiting_for_explorer`, `in_progress`, `finished` |
| `type` | the story inside (`common/astral_rifts`), only once somebody has gone in |
| `explorer`, `leader`, `explorer_fleet` | who went in |
| `owner` | not kept up to date: 72 of 199 entries differ from the system's owner |
| `explorable_by` | every country with Rift Sphere that can see it, also those that don't own the system |

In all 62 rifts somebody had started, the explorer owned the system. Rifts roll like digs but need one point less
for the first clue (56 rolls: 4 or less nothing, 5 to 9 one, 10 to 13 two, 14 finishes the stage).

A study that leads to the technology is a situation: `situations.situations.<id>` with
`type="situation_a_rift_in_space"`, `country`, `target` (the rift), `progress` (to 100), `last_month_progress`
and `approach`.

### Projects and astral actions

- `country.<id>.events.special_project`: `special_project` (key in `common/special_projects`), `scope`,
  `coordinate`, `status`, `days_left` (only with a time limit). `coordinate` is `{ type=.. id=.. }`: type 1 is an
  object in space (`ambient_object.<id>.coordinate.origin` is its system), 2 a planet, 0 a ship, 5 a wreck (212
  projects in 12 saves). `status` is missing until it is started, then `in_progress`; a `completed` one can stay on
  the list for years. Whose ship is at it isn't recorded.
- `country.<id>.astral_actions_usage_states_array.<action>`: `unlockable`, `unlocked`, `usages` (-1 for no limit),
  `next_usable_date`. How often one was used is a country variable, named in the action's price.

### Scientists

- `leaders.<id>`: `level`, `experience` (towards the next level), `bonus_skill_level`, `traits`, `gender`,
  `location` (`{ type=ship id=... }` on a ship), `council_location`.
- **Age** is `age` plus the years since `date`. For most leaders `age` is 0 and `date` their birthday; others start
  with an age on the day they appear. Neither field changes (498 leaders found in more than one save).
- A level costs 100 x level + 150 x level x (level + 1) experience. A post gives 5 a month, a council seat 5
  more, an anomaly 50, a dig stage 75, a roll 10, 25 or 40 by what it finds, all times 1 + `species_leader_exp_gain`
  + `scientist_exp_gain`.
- From 80 years (plus `leader_lifespan_add`, times 1 + `leader_lifespan_mult`) a leader can die every month: 0.2
  points for each year above it, up to 1.2 times that age, and 2 more for each year past that
  (`common/leader_classes/00_README.txt`).
- An empty science ship is a fleet with `ship_class=shipclass_science_ship` whose ship no leader is on.
- `relations_manager.relation.forced_open_borders`: a truce keeps the borders open until that date.

### What comes from where

Names, pictures, difficulties, prices, levels and what each trait does come from the player's own game files. What a
find *pays* is decided by events, which the app never reads: `crates/map/data/science` holds that, written in our own
words from the 4.6.2 files, with the events each entry was traced from.
