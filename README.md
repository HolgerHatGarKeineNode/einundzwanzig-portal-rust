<p align="center">
  <a href="https://portal.einundzwanzig.space">
    <img src="public/img/einundzwanzig-square.svg" width="120" alt="Einundzwanzig">
  </a>
</p>

<h1 align="center">Einundzwanzig Portal</h1>

<p align="center">
  The Bitcoin meetup, course and community portal of the Einundzwanzig community —
  rebuilt in Rust on <a href="https://laravel.com/rust/docs">Laravel for Rust</a>, Inertia and React.
</p>

<p align="center">
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/rust-1.99%2B-orange.svg" alt="Rust 1.99+">
  <img src="https://img.shields.io/badge/edition-2024-orange.svg" alt="Rust edition 2024">
  <img src="https://img.shields.io/badge/node-22.18%2B-339933.svg" alt="Node 22.18+">
  <img src="https://img.shields.io/badge/PostgreSQL-required-336791.svg" alt="PostgreSQL">
</p>

<p align="center">
  <a href="https://portal.einundzwanzig.space/de/meetups">Live portal</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#contributing">Contributing</a> ·
  <a href="#security">Security</a>
</p>

---

## Contents

- [About](#about)
- [Features](#features)
- [Hosted instances](#hosted-instances)
- [Tech stack](#tech-stack)
- [Getting started](#getting-started)
- [Commands](#commands)
- [Project layout](#project-layout)
- [Parity with the PHP app](#parity-with-the-php-app)
- [Host your national domain](#host-your-national-domain)
- [Contributing](#contributing)
- [Security](#security)
- [License](#license)

## About

The Einundzwanzig Portal is where the German-speaking Bitcoin community finds its local meetups,
courses, lecturers and self-hosted services. This repository is the Rust successor of the
[Laravel/Livewire PHP app](https://github.com/HolgerHatGarKeineNode/einundzwanzig-app): same
routes, same database, same behaviour — served by a single Rust binary.

## Features

- **Meetups** — directory with regions, activity status, next dates, RSVPs and per-meetup
  calendar subscriptions (iCal).
- **Maps** — meetups on a regional map and a world map.
- **Courses and lecturers** — course catalogue, course events and lecturer profiles.
- **Self-hosted services** — community-maintained list of Bitcoin services.
- **Cities and areas** — OpenStreetMap-backed city reference data.
- **Nostr** — Nostr login, NIP-52 calendar events for meetup dates and announcement notes
  published to a curated relay set.
- **Public API** — JSON endpoints for meetups, events and courses, plus an MCP server for
  AI assistants.
- **Localised** — German (DE/AT/CH), English, Polish, Hungarian and more, each with its own
  domain and locale prefix.

## Hosted instances

| Locale | URL |
| --- | --- |
| de-DE | <https://portal.einundzwanzig.space/de/meetups> |
| de-AT | <https://portal.einundzwanzig.space/at/meetups> |
| de-CH | <https://portal.einundzwanzig.space/ch/meetups> |
| pl-PL | <https://portal.dwadziesciajeden.pl/pl/meetups> |
| hu-HU | <https://portal.huszonegy.world/hu/meetups> |

## Tech stack

| Layer | Technology |
| --- | --- |
| Backend | Rust 2024, [Laravel for Rust](https://laravel.com/rust/docs) |
| Frontend | [Inertia v3](https://inertiajs.com), React, TypeScript, Tailwind CSS, Flux UI for React |
| Typeface | Inconsolata |
| Database | PostgreSQL |
| Cache / sessions | Redis |
| Queue | Database queue, worked by the same binary (`queue:work`) |
| Tooling | Vite Plus (`vp`) for build, lint, format and tests; `cargo clippy`, `cargo fmt` |

## Getting started

### Prerequisites

- Rust 1.99 or newer (`rustup`)
- Node.js 22.18+ or 24.11+ with npm
- PostgreSQL
- Redis

### Install

```bash
git clone https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal-rust.git
cd einundzwanzig-portal-rust

cp .env.example .env      # then set DATABASE_URL, REDIS_URL and APP_KEY
npm install
```

On an empty database, `migrate` first loads the schema snapshot in `database/schema/` and then
runs any newer migrations. `db:seed` adds a test user:

```bash
cargo run -- migrate
cargo run -- db:seed
```

If the [`laravel` CLI](https://laravel.com/rust/docs/installation) is installed, `laravel <command>`
is the short form of `cargo run -- <command>`.

### Run

```bash
npm run dev
```

This starts the Rust server, the queue worker and the Vite dev server together, and restarts the
Rust processes whenever `src/`, `Cargo.toml` or `.env` change.

## Commands

| Task | Command |
| --- | --- |
| Run the test suite | `cargo test` (filter by name, e.g. `cargo test meetups`) |
| Frontend unit tests | `npm test` |
| Lint Rust | `cargo clippy --all-targets` |
| Format Rust | `cargo fmt` |
| Typecheck the frontend | `npm run types:check` |
| Lint and format the frontend | `npm run check` / `npm run check:fix` |
| Check colour contrast | `npm run contrast` |
| Build assets | `npm run build` (or `npm run build:ssr` for server-side rendering) |
| List routes | `cargo run -- route:list` |
| List all app commands | `cargo run -- list` |

Application commands include `nostr:publish-calendar`, `nostr:republish-calendar`,
`meetups:update-activity`, `loginkeys:cleanup` and `ciphersweet:verify`; the scheduler runs them
in production.

## Project layout

```text
src/
├── app.rs              application setup: migrations, auth, routing, middleware
├── routes/             web, API and broadcast channel routes
├── http/handlers/      request handlers, one module per resource
├── http/middleware/    middleware, including HandleInertiaRequests
├── models/             models with their factories and policies
├── console/            console commands (Nostr, maintenance, webhooks)
└── config/             configuration structs
database/               migrations, schema snapshot and seeders
resources/js/pages/     Inertia React pages
resources/css/          design tokens and global styles
tests/                  HTTP feature tests and direct component tests
tools/parity/           harness that compares this app with the PHP app
```

Coding conventions for contributors and AI agents live in [`AGENTS.md`](AGENTS.md); the visual
design system is documented in [`DESIGN.md`](DESIGN.md).

## Parity with the PHP app

This app replaces the PHP portal in place, on the same database. `tools/parity/` runs both apps
side by side and compares route inventories, write operations, the database schema and rendered
responses. See [`tools/parity/README.md`](tools/parity/README.md) for how to run it.

## Host your national domain

Point your own domain at the portal with a CNAME record:

| Type | Name / Host | Target |
| --- | --- | --- |
| `CNAME` | `portal` | `portal.einundzwanzig.space` |

Then tell the maintainers, so the TLS certificate can be extended to your domain.

## Contributing

[Issues](https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal-rust/issues) and
[pull requests](https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal-rust/pulls) are welcome.
Before you open a pull request:

1. Read [`AGENTS.md`](AGENTS.md) and match the patterns of the surrounding code.
2. Add or update tests for the behaviour you change.
3. Make sure `cargo test`, `cargo clippy --all-targets`, `npm run types:check` and
   `npm run check` pass.

## Security

Please do **not** open a public issue for a security problem. Report it privately via
[GitHub Security Advisories](https://github.com/HolgerHatGarKeineNode/einundzwanzig-portal-rust/security/advisories/new).
See [`SECURITY.md`](SECURITY.md) for scope and what to expect. All reports are addressed promptly.

## License

The Einundzwanzig Portal is open-source software licensed under the [MIT license](LICENSE.md).
