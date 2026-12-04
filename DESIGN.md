# DESIGN.md — EINUNDZWANZIG Portal

Read this before writing UI. Every value here is what ships in `resources/css/theme.css`, `resources/css/plates.css`,
`resources/css/portal.css`, `resources/js/design/plates.ts` and `resources/js/components/plate.tsx`. If this file and
the code disagree, the code is the truth and this file has a bug — fix it in the same change.

Stack: Inertia v3 + React + TypeScript, Tailwind v4, Flux React. Flux themes itself from the Tailwind `zinc` ramp and
`--font-sans`; overriding those in `@theme` themes every Flux component.

---

## 1. Visual Theme & Atmosphere

A community directory for Bitcoin meetups, courses and self-hosted services: calm, exact, a little warm.

- **The chrome is quiet.** Neutral zinc surfaces, hairline borders, one orange accent (`#f7931a`, the Bitcoin orange).
- **Colour lives in twenty landscape gradients ("plates")** — dusk skies, dunes, kelp, moss. Each content domain owns
  one. They appear as colour fields: a panel beside a page title, a cover strip on a card, a swatch before a label, a
  fallback under a missing image.
- **Text never sits on a gradient.** Text sits on solid surfaces; the gradient sits next to it.
- **One typeface, Inconsolata**, everywhere — headlines, body, forms, numbers.
- **No frames, no rims, no textures around things.** A coloured gradient field replaces every decorative border.

## 2. Color Palette & Roles

### Neutral ramp (`@theme`, cool zinc)

| Token | Hex | Token | Hex |
|---|---|---|---|
| zinc-50 | `#f5f6f8` | zinc-500 | `#666e7e` |
| zinc-100 | `#ebedf1` | zinc-600 | `#4d5464` |
| zinc-200 | `#d8dce3` | zinc-700 | `#3a404d` |
| zinc-300 | `#b9c0cb` | zinc-800 | `#262b35` |
| zinc-400 | `#8c94a3` | zinc-900 | `#191d25` |
| | | zinc-950 | `#0f1218` |

### Semantic roles — always use these, never a raw zinc step in a component

| Role | Light | Dark | Use |
|---|---|---|---|
| `surface` | zinc-50 | zinc-900 | page background |
| `surface-raised` | white | zinc-800 | cards, bands, panels |
| `surface-sunken` | zinc-100 | zinc-950 | code, date chips, wells |
| `sidebar` | white | zinc-950 | app sidebar and mobile header (`bg-(--color-sidebar)`) |
| `ink` | zinc-950 | zinc-50 | primary text |
| `ink-muted` | zinc-600 | zinc-300 | secondary text, meta |
| `line` | zinc-200 | zinc-700 | hairline borders, dividers |
| `line-strong` | zinc-500 | zinc-400 | hover border, UI edges that must reach 3:1 |
| `line-control` | zinc-500 | zinc-300 | form-control borders |
| `accent` | `#f7931a` | `#f7931a` | primary button fill, selection |
| `accent-content` | `#a14a00` | `#f7931a` | accent as text/link/focus ring |
| `accent-foreground` | zinc-950 | zinc-950 | text on `accent` |
| `accent-soft` | `#fdf0de` | `#33220d` | emphasis badge fill (`accent-content` text, 5.35 / 6.65:1) |
| `success` / `-soft` | `#1e7a3c` / `#e3f4e8` | `#5ccb85` / `#12301e` | status only |
| `warn` / `-soft` | `#8f5b00` / `#fbf0d9` | `#f2c14e` / `#33270a` | status only |
| `danger` / `-soft` | `#c0281c` / `#fce7e4` | `#ff8a7a` / `#3a1512` | status only |
| `success-ink` · `warn-ink` · `danger-ink` | `#16592c` · `#6e4600` · `#931f16` | = base colour | badge text, callout heading (≥7:1 on `-soft`) |
| `accent-ink` · `neutral-ink` | `#823c00` · zinc-700 | `#f9a03c` · `ink-muted` | accent / neutral badge text (≥7:1) |

