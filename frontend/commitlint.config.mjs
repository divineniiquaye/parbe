// Conventional Commits for every commit and the PR title (AGENTS.md §9). A scope is optional; if present it must be listed.
// `plan` covers docs/development-plan.md, docs/tasks.json and AGENTS.md.
const scopes = [
  "web",
  "admin",
  "ui",
  "brand",
  "validation",
  "api",
  "backend",
  "db",
  "auth",
  "infra",
  "docs",
  "plan",
  "deps",
  "ci",
];

export default {
  extends: ["@commitlint/config-conventional"],
  rules: {
    "scope-enum": [2, "always", scopes],
    "header-max-length": [2, "always", 100],
  },
};
