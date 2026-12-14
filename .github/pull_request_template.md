## Task

- Task id:
- Card: `docs/tasks.json`
- Branch:

## What

## Why

## How tested

<!-- Link the CI run that concluded success on the head commit, then any manual checks. -->

```text
CI run <run URL> on <sha7>: success (js, rust, commits)
```

## Screenshots

<!-- UI changes only: 360 px and 1440 px. Delete otherwise. -->

## Contract changes

None.

## Risk

## Rollback

## Checklist

- [ ] Title is a Conventional Commit ending with the task id; every commit passes commitlint
- [ ] Only the card's `paths` changed (`git diff --stat origin/main...HEAD`)
- [ ] No secrets, no `.env*` other than `.env.example`, no `.vercel/`, `target/` or `node_modules/`
- [ ] Authorization is in the service layer and every query is scoped by `org_id`
- [ ] UI: labels, visible focus, contrast, 44 px targets, design tokens only
- [ ] A CI run on the head commit concluded success (the run that starts when the PR opens, or `gh workflow run ci.yml --ref <branch>` after a later push)