**Badge text and callout headings are AAA.** They use the `--color-*-ink` tokens, checked by `npm run contrast` with a
7:1 target (`aaa` rows in `check-contrast.mjs`); the base status colours stay for edges and icons (≥3:1). Outline
button borders use `line-control` (≥4.7:1 light, ≥7.7:1 dark), never Flux's zinc-200.

**Status colours come only from these roles.** Never a Flux `color="green|blue|red|amber…"` badge, a callout
`color=`, or a Tailwind hue (`text-red-700`, `bg-amber-500/10`) in a page: use `StatusBadge` and the portal `Callout`
(§4). The Flux danger *button* stays on its themed `red-500`/`red-600` fill (white 4.65 / 4.77:1), the one Tailwind
hue the theme redefines for Flux.

Light and dark ship together; every screen is checked in both (`.dark` on `<html>`, Flux appearance switch).

### The twenty plates and who owns them

Stops in `plates.css` (`--plate-<name>`), mapping in `plates.ts`. Render through `<Plate domain="…">`,
`<ColourPanel domain="…">` or `plateClass[plates[domain].plate]` — never hard-code a gradient in a page.

| Domain | Plate | Stops (0 → 100 %) | Where it renders today |
|---|---|---|---|
| hero | kyoto-dusk | `#0a1633 #1e3d6e #8294a8 #ebae7e #e66c27` | Welcome hero (`.hero-dusk`, first stop held) |
| meetups | autumn-ridge | `#24160f #5d2e1c #a45631 #d38d5c #eac08c` | meetup list band, meetup identity band, nav |
| meetupEvents | persimmon-haze | `#c4ccd3 #d3beb8 #e0a68f #e28058 #d45530` | event-card covers, calendar leaves, event page band |
| map | harbor-dawn | `#0f1a30 #263953 #62687c #b28887 #d9ab9e` | map band, map frame while tiles load, nav |
| cities | fuji-morning | `#f4eae2 #ecc8b8 #c0b7be #7989a7 #3e5079` | cities band, nav |
| courses | yuzu-grove | `#f3efd2 #e9dea1 #cfc770 #99a454 #5b6e3b` | course list band, course band, avatar fallback, nav |
| courseEvents | low-tide | `#c8d5c7 #86b1ac #3e767e #173c4a #0a1a24` | course event cards, date-chip swatches |
| lecturers | moss-light | `#dfe3d3 #a6b79c #5d765d #223225 #090d0a` | lecturer band, portrait fallback, nav |
| services | tottori-dunes | `#1a2b4a #476285 #b2b4af #cca371 #a9733f` | services band, service page band, nav |
| dashboard | aurora-field | `#8aaedb #9bc79f #487f48 #0f271a #050807` | dashboard, nav |
| settings | kelp-forest | `#08130f #15332f #51664d #a5a36e #e3d7a4` | settings layout |
| identity | lantern-dusk | `#28344f #65637a #c1ac9a #bda6a3 #8e939e` | swatch on every Nostr (NIP-52) block |
| auth | indigo-hour | `#23284f #403d6e #826897 #dba29e #f4c99e` | auth shell |
| docs | cedar-smoke | `#1e1a17 #3a312a #685b50 #a09487 #cfc6ba` | API docs band, note-box swatches, nav |
| assistant | snow-country | `#d6dadf #c7cdd4 #9ba2ac #59606b #252a32` | KI-Assistent band, 6px strip atop each screenshot, connector swatch, nav |
| editorial | plum-ember | `#2a0e16 #8f302b #bb866c #8cbbc4 #d8d3dc` | Kaninchenbau band and the field behind the embed, "Redaktion" nav swatch (tag moderation) |
| board | sage-horizon | `#0e1a31 #2b4872 #7c9fc4 #9dbb87 #6f9658` | board area: webhook approvals band (`Admin/Webhooks`), "Vorstand" nav swatch; kept out of the service-type key |
| empty | moon-haze | `#3a404e #a19d98 #e2d8c7 #747883 #232836` | every empty state tile |
| clientError | red-horizon | `#0c0b0c #7a2621 #d7585e #eeb0bd #c2c6cd` | 4xx error page field |
| serverError | shrine-gate | `#10121e #2d1827 #7c2d32 #c57b71 #e2d3ce` | 5xx error page field |

