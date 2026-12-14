# Contributing

Thank you for working on this platform. The rules for the code are in [AGENTS.md](AGENTS.md) and
[docs/architecture.md](docs/architecture.md). This file covers the workflow.

## Set up

Follow the first-run steps in [docs/operations.md](docs/operations.md), section 2. Then confirm the baseline:

```sh
mise run check
mise run test
```

Both should pass on a fresh checkout before you change anything.

## Work in a lane

1. Start from the latest `main`:

   ```sh
   mise run wt:new feat/<scope>-<short-slug>
   ```

   This creates a sibling checkout with its own branch, `.env.local` files and `target/` directory.
   Use the types and scopes listed in [AGENTS.md](AGENTS.md), section 7.

2. Make the change in small commits. Each commit should build and pass `mise run check`.
3. Push the branch and open a pull request against `main`. Open it as a draft while it is not ready.
4. Mark it ready for review when `mise run check` and `mise run test` pass locally.
5. When the review is approved and CI has passed on the head commit, the orchestrator merges it.
6. Remove the lane after the merge:

   ```sh
   mise run wt:rm feat/<scope>-<short-slug>
   ```

## Pull requests

- The title is a Conventional Commit, because it becomes the commit message on `main`.
- The description covers what changed, why, how it was tested, the contract changes (API, schema,
  environment), the risk, and the rollback. The template in `.github/pull_request_template.md` lists them.
- Keep the pull request to one concern. Split unrelated changes into separate lanes.
- Respond to review in new commits, so the reviewer can see what changed. The orchestrator squashes on merge.

## Commits

Conventional Commits, checked by commitlint on every commit and on the pull request title:

```text
feat(admin): invite a member by email
fix(api): refuse a revoked invitation with 409
docs(docs): describe the audit log redaction list
```

- Scope: one of the scopes in `frontend/commitlint.config.mjs`.
- Summary: imperative, lowercase, no full stop, under 100 characters in the header.
- Body (optional): why the change was needed, when the title does not say.

## Review

A reviewer checks, in this order:

1. Authorization: roles come from the membership, every query is scoped by `org_id`, and each write is one
   transaction with one audit row.
2. Behaviour: the tests cover the change, including the failure and authorization cases.
3. Secrets and logs: nothing sensitive reaches a commit, a log line, an error response or a browser.
4. Schema: a migration is a new file, and it has the constraints the code relies on.
5. Style and naming: the code matches the layout in [docs/architecture.md](docs/architecture.md).

## Merge gate

Merging is done by the orchestrator through `scripts/merge.sh`. The gate refuses a merge unless the pull
request is open, not a draft, targets `main` and is mergeable; the newest CI run on its head commit succeeded;
and the title passes commitlint. Branch protection on `main` should require the same CI jobs where the hosting
plan allows it.

## Design changes

Any change to how the interface looks or behaves follows [DESIGN.md](DESIGN.md). A visual change that departs
from it is a design decision: say so in the pull request, and change `DESIGN.md` in the same pull request so the
two stay in step.

## Dependencies

Dependabot opens update pull requests for npm, Cargo and GitHub Actions, with a 14-day cooldown and minor and
patch updates grouped. Treat them like any other pull request: they need the same checks and review. Major
updates come as separate pull requests and need a reason to take them.

## Local hooks

`mise run setup:hooks` installs the hooks described in [docs/operations.md](docs/operations.md), section 7. Do
not bypass them with `--no-verify`. If a hook fails, fix the cause.

## Reporting a security issue

Do not open a public issue or pull request for a vulnerability. Report it to the repository owner privately.

## License

Parbe is released under the [MIT License](LICENSE). By contributing, you agree that your contribution is released
under the same license.
