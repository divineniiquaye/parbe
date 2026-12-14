## Summary

<!-- What changes and why, in a few sentences. -->

## How tested

<!-- The commands you ran, and the CI run that concluded success on the head commit. -->

```text
CI run <run URL> on <sha7>: success
```

## Screenshots

<!-- UI changes only: a narrow and a wide viewport. Delete otherwise. -->

## Contract changes

<!-- API, database or environment changes, including new migrations and variables. Otherwise: None. -->

## Risk and rollback

<!-- What could break, and how to revert. -->

## Checklist

- [ ] The title is a Conventional Commit, and every commit passes commitlint
- [ ] No secrets, and no `.env*` file other than `.env.example`
- [ ] Every new query is scoped by `org_id`, and authorization runs in the service layer
- [ ] UI changes keep labels, visible focus, contrast and touch targets
- [ ] A CI run on the head commit concluded success