Every plate is taken; a new domain gets a new one. Two domains never share a plate.

**The one second use: service types.** `serviceTypePlate` (`lib/service-types.ts`) gives each of the ten
self-hosted-service types a 12px plate chip, picked as the nearest plate to the old enum's hue (amber → persimmon-haze,
green → aurora-field, cyan → low-tide, violet → indigo-hour, blue → fuji-morning, rose → shrine-gate, pink →
red-horizon, fuchsia → plum-ember, orange → autumn-ridge, zinc → snow-country). Twenty plates cannot give ten more
categories colours of their own, so these chips repeat domain plates; that is acceptable only because the chip always
stands beside its label and never alone (1.4.1).

## 3. Typography Rules

**One family: Inconsolata**, self-hosted through the Vite build (`@fontsource/inconsolata`, weights 400/500/600/700,
imported at the top of `app.css`; served from `/build/assets`). No font CDN: no visitor IP goes to a third party, as
OLD self-hosts its fonts too. Stack
`'Inconsolata', ui-monospace, 'SFMono-Regular', Menlo, Consolas, monospace` for `--font-sans`, `--font-mono` and
`--font-display` alike. Never load a second family. `font-mono` and `font-display` exist only as aliases.

| Step | Size / line height | Use |
|---|---|---|
| `text-xs` | 13 / 20 | legal, attribution — avoid for content |
| `text-sm` | 15 / 24 | meta, table cells, labels, buttons |
| `text-base` | 16 / 26 | body, prose |
| `text-lg` | 18 / 28 | lead text, panel titles, card titles |
| `text-xl`–`text-2xl` | 20, 24 | section titles (`text-2xl font-bold`) |
| `text-3xl`–`text-5xl` | 30, 36, 48 | page titles (`text-3xl sm:text-4xl lg:text-5xl`, `leading-display`), Welcome claim up to 48 |
| code blocks | 14 / 22 (`text-[0.875rem] leading-[1.375rem]`) | `<pre>` samples in the docs; inline code in prose is 0.95em |

The two small steps are 1 px above Tailwind's default because Inconsolata at 12/14 reads a size smaller than a
proportional face.

- **Weights for hierarchy:** 400 body, 500/600 labels and emphasis, 700 headings. Inconsolata is light at 400, so
  headings need 700 to separate.
- **Line height:** body `--leading-body` 1.625 (a mono needs more than a grotesque); headings `--leading-display` 1.15.
- **Tracking:** headings ≥ `text-2xl` use `tracking-display` (−0.02em). Never negative tracking on small text, never
  `tracking-wide`/uppercase-tracked labels.
- **Wrapping:** `h1–h4` balance, `p/li/dd` pretty (global in `app.css`). Long identifiers (`naddr…`, URLs) get
  `wrap-anywhere`.
- **Zero:** `font-feature-settings: 'zero' 0` globally — plain zero in prose and dates.
- **Line length:** prose in `max-w-[72ch]` on detail pages (course, meetup, service), `max-w-prose` (~65ch) elsewhere.

## 4. Component Stylings

All in `resources/js/components/`. Prefer these over new markup.

- **`PlateHeader`** (`plate.tsx`) — page title band for list pages, forms (create/edit: the entity's domain, e.g.
  `meetupEvents` on a meetup date form) and the tag moderation (`editorial`). Props `domain, title, description, actions`.
  Solid `surface-raised` card (`bandFrame`) with the `ColourPanel` on the right from `md` (on top below `md`); h1
  `text-3xl sm:text-4xl lg:text-5xl font-bold tracking-display`. List pages pass a `BandLead` as the description:
  the paginator total (it follows the search) plus one line on what the list is — the band never holds a bare h1.
- **`bandFrame` + `ColourPanel`** (`plate.tsx`) — the building blocks of every title band: `rounded-plate`, `border-line`,
  `md:min-h-36`, two columns `minmax(0,1fr) | minmax(12rem,40%)`. The panel is `plate-across plate-feather`: the
  gradient fades into the card (to the left on desktop, upward on mobile). Text always lives in the solid column.
