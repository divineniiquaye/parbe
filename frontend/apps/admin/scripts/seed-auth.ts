// oxlint-disable no-console -- a CLI reports its results on the console
// Signs up the six demo accounts through the running auth host (development-plan §10, EB-09 and
// data-model.md §10.11), then marks them email-verified in one direct UPDATE.
// `requireEmailVerification` blocks sign-in until then, and phone verification cannot be set over
// HTTP, so guest@ gets its +233 number directly. The support account (GE-23) has no phone.
// Local and preview only: it refuses to run unless APP_ENV is exactly `development`.
// Usage: APP_ENV=development BETTER_AUTH_URL=http://localhost:3001 DATABASE_URL=postgres://… pnpm --filter @superhost/admin seed:auth
import { Pool } from "pg";

const PASSWORD = "Change-Me-Demo-2026!";
const GUEST_EMAIL = "guest@ebaar.example";
const GUEST_PHONE = "+233200000001";
const ACCOUNTS = [
  { email: "owner@ebaar.example", name: "Ama Owner" },
  { email: "manager@ebaar.example", name: "Kofi Manager" },
  { email: "cleaner@ebaar.example", name: "Esi Cleaner" },
  { email: "fixit@ebaar.example", name: "Yaw Fixit" },
  { email: GUEST_EMAIL, name: "Guest" },
  { email: "support@ebaar.example", name: "Akua Support" },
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
    if (response.status !== 429) {
      return response;
    }
    // The shared auth options rate-limit sign-up at three a minute per IP (EB-09). Six demo
    // accounts may need one window wait; re-runs skip it because every account already exists.
    console.log("rate limited by sign-up (3/min); waiting one window before the rest");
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
      // Sign-ups run one at a time so the accounts are created in order, one request at a time.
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

    // Sign-ups leave every account unverified. Verify them all (created and existing) in the same
    // database the sign-ups wrote to, and give the guest its verified phone number.
    const result = await pool.query(
      `UPDATE public."user"
          SET "emailVerified" = true,
              "phoneNumber" = CASE WHEN lower(email) = $2 THEN $3 ELSE "phoneNumber" END,
              "phoneNumberVerified" = CASE WHEN lower(email) = $2 THEN true ELSE "phoneNumberVerified" END
        WHERE lower(email) = ANY($1::text[])`,
      [ACCOUNTS.map((account) => account.email), GUEST_EMAIL, GUEST_PHONE],
    );
    console.log(`verified ${result.rowCount ?? 0} demo account(s); guest phone ${GUEST_PHONE}`);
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
