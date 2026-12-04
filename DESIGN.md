# DESIGN.md — EINUNDZWANZIG Portal

Read this before writing UI. Every value here is what ships in `resources/css/theme.css`, `resources/css/portal.css`,
`resources/js/design/domains.ts` and `resources/js/components/page-header.tsx`. If this file and
the code disagree, the code is the truth and this file has a bug — fix it in the same change.

Stack: Inertia v3 + React + TypeScript, Tailwind v4, Flux React. Flux themes itself from the Tailwind `zinc` ramp and
`--font-sans`; overriding those in `@theme` themes every Flux component.

---

## 1. Visual Theme & Atmosphere

A community directory for Bitcoin meetups, courses and self-hosted services: calm, exact, clean — after
https://einundzwanzig.space/ (owner, 2026-12-04: "cleaner look wie bei https://einundzwanzig.space/ selbst").

- **The chrome is quiet.** Neutral grey surfaces (white and `#f2f2f2` in light), hairline borders, near-black ink.
- **One colour: Bitcoin orange (`#f7931a`).** It fills the primary button (one per view region: on a detail page only
  the next date's), marks the current sidebar item and draws the 2 px top edge of the calendar leaf. Nothing else is coloured, except status (§2).
- **One icon set:** Heroicons outline at 20 px (1.5 px stroke), the solid variant only for the current nav item.
  Channels (Telegram, X, Matrix, Signal, SimpleX) use their brand marks (`portal/brand-icons.tsx`, Simple Icons, CC0);
  Nostr has no common mark and the bolt means Lightning, so Nostr is its name, the word "Nostr", in the same 44 px target. Every
  icon-only link carries a Flux `Tooltip` with the channel name (hover and focus) besides its aria-label.
- **Symbols are icons.** Every domain has one Heroicon (`@fluxui-dev/react/icons`, `design/domains.ts`), after the old
  sidebar's mapping; the sidebar, headings, badges and avatar placeholders show it. A colour patch never stands in for
  a symbol.
- **No gradients, no textures.** Owner, 2026-12-04: "Dieser Einsatz dieser Farbverlaufs texturen, sieht auch alles
  Kacke aus. Lieber weglassen". The twenty plates and the texture library are removed; surfaces are solid.
- **One typeface, Inconsolata**, everywhere — headlines, body, forms, numbers.

## 2. Color Palette & Roles

### Neutral ramp (`@theme`, true neutral grey)

Each step keeps the relative luminance of the slate step it replaced on 2026-12-04, so every contrast pair kept its
ratio; `zinc-100` is einundzwanzig.space's `#f2f2f2`.

| Token | Hex | Token | Hex |
|---|---|---|---|
| zinc-50 | `#f6f6f6` | zinc-500 | `#6e6e6e` |
| zinc-100 | `#f2f2f2` | zinc-600 | `#545454` |
| zinc-200 | `#dcdcdc` | zinc-700 | `#404040` |
| zinc-300 | `#bfbfbf` | zinc-800 | `#2b2b2b` |
| zinc-400 | `#949494` | zinc-900 | `#1d1d1d` |
| | | zinc-950 | `#121212` |

### Semantic roles — always use these, never a raw zinc step in a component

| Role | Light | Dark | Use |
|---|---|---|---|
| `surface` | zinc-50 | zinc-900 | page background |
| `surface-raised` | white | zinc-800 | cards, bands, panels |
| `surface-sunken` | zinc-100 | zinc-950 | code, date chips, wells |
| `sidebar` | white | zinc-950 | app sidebar and mobile header (`bg-(--color-sidebar)`) |
| `ink` | zinc-950 | zinc-50 | primary text |
| `ink-muted` | zinc-600 | zinc-300 | secondary text, meta, sidebar items (7.57 / 10.19 on `sidebar`, AAA), select chevron (Heroicons micro chevron-up-down, 16 px, 12 px from the edge, as the combobox's) |
| `ink-subtle` | zinc-500 | zinc-400 | tertiary: sidebar section labels (5.10 / 6.18) |
| `ink-placeholder` | zinc-500 | `#b4b4b4` | input placeholders and an unchosen select (5.10 on white; ≥4.99 dark, off the ramp because zinc-400 gives 4.10) |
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

### Domain icons (`design/domains.ts`)

One Heroicon per domain, after OLD's `components/layouts/app/sidebar.blade.php`. Render it through
`<DomainIcon domain="…" />` (`page-header.tsx`, 20 px mini; `small` for 16 px micro in badges and small headings) or
`domainIcons[domain]`; icons are `ink-muted` (≥7:1 on every surface) unless they are the current nav item.

| Domain | Icon | Domain | Icon |
|---|---|---|---|
| dashboard, hero | `HomeIcon` | settings | `Cog6ToothIcon` |
| meetups | `UserGroupIcon` | identity (Nostr) | `IdentificationIcon` |
| meetupEvents, courseEvents | `CalendarDaysIcon` | auth | `LockClosedIcon` |
| map | `MapIcon` | docs | `BookOpenIcon` (Heroicons has no book-open-text) |
| cities | `BuildingOffice2Icon` | assistant | `SparklesIcon` |
| courses | `AcademicCapIcon` | editorial | `TagIcon` |
| lecturers | `UserIcon` | board | `ShieldCheckIcon` |
| services | `ServerIcon` | empty | `InboxIcon` |
| clientError, serverError | `ExclamationTriangleIcon` | | |

The repository link keeps `CodeBracketIcon` (OLD's lucide `folder-git-2` has no Heroicon). Service types carry no
swatch: the label alone, in ink.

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
| `text-3xl`–`text-5xl` | 30, 36, 48 | page titles (`text-3xl sm:text-4xl lg:text-5xl`, `leading-display`), Welcome h1 "Bitcoin Meetups" up to 48 |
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

- **`PageHeader`** (`page-header.tsx`) — page title for list pages, forms and the tag moderation. Props `title,
  description, actions, form`. No card: the h1 sits on the page background (`titleRow`), the actions right-aligned in
  the title row on the baseline from `sm` (`titleActions`), stacked below it on mobile. h1
  `text-3xl sm:text-4xl lg:text-5xl font-bold tracking-display`. List pages pass a `BandLead` as the description:
  the paginator total (it follows the search) plus one line on what the list is — the band never holds a bare h1.
- **`bandFrame`** (`page-header.tsx`) — `rounded-card border-line bg-surface-raised`, for content boxes (docs,
  KI-Assistent). Titles are never framed.
- **`IdentityBand`** — avatar + title + subtitle for detail pages (meetup, course), actions in the title row; no card.
- **`EntityAvatar`** — the entity's image on the sunken surface; underneath it, and alone when there is no image, the
  domain's icon in `ink-muted` (40 % of the tile, 20 px minimum box, so the outline glyph inks about 13 px). A broken image removes itself and shows the icon,
  never a white box or a broken glyph: the white ground a transparent logo needs is set only once the image has loaded.
- **`EventCard` + `eventGrid`** — a date card: `CalendarLeaf` beside the time and the Series tag (the h3; the full date
  is in it as `sr-only` text, since the leaf shows it to the eye, year included), body, footer actions, all on the
  raised surface. `eventGrid` is `repeat(auto-fill, minmax(min(100%,17rem),1fr))`: a lone card keeps a card's width
  instead of stretching across the page, and a short last row leaves its gap at the end, not inside a fixed column.
- **`CalendarLeaf`** — tear-off leaf (weekday, day, month, year) with a 2 px `accent` top border. It is the visible
  date of an event card and always shows the year: a series repeats the same day and month across years (Westmünsterland
  runs to 2034). `aria-hidden`, because the card's h3 carries the same date as text.
- **`DateChip`** — `surface-sunken` chip, mono semibold, led by a 16 px `CalendarIcon` in `ink-muted`; hover shifts
  the fill to `line`.
- **`EmptyState`** — centred solid card, a 40 px icon in `ink-muted` (`InboxIcon` unless the caller passes `icon`),
  message, and the next step (`ResetSearch` on an empty search). Inside a `Panel` use `compact`: a sunken row with a
  24 px icon, the line and a next-step link — never a card in a card. See §8.
- **Form panels** (`flux-gaps/fieldset.tsx`) — a form is a `PageHeader form` (h1 `text-3xl sm:text-4xl`, plus a
  one-line description through `t()`) followed by raised panels: `<Fieldset panel>` with `<Legend level={2}>` (the
  24px section h2). Fields sit in `formGrid` (two columns from `lg`; a lone last field spans the row). A group with no
  editable control ("Systeminformationen") is a `FormPanel` (`section` + h2), not a fieldset. Switches in a field grid
  use `align="start"` so the switch sits before its label. One required marker: a plain `*` (`requiredMark`). One
  action bar: hairline on top, "Abbrechen" left, the primary action right.
- **`StatusBadge`** (`status-badge.tsx`) — a Flux badge on the roles: `tone` success / warn / danger for states,
  neutral for a plain tag, accent for the one emphasis a list may carry (the meetup's creator). A *category* (new
  meetup, new date on the dashboard) is a neutral text badge; the avatar beside it already carries the symbol. Badge
  only the non-default state: "Inaktiv" is shown, "Aktiv" never — on every surface that shows an entity's active flag
  (meetup and lecturer lists, the map popup, the dashboard). A status with more than two values (webhook deliveries)
  names every value.
- **`RankBar`** (`Dashboard.tsx`) — ranking rows: name (Top Meetups: led by a 32 px `EntityAvatar`, greyscale when
  inactive, as in OLD), the growth trend and the count (tabular, right): on one line from a 26rem panel up; below
  that the name takes the first line alone and trend and count share the second. Under them a full-width 4 px bar in
  `ink-muted` on `surface-sunken`, one scale per list. The name link is `min-w-0` with `wrap-break-word`: names wrap
  at spaces, and only a single word longer than the space left for the name breaks inside itself instead of pushing the page sideways. The bar is decorative (`aria-hidden`); the number is the data.
- **`Sparkline`** (`portal/sparkline.tsx`) — OLD's 12-point growth trend per ranking row: one line, no axes, in
  `currentColor` (`ink-muted` on the dashboard), in a fixed 72 × 24 px slot beside the count, never stretched across
  the row. `role="img"` with "Growth of :name". A row with fewer than two points keeps the empty slot. The rows are
  subgrids of the list, so trend and count line up. Below a 26rem panel (container query; the panels sit two abreast
  from `lg`) the name takes the first line alone and trend and count share the second: a name wraps only at spaces,
  never inside a word to make room for the trend.
- **`Wordmark`** (`wordmark.tsx`) — OLD's EIN/UND/ZWAN/ZIG asset (`public/img/einundzwanzig-square.svg`) inlined,
  letters in `currentColor`. Welcome at 96-112 px; the sidebar and mobile header at 40/36 px, as OLD's shell header
  shows it (OLD: 20 px on a dark tile for de-DE). The 21 tile remains only on the auth shell, docs and KI-Assistent.
- **`Callout`** (`portal/callout.tsx`) — import this, not Flux's: `variant` success / warning / danger map to
  `.callout-success` / `.callout-warn` / `.callout-danger` (portal.css): ink body text on the `-soft` fill, heading,
  edge and icon in the status colour. `secondary` and the default stay on the themed zinc ramp.
- **`DomainIcon`** (`page-header.tsx`) — the domain's icon before a heading: the connector box on KI-Assistent, the
  Nostr blocks (identity). Docs note boxes carry their own status icon.
- **`detailGrid` + `detailAside`** (`section.tsx`) — the detail-page split and its side column, sticky from `lg`
  (`lg:sticky lg:top-8`).
- **Map** (`leaflet-map.tsx`) — two or more markers cluster (leaflet.markercluster, core CSS only) into a 44px accent
  disc with the count in ink (8.16:1), ringed in `surface-raised`; `fit` frames the markers; `MapZoomHint` says
  "Zoom = STRG+Scroll" on a fine pointer and "Mit zwei Fingern zoomen und verschieben" on a coarse one.
- **`Section` / `Panel`** — section: h2 `text-2xl font-bold tracking-display` with optional actions; panel: solid card
  `p-6 gap-4`, h3 `text-lg font-bold`.
- **Buttons** — Flux `Button`. One `variant="primary"` (accent fill, zinc-950 text, 8.16:1) per view region; the rest
  one secondary variant, `outline` (Flux's default, border `line-control` >=4.7:1), and `ghost` for quiet tertiary
  actions; never `filled` (a grey fill on a white card is 1.1:1 for the shape). The one exception is a state: the
  pressed "Vielleicht" on the event page fills. On the event page that one is "Ich komme", always primary; its state is `aria-pressed`.
- **Guest "Anmelden" in table rows** — kept per row for parity with the old index views, but quiet: `ink-muted`,
  hairline underline, accent only on hover, 44px tall.
- **Links in text** — `text-ink underline underline-offset-4`, hover decoration `accent-content`.
- **Nav** (`app-shell.tsx`, `NavItem`) — the OLD sidebar's Heroicon before each item, outline, solid when current;
  items in `ink-muted`. The current item follows the route prefix (`/meetup/…` lights "Meetups"). Section labels
  12 px/600 in `ink-subtle`, 24 px above, 4 px below. Inline contact links (`ContactButtons`) are plain 44 px links
  flush with the panel heading, not ghost buttons.

## 5. Layout Principles

- **Spacing:** `--spacing` 0.25rem → 4/8 grid. Use steps 1 2 3 4 6 8 12 16 24 (4…96 px). Card padding `p-6`
  (`sm:p-8` for bands), section gaps `gap-8`–`gap-12`.
- **Radius:** `--radius-card` 1rem (`rounded-card`) for cards and bands; controls `rounded-md`/`rounded-lg`; nested radius = outer
  minus padding.
- **App shell:** 18rem sidebar painted full height by `.app-canvas` (the sidebar colour does not end at the viewport).
  Inside it only the nav scrolls (`flex-1 min-h-0 overflow-y-auto`); the footer with the appearance switch and the
  account row is pinned (`shrink-0 border-t`), so the account row is in view at 1280x800.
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
- **Embeds** (Kaninchenbau): a transparent iframe on the sunken surface with a message card behind it, plus a source
  link below — a blocked or slow embed shows a way out, never a white box.

## 6. Depth & Elevation

- Two levels only: flat (`border-line`) and raised (`shadow-raised`).
- `--shadow-raised` light `0 1px 2px rgb(0 0 0/.06), 0 8px 24px -8px rgb(0 0 0/.16)`; dark uses black at .4/.6.
- In dark mode depth comes mostly from surface steps (900 → 800) and hairlines.
- Hover on a card: border `line` → `line-strong`, plus `shadow-raised`. No scale-ups on cards.

## 7. Do's and Don'ts

**Do**
- Give a symbol an icon from `design/domains.ts` or `@fluxui-dev/react/icons`, in `ink-muted`.
- Use orange sparingly: the one primary button of a region, the current nav item, the calendar binding.
- Use semantic tokens (`bg-surface-raised`, `text-ink-muted`), never raw zinc in pages.
- Show the domain icon under every image slot, so a missing image still reads as designed.
- Check both modes and 320 px.

**Don't**
- **No gradients and no textures** — not as a panel, a cover strip, a swatch, an accent or a page fill. A colour patch
  never stands in for an icon.
- **No icon tiles** — an icon stands on its own in `ink-muted`; it does not get a tinted rounded square behind it.
- No orange text on a light surface (2.0:1): orange as text is `accent-content`.
- No second typeface, no `font-sans` switches, no uppercase tracked labels.
- No glows, coloured shadows, gradient text.
- No fixed multi-column grids that leave empty columns with few items.
- No coloured left border (`border-l-4`) on callouts or boxes: an icon beside the title carries the meaning.

## 8. Empty states and missing media

- **Empty list or no results:** `<EmptyState>` — centred card, a muted icon, a short bold line ("Keine Kurse
  gefunden"), one sentence saying what happens next or what was searched ("Für „x" gibt es keinen Treffer."), and the
  next step (`ResetSearch` after a search).
  Never an empty table, never a bare white area.
- **Section with no data on a detail page:** keep the section and its heading, show an `EmptyState` inside (e.g.
  "Keine bevorstehenden Termine").
- **Empty table cell:** a muted phrase ("Kein Termin geplant"), not a blank.
- **Compact empty state:** inside a panel (dashboard), `EmptyState compact` with a next-step link through `t()`
  ("Meetups finden").
- **Missing image:** `EntityAvatar` / portrait renders the domain icon underneath; `onError` removes the broken `img`.
- **Image slots** (KI-Assistent screenshots): the sunken surface fills the slot while the lazy image loads; the slot
  keeps its aspect ratio, and a failed image removes itself, so no broken glyph or alt text shows.
- **Map before tiles load:** the map frame is the sunken surface.
- **Error pages:** a message that only repeats the title gives way to a line on what to do next (404, 419, 429, 5xx).

## 9. Contrast and accessibility targets

- Text ≥ 4.5:1 (aim 7:1 for body), UI edges, icons and focus ≥ 3:1 (WCAG 2.2 AA). Shipped: `ink` on `surface`
  17.33 / 15.60, `ink-muted` on `surface` 7.01 / 9.17 (light / dark).
- `npm run contrast` (`resources/css/check-contrast.mjs`) must pass; add a pair there for every new fg/bg combination.
- Focus: `2px solid accent-content`, offset 2 px, on every interactive element (global `:focus-visible`).
- Targets ≥ 24 px (Leaflet's inactive marker is 24 px; dense areas cluster into 44 px discs), ≥ 40 px for icon
  buttons and pagination, 44 px for icon links below `sm`.
- Colour never carries meaning alone: dates are always text, the calendar leaf is decorative, icons stand beside
  their label.

## 10. Motion

- Tokens: `--duration-quick` 150ms (colour changes), `--duration-base` 250ms (card border/shadow), easing
  `--ease-out-quart` `cubic-bezier(0.25,1,0.5,1)`.
- Use `motion-reduce:transition-none` on anything that moves; spinners stop under reduced motion (portal.css).
- No looping animation, no entrance choreography.

## 11. Responsive Behavior

- Mobile first; breakpoints `sm` 40rem, `md` 48rem, `lg` 64rem, `2xl` 96rem.
- Below `lg` the side column stacks after the main column; the sidebar goes off-canvas and the mobile header shows
  the toggle, the `Wordmark` (36 px) and the section name.
- Welcome: one centred column, max 640 px (`max-w-160`): wordmark, the h1 "Bitcoin Meetups" (as in OLD), the claim
  (20/24 px semibold) and the community line, the three actions, then language, country
  and region below a hairline. No panel, no link tiles.
- Tables use `.table-stack`: rows become cards below 48rem; a cell whose value is a bare number gets `data-label`
  (population), which shows its column name above it. No horizontal scroll at 320 px.

## 12. Agent Prompt Guide

When building a page here:
1. Pick the domain's icon from `design/domains.ts`; never a colour patch, never a gradient.
2. Title → `PageHeader` (list) or `IdentityBand` (detail).
3. Content on `surface-raised` cards; side column for contact/links on detail pages.
4. Every list and every optional section has an `EmptyState`; every image slot has the domain icon underneath.
5. Inconsolata only, sizes from §3, tokens from §2.
6. Run `npm run types:check`, `npm run check`, `npm run contrast`, `npm run build:ssr`; look at 320/1280 in light and dark.