- **`IdentityBand`** — `bandFrame` + panel + avatar + title for detail pages (meetup, course).
- **`EntityAvatar`** — always a domain `Plate` with the "21" mark; the image (if any) covers it and removes itself on
  error. A missing or broken image shows the gradient, never a grey box. The mark scales with the tile (`20cqi`,
  14 px minimum); a missing lecturer portrait is the 96px moss-light tile, never a silhouette.
- **`EventCard` + `eventGrid`** — a date card: `plate-live` cover strip (h-16), a `CalendarLeaf` overlapping it, title,
  body, footer actions. `eventGrid` is `repeat(auto-fill, minmax(min(100%,17rem),1fr))`: a lone card keeps a card's width
  instead of stretching across the page, and a short last row leaves its gap at the end, not inside a fixed column.
- **`CalendarLeaf`** — decorative tear-off leaf (weekday, day, month) with a 2 px plate strip; `aria-hidden`, the date is
  always also in text.
- **`DateChip`** — `surface-sunken` chip, mono semibold, with a 24 px plate swatch; hover shifts the fill to `line`.
- **`EmptyState`** — centred solid card, 112px moon-haze tile with a whole centred disc (a cropped one read as a
  broken avatar), message, and the next step (`ResetSearch` on an empty search). Inside a `Panel` use `compact`: a
  sunken row with a 40px tile, the line and a next-step link — never a card in a card. See §8.
- **Form panels** (`flux-gaps/fieldset.tsx`) — a form is a `PlateHeader form` (h1 `text-3xl sm:text-4xl`, plus a
  one-line description through `t()`) followed by raised panels: `<Fieldset panel>` with `<Legend level={2}>` (the
  24px section h2). Fields sit in `formGrid` (two columns from `lg`; a lone last field spans the row). A group with no
  editable control ("Systeminformationen") is a `FormPanel` (`section` + h2), not a fieldset. Switches in a field grid
  use `align="start"` so the switch sits before its label. One required marker: a plain `*` (`requiredMark`). One
  action bar: hairline on top, "Abbrechen" left, the primary action right.
- **`StatusBadge`** (`status-badge.tsx`) — a Flux badge on the roles: `tone` success / warn / danger for states,
  neutral for a plain tag, accent for the one emphasis a list may carry (the meetup's creator). A *category* (new
  meetup, new date on the dashboard) is a neutral badge with the domain's `PlateSwatch` as its icon.
- **`Callout`** (`portal/callout.tsx`) — import this, not Flux's: `variant` success / warning / danger map to
  `.callout-success` / `.callout-warn` / `.callout-danger` (portal.css): ink body text on the `-soft` fill, heading,
  edge and icon in the status colour. `secondary` and the default stay on the themed zinc ramp.
- **`PlateSwatch`** (`plate.tsx`) — a 16px plate chip before a heading. It replaces every coloured left border: note
  boxes in the docs, the connector box on KI-Assistent, the Nostr blocks (identity).
- **`detailGrid` + `detailAside`** (`section.tsx`) — the detail-page split and its side column, sticky from `lg`
  (`lg:sticky lg:top-8`).
- **Map** (`leaflet-map.tsx`) — two or more markers cluster (leaflet.markercluster, core CSS only) into a 44px accent
  disc with the count in ink (8.16:1), ringed in `surface-raised`; `fit` frames the markers; `MapZoomHint` says
  "Zoom = STRG+Scroll" on a fine pointer and "Mit zwei Fingern zoomen und verschieben" on a coarse one.
- **`Section` / `Panel`** — section: h2 `text-2xl font-bold tracking-display` with optional actions; panel: solid card
  `p-6 gap-4`, h3 `text-lg font-bold`.
- **Buttons** — Flux `Button`. One `variant="primary"` (accent fill, zinc-950 text, 8.16:1) per view region; the rest
  `filled`/`outline`/`ghost`. On the event page that one is "Ich komme", always primary; its state is `aria-pressed`.
