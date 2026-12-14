# Parbe

A production-ready platform foundation for multi-tenant products. It gives you the parts every serious
product needs before it has a single feature of its own:

- **Sign-in** with email one-time codes (Better Auth), sessions, and a verified-email requirement.
- **Organizations** with owner, admin and member roles, invitations, and a last-owner guard.
- **An audit log** written in the same transaction as every change, with secrets redacted.
- **An admin workspace** with onboarding, a dashboard, team management, the audit log and settings.
- **A public site** with account pages for signed-in people.
- **A Rust API** that verifies access tokens and enforces organization scope on every query.
- **A design system** of accessible components and brand tokens, and a typed validation layer.
- **Tooling** for local development, checks, CI, migrations, git hooks, merge gating and deployment.

Parbe has no product domain. Start your product by adding a feature (see
[docs/architecture.md](docs/architecture.md), section 10).

## Quick start

```sh
mise trust && mise install && mise run install && mise run setup:hooks
mise run db:up && mise run migrate:local && mise run seed:local
mise run dev:api      # http://localhost:8080
mise run dev:admin    # http://localhost:3001
mise run dev:web      # http://localhost:3000
```

Setup, configuration, CI and deployment are in [docs/operations.md](docs/operations.md).

## Layout

```text
backend/
  crates/api          Axum binary: routes under /v1, middleware, health, request ids
  crates/domain      Error envelope, pagination, validation helpers (no I/O)
  crates/parbe       Auth, authorization, audit, config, database, features/*, migrations, bins
frontend/
  apps/admin         Workspace: onboarding, dashboard, team, audit log, settings, sign-in
  apps/web           Public site and account pages
  packages/auth      Better Auth configuration shared by the apps
  packages/brand     Logo, palette and design tokens
  packages/ui        Accessible components
  packages/validation  Zod schemas and error text shared by the forms and the API
docs/                architecture.md and operations.md
scripts/             CI runner, guards, worktrees and the merge gate
.github/             Workflows, Dependabot and the pull request template
mise.toml            Every task: install, check, test, build, dev, database, deploy
```

## Working on it

- [AGENTS.md](AGENTS.md) holds the rules for anyone changing the code, human or automated.
- [CONTRIBUTING.md](CONTRIBUTING.md) explains lanes, commits, pull requests and the merge gate.
- [docs/architecture.md](docs/architecture.md) explains the design: layers, tenancy, roles, errors and the audit log.
- [DESIGN.md](DESIGN.md) is the design reference for the interface: colour, type, layout, components and
  accessibility. Read it before any visual change.

## Status

This is a template. Email delivery for invitations and sign-in codes is an extension point, and the
production deployment target is yours to choose. The integration tests cover identity, organizations, the
audit log and the request pipeline against PostgreSQL 17.

## License

Parbe is released under the [MIT License](LICENSE).
