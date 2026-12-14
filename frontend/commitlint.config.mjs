// Conventional Commits for every commit and the PR title. A scope is optional; if present it must be listed here.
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