- **Guest "Anmelden" in table rows** — kept per row for parity with the old index views, but quiet: `ink-muted`,
  hairline underline, accent only on hover, 44px tall.
- **Links in text** — `text-ink underline underline-offset-4`, hover decoration `accent-content`.
- **Nav swatches** — `size-5 rounded-md` plate before each sidebar item, domain-coloured.

## 5. Layout Principles

- **Spacing:** `--spacing` 0.25rem → 4/8 grid. Use steps 1 2 3 4 6 8 12 16 24 (4…96 px). Card padding `p-6`
  (`sm:p-8` for bands), section gaps `gap-8`–`gap-12`.
- **Radius:** `--radius-plate` 1rem for cards/bands/plates; controls `rounded-md`/`rounded-lg`; nested radius = outer
  minus padding.
- **App shell:** 18rem sidebar painted full height by `.app-canvas` (the sidebar colour does not end at the viewport).
  Content width from `PublicPage`: `width="list"` (default) caps at `max-w-7xl` (1280 px), `width="wide"` runs the
  full width of Main (map).
- **Event page:** the source order is the reading order — band (h1 = meetup name, the date as its lead line, said
  once), when and where (the card adds the zone's UTC offset, not the start time again), then the side column
  (Teilnahme/RSVP, meetup panel, map), then description, Nostr block and attendees. Below `lg` that is one stack; from
  `lg` the side column is placed with grid placement (`lg:col-start-2 lg:row-start-1 lg:row-span-4`, sticky), never
  `order` or `display: contents`, so Tab order follows the screen. Side cards use the main cards' padding
  (`p-6 sm:p-8`) while stacked and `p-6` in the narrow column from `lg`.
- **Detail pages:** upcoming dates first, as a full-width row (`eventGrid`). Below, `detailGrid`
  (`lg:grid-cols-[minmax(0,1fr)_20rem]`, `2xl:` 22rem, `items-start`): prose at 72ch and the location in the main column,
  a sticky `detailAside` beside it with the real facts — next date, contact and links, lecturer, Teilnahme on an event.
  The aside stays in view while the prose scrolls, so it never "ends early" beside a long column.
- **Layouts adapt to item count:** auto-fit grids, not fixed `grid-cols-3`. One item fills its row.
- **List pages:** band (title + `BandLead` with the total) → toolbar (filters left, search right) → table/cards →
  pagination.
- **Embeds** (Kaninchenbau): a transparent iframe on the domain plate with a message card behind it, plus a source
  link below — a blocked or slow embed shows colour and a way out, never a white box.

## 6. Depth & Elevation

- Two levels only: flat (`border-line`) and raised (`shadow-plate`).
- `--shadow-plate` light `0 1px 2px rgb(15 18 24/.08), 0 8px 24px -8px rgb(15 18 24/.18)`; dark uses black at .4/.6.
- In dark mode depth comes mostly from surface steps (900 → 800) and hairlines.
- Hover on a card: border `line` → `line-strong`, plus `shadow-plate`. No scale-ups on cards.

## 7. Do's and Don'ts

**Do**
- Put the gradient beside the text: `bandFrame` + `ColourPanel`, a cover strip, a swatch.
- Give every domain its own plate from `plates.ts`.
- Use semantic tokens (`bg-surface-raised`, `text-ink-muted`), never raw zinc in pages.
- Show a gradient under every image slot, so a missing image still reads as designed.
- Check both modes and 320 px.

**Don't**
- **No text on a gradient.** Measured: white fails 4.5:1 on all 20 plates; `ink` fails on 19 (persimmon-haze is the
  only pass, at 4.59:1). The one exception is the Welcome hero, where `.hero-dusk` holds the first stop (`#0a1633`) as a
  solid sky behind the claim (white 17.87:1, zinc-300 9.75:1).
- **No texture frames or rims.** No `p-2`/`p-3` plate around a card or screenshot, no textured border. `plate-<name>`
  is colour only; the `tx-*` texture utilities are a library kept for the showcase. If ever used, only as a large quiet
  fill behind a solid card — when in doubt, leave it out.
- No second typeface, no `font-sans` switches, no uppercase tracked labels.
- No glows, coloured shadows, gradient text.
- No fixed multi-column grids that leave empty columns with few items.
- No coloured left border (`border-l-4`) on callouts or boxes: a `PlateSwatch` beside the title carries the colour.

## 8. Empty states and missing media

- **Empty list or no results:** `<EmptyState>` — centred card, moon-haze tile, a short bold line ("Keine Kurse
  gefunden"), one sentence saying what happens next or what was searched ("Für „x" gibt es keinen Treffer."), and the
  next step (`ResetSearch` after a search).
  Never an empty table, never a bare white area.
- **Section with no data on a detail page:** keep the section and its heading, show an `EmptyState` inside (e.g.
  "Keine bevorstehenden Termine").
- **Empty table cell:** a muted phrase ("Kein Termin geplant"), not a blank.
- **Compact empty state:** inside a panel (dashboard), `EmptyState compact` with a next-step link through `t()`
  ("Meetups finden").
- **Missing image:** `EntityAvatar` / portrait renders the domain plate underneath; `onError` removes the broken `img`.
- **Image slots** (KI-Assistent screenshots): the domain plate fills the slot while the lazy image loads; the slot
  keeps its aspect ratio, and a failed image removes itself, so no broken glyph or alt text sits on the plate.
- **Map before tiles load:** the map frame is the harbor-dawn plate.
- **Error pages:** a message that only repeats the title gives way to a line on what to do next (404, 419, 429, 5xx).

## 9. Contrast and accessibility targets

- Text ≥ 4.5:1 (aim 7:1 for body), UI edges and focus ≥ 3:1 (WCAG 2.2 AA). Shipped: `ink` on `surface` 17.34 / 15.61,
  `ink-muted` on `surface` 7.02 / 9.22 (light / dark).
- `npm run contrast` (`resources/css/check-contrast.mjs`) must pass; add a pair there for every new fg/bg combination.
- Focus: `2px solid accent-content`, offset 2 px, on every interactive element (global `:focus-visible`).
- Targets ≥ 24 px (Leaflet's inactive marker is 24 px; dense areas cluster into 44 px discs), ≥ 40 px for icon
  buttons and pagination, 44 px for icon links below `sm`.
- Colour never carries meaning alone: dates are always text, the calendar leaf is decorative.

## 10. Motion

- Tokens: `--duration-quick` 150ms (colour changes), `--duration-base` 250ms (plate shift, card border/shadow), easing
  `--ease-out-quart` `cubic-bezier(0.25,1,0.5,1)`.
- `plate-live` is the one signature motion: the gradient drifts (`background-position` 0 → 100 %) on hover/focus of
  its card or link.
- `prefers-reduced-motion: reduce` turns plate transitions off (`plates.css`); use `motion-reduce:transition-none` on
  anything else that moves.
- No looping animation, no entrance choreography.

## 11. Responsive Behavior

- Mobile first; breakpoints `sm` 40rem, `md` 48rem, `lg` 64rem, `2xl` 96rem.
- Below `md` the `ColourPanel` sits on top of the band (h-20/24) and feathers upward; from `md` it's the right column.
- Below `lg` the side column stacks after the main column; the sidebar goes off-canvas and the mobile header shows
  the toggle, the 21 mark and the section name.
- Welcome below `lg`: the dusk band holds only the claim, so the actions start right after it; the two reach/map cards
  on the dusk appear from `lg`.
- Tables use `.table-stack`: rows become cards below 48rem; a cell whose value is a bare number gets `data-label`
  (population), which shows its column name above it. No horizontal scroll at 320 px.

## 12. Agent Prompt Guide

When building a page here:
1. Pick the domain from `plates.ts`; never invent a gradient.
2. Title → `PlateHeader` (list) or `IdentityBand` (detail).
3. Content on `surface-raised` cards; side column for contact/links on detail pages.
4. Every list and every optional section has an `EmptyState`; every image slot has a plate underneath.
5. Inconsolata only, sizes from §3, tokens from §2.
6. Run `npm run types:check`, `npm run check`, `npm run contrast`, `npm run build:ssr`; look at 320/1280 in light and dark.
