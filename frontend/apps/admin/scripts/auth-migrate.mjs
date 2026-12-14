// oxlint-disable no-console -- a CLI reports its results on the console
// Creates the Better Auth tables. Uses DATABASE_URL_UNPOOLED (the direct connection, never the pooler).
import { spawnSync } from "node:child_process";

const url = process.env.DATABASE_URL_UNPOOLED;
if (!url) {
  console.error("DATABASE_URL_UNPOOLED is not set. Use the direct (unpooled) connection string.");
  process.exit(1);
}

const result = spawnSync("auth", ["migrate", "--config", "lib/auth.ts", "-y"], {
  stdio: "inherit",
  env: { ...process.env, DATABASE_URL: url },
});
if (result.error) {
  console.error("Could not start the Better Auth CLI. Run pnpm install first.");
}
process.exit(result.status ?? 1);
