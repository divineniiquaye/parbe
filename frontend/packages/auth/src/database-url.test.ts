import assert from "node:assert/strict";
import { test } from "node:test";

import { Client } from "pg";

import { databaseUrl } from "./database-url.ts";

const HOST = "postgresql://user:p%40ss@ep-example-pooler.eu-central-1.aws.neon.tech/superhost";

test("prefer, require and verify-ca become verify-full, nothing else changes", () => {
  for (const mode of ["prefer", "require", "verify-ca"]) {
    assert.equal(
      databaseUrl(`${HOST}?sslmode=${mode}&channel_binding=require`),
      `${HOST}?sslmode=verify-full&channel_binding=require`,
    );
    assert.equal(
      databaseUrl(`${HOST}?channel_binding=require&sslmode=${mode}`),
      `${HOST}?channel_binding=require&sslmode=verify-full`,
    );
  }
});

test("the rewritten URL keeps the TLS settings pg already used", () => {
  const before = new Client({ connectionString: `${HOST}?sslmode=require` });
  const after = new Client({ connectionString: databaseUrl(`${HOST}?sslmode=require`) });
  assert.deepEqual(after.ssl, before.ssl);
  // @types/pg types `ssl` as boolean; at runtime it is the parsed TLS options object.
  const ssl: unknown = after.ssl;
  assert.ok(ssl !== null && typeof ssl === "object", "TLS stays on");
  assert.notEqual((ssl as { rejectUnauthorized?: boolean }).rejectUnauthorized, false);
  assert.equal(after.host, before.host);
  assert.equal(after.user, before.user);
  assert.equal(after.database, before.database);
});

test("every repeated sslmode is rewritten, and a password is never touched", () => {
  assert.equal(
    databaseUrl(`${HOST}?sslmode=require&sslmode=prefer`),
    `${HOST}?sslmode=verify-full&sslmode=verify-full`,
  );
  const odd = "postgresql://u:a&sslmode=require&b@h/db";
  assert.equal(databaseUrl(odd), odd);
  assert.equal(databaseUrl(`${odd}?sslmode=require`), `${odd}?sslmode=verify-full`);
});

test("other modes, libpq compatibility and missing values are left alone", () => {
  for (const url of [
    `${HOST}?sslmode=verify-full`,
    `${HOST}?sslmode=disable`,
    `${HOST}?sslmode=no-verify`,
    `${HOST}?uselibpqcompat=true&sslmode=require`,
    `${HOST}?sslmode=required`,
    `${HOST}`,
    "postgres://postgres:postgres@localhost:5433/superhost",
  ]) {
    assert.equal(databaseUrl(url), url);
  }
  assert.equal(databaseUrl(undefined), undefined);
  assert.equal(databaseUrl(""), "");
});
