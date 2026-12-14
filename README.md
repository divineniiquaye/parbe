# parbe

> **This is a template.** It is a copy of the `ba-airbnb` codebase, the Ebaar Homes product whose internal name is `superhost`. The lane status logs, deploy records and owner requests are not included. The Vercel project ids and the shared demo password are placeholders, and the local paths are removed.
>
> To start a project from it, use **Use this template** on GitHub, then:
>
> 1. Replace the Vercel placeholders (`team_REPLACE_ME`, `prj_REPLACE_WEB`, `prj_REPLACE_ADMIN` in `mise.toml`), or delete the `deploy:*` tasks.
> 2. Replace the `Change-Me-Demo-2026!` seed password in `frontend/apps/admin/scripts/seed-auth.ts`, `backend/crates/superhost/src/seed/DEMO.md` and `docs/contracts/data-model.md`.
> 3. Rename the brand and the domains, or keep them. `docs/development-plan.md`, `docs/tasks.json` and `docs/contracts/` describe the Ebaar product in detail, so trim them to what your product needs.

**Apartments that feel like home.** Ebaar Homes Limited runs its own short-let apartments in Accra. This repository holds the guest booking website, the staff admin portal and the Rust API that serves both.

The codebase keeps its internal name `superhost` (packages `@superhost/*`, crates `superhost*`, Vercel project names). User-facing text says Ebaar Homes.

## Layout

```
backend/              Rust API (Cargo workspace): crates/api, superhost, superhost-domain, connectors
frontend/             pnpm workspace
  apps/web/           guest booking site
  apps/admin/         staff portal and the Better Auth host
  packages/           auth, brand, ui, validation
docs/                 development plan, contracts, design reference, task cards, status logs
```

## Quick start

You need [mise](https://mise.jdx.dev) and Docker. mise installs the pinned node, pnpm, rust and kache.

```bash
mise trust && mise install && mise run install && mise run setup:hooks
mise run db:up           # Postgres 17 on 127.0.0.1:5433
mise run migrate:local   # Rust schema, then the Better Auth tables
mise run seed:local      # demo accounts and the Ebaar Homes demo organization
mise run dev:api         # API on :8080
mise run dev:admin       # staff portal on :3001
mise run dev:web         # website on :3000
```

Local values go in `.env.local` files copied from each `.env.example`. Never commit them. Production values stay with the orchestrator.

## Checks

```bash
mise run check    # formatting, clippy (warnings are errors), typecheck, lint
mise run test     # Rust tests (needs db:up) and frontend unit tests
mise run build    # release API and production builds of both apps
```

Demo accounts (local and preview only): staff `owner@`, `manager@`, `cleaner@` and `fixit@`, and guest `guest@`, all at `ebaar.example`. Their passwords are in `docs/contracts/data-model.md` §9.6.

## Documentation

| Path | What it is |
|---|---|
| [`AGENTS.md`](AGENTS.md) | Rules for coding agents and the lane workflow. Read first. |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Branches, commits, pull requests and the merge gate. |
| [`docs/development-plan.md`](docs/development-plan.md) | Scope, stack pins, flows, deploy and lanes. |
| [`docs/contracts/`](docs/contracts) | Normative contracts: data model, API, providers, design tokens. |
| [`docs/design/DESIGN.md`](docs/design/DESIGN.md) | Layout reference. Its colours and fonts are retired. |
| [`docs/tasks.json`](docs/tasks.json) | Open task cards with paths, dependencies and acceptance. The template keeps the cards of the Ebaar build, not finished ones. |
| [`docs/status/`](docs/status) | Lane status logs and requests to the orchestrator. Empty in the template: a lane creates `<lane>.md` when it claims its first task. |

Package and component details live next to the code: [`backend/README.md`](backend/README.md) for the API.

## Principles

Full rules: `AGENTS.md` §2.

- Better Auth is the only identity provider. Rust verifies its tokens and never issues them.
- Authorization lives in Rust services. Every row is scoped by `org_id`, and another organization's data returns 404.
- The browser never calls the Rust API. Server code does.
- Every write is one transaction with one audit row.
- No double bookings: Postgres exclusion constraints guard overlaps.
- Secrets never go to git or logs. Provider keys are encrypted and set in the admin, not in environment variables.
- Only the orchestrator deploys.
