// oxlint-disable no-console -- a CLI reports its results on the console
// Deletes the three retired v1 demo accounts and their sessions in one transaction (EB-15; run by
// the orchestrator in EB-16, data-model.md §9.7 step 3a). TypeScript owns `public`, so this is the
// only code that removes Better Auth rows. It takes no email argument: any argument is refused, so
// no other account can be targeted.
// Usage: DATABASE_URL=postgres://… pnpm --filter @superhost/admin remove-legacy-users
import { Pool } from "pg";

const LEGACY_EMAILS = ["demo@superhost.app", "cleaner@superhost.app", "fixit@superhost.app"];

async function main(): Promise<number> {
  if (process.argv.length > 2) {
    console.error(
      `remove-legacy-users refuses any argument: it only removes ${LEGACY_EMAILS.join(", ")}.`,
    );
    return 1;
  }

  const databaseUrl = process.env.DATABASE_URL;
  if (!databaseUrl) {
    console.error(
      "DATABASE_URL is not set. It must point at the database holding the auth tables.",
    );
    return 1;
  }

  const pool = new Pool({ connectionString: databaseUrl });
  const client = await pool.connect();
  try {
    await client.query("BEGIN");
    const users = await client.query<{ id: string }>(
      `SELECT id FROM public."user" WHERE lower(email) = ANY($1::text[])`,
      [LEGACY_EMAILS],
    );
    const ids = users.rows.map((row) => row.id);

    let sessions = 0;
    let accounts = 0;
    if (ids.length > 0) {
      const deletedSessions = await client.query(
        `DELETE FROM public."session" WHERE "userId" = ANY($1::text[])`,
        [ids],
      );
      const deletedAccounts = await client.query(
        `DELETE FROM public."account" WHERE "userId" = ANY($1::text[])`,
        [ids],
      );
      sessions = deletedSessions.rowCount ?? 0;
      accounts = deletedAccounts.rowCount ?? 0;
    }
    const deletedUsers = await client.query(
      `DELETE FROM public."user" WHERE id = ANY($1::text[])`,
      [ids],
    );
    await client.query("COMMIT");

    console.log(
      `removed ${sessions} session(s), ${accounts} account(s) and ${deletedUsers.rowCount ?? 0} user(s) for ${LEGACY_EMAILS.join(", ")}`,
    );
    return 0;
  } catch (err) {
    await client.query("ROLLBACK").catch(() => undefined);
    console.error(`failed to remove the legacy users: ${(err as Error).message}`);
    return 1;
  } finally {
    client.release();
    await pool.end();
  }
}

main().then((code) => {
  process.exit(code);
});
