// oxlint-disable no-console -- a CLI reports its results on the console
// Signs up the demo accounts through the running auth host, then marks them email-verified in one
// direct UPDATE. `requireEmailVerification` blocks sign-in until then.
// Local and preview only: it refuses to run unless APP_ENV is exactly `development`.
// Usage: APP_ENV=development BETTER_AUTH_URL=http://localhost:3001 DATABASE_URL=postgres://… pnpm --filter @parbe/admin seed:auth
import { Pool } from "pg";

const PASSWORD = "Change-Me-Demo-2026!";
const ACCOUNTS = [
  { email: "owner@parbe.example", name: "Olivia Owner" },
  { email: "admin@parbe.example", name: "Adam Admin" },
  { email: "member@parbe.example", name: "Morgan Member" },
];

async function main(): Promise<number> {
  if (process.env.APP_ENV !== "development") {
    console.error("seed:auth refuses to run: set APP_ENV=development for a local or preview seed.");
    return 1;
  }

  const base = (process.env.BETTER_AUTH_URL ?? "").replace(/\/+$/, "");
  if (!base) {
    console.error("BETTER_AUTH_URL is not set (for example http://localhost:3001).");
    return 1;
  }
  const databaseUrl = process.env.DATABASE_URL;
  if (!databaseUrl) {
    console.error(
      "DATABASE_URL is not set. The demo accounts are marked verified in that database.",
    );
    return 1;
  }

  let failed = false;
  const pool = new Pool({ connectionString: databaseUrl });

  const signUp = async (account: (typeof ACCOUNTS)[number]): Promise<Response> => {
    const post = () =>
      fetch(`${base}/api/auth/sign-up/email`, {
        method: "POST",
        headers: { "content-type": "application/json", origin: base },
        body: JSON.stringify({ ...account, password: PASSWORD }),
      });
    const response = await post();
    if (response.status !== 429) return response;
    // Sign-up is rate-limited per IP. Wait one window, then retry once.
    console.log("rate limited by sign-up; waiting one window before the rest");
    await new Promise((resolve) => setTimeout(resolve, 61_000));
    return post();
  };

  try {
    // Skip accounts that already exist: re-running the seed should not consume a sign-up window.
    const existing = await pool.query<{ email: string }>(
      `SELECT lower(email) AS email FROM public."user" WHERE lower(email) = ANY($1::text[])`,
      [ACCOUNTS.map((account) => account.email)],
    );
    const existingEmails = new Set(existing.rows.map((row) => row.email));

    for (const account of ACCOUNTS) {
      if (existingEmails.has(account.email)) {
        console.log(`exists   ${account.email}`);
        continue;
      }
      // Sign-ups run one at a time so the accounts are created in order.
      // oxlint-disable-next-line no-await-in-loop
      const response = await signUp(account);

      if (response.ok) {
        console.log(`created  ${account.email}`);
        continue;
      }

      // oxlint-disable-next-line no-await-in-loop -- same sequence as the sign-up above
      const body = (await response.json().catch(() => ({}))) as { code?: string; message?: string };
      if (response.status === 422 || body.code === "USER_ALREADY_EXISTS") {
        console.log(`exists   ${account.email}`);
        continue;
      }

      failed = true;
      console.error(
        `failed   ${account.email}: HTTP ${response.status} ${body.message ?? ""}`.trimEnd(),
      );
    }

    // Sign-ups leave every account unverified. Verify them all, created and existing alike.
    const result = await pool.query(
      `UPDATE public."user" SET "emailVerified" = true WHERE lower(email) = ANY($1::text[])`,
      [ACCOUNTS.map((account) => account.email)],
    );
    console.log(`verified ${result.rowCount ?? 0} demo account(s)`);
  } catch {
    failed = true;
    console.error("failed   could not read or verify the demo accounts (run auth:migrate first)");
  } finally {
    await pool.end();
  }

  return failed ? 1 : 0;
}

main().then((code) => {
  process.exit(code);
});
