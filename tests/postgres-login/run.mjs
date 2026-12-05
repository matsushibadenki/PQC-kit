// Starts a fresh database and two independent login hosts on random loopback ports.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import pqc from '../../nodejs/index.cjs';

const directory = await mkdtemp(join(tmpdir(), 'pqc-login-hosts-'));
const record = join(directory, 'enrollment.json');
const run = randomUUID();
const project = 'pqc-login-' + run;
const subnet = process.env.PQC_TEST_SUBNET ?? ('10.234.' + parseInt(run.slice(0, 2), 16) + '.' +
  (parseInt(run.slice(2, 4), 16) & 240) + '/28');
const file = fileURLToPath(new URL('compose.yaml', import.meta.url));
const audience = 'https://login.example.test';
const signer = pqc.Signer.generate();
const account = 'alice';
const [a, b] = ['login-a', 'login-b'];
const address = new Map();

const composeArgs = ['compose', '-p', project, '-f', file];
const env = { ...process.env, PQC_TEST_ENROLLMENT: record, PQC_TEST_SUBNET: subnet };
function compose(args, options = {}) {
  return execFileSync('docker', [...composeArgs, ...args], {
    env, encoding: 'utf8', ...options,
  })?.trim();
}
function sql(input) {
  return compose(['exec', '-T', 'db', 'psql', '-U', 'postgres', '-XAtq', '-v', 'ON_ERROR_STOP=1'], { input });
}
function call(host, path, token, body) {
  return fetch(address.get(host) + path, {
    method: path === '/me' ? 'GET' : 'POST',
    headers: { ...(token && { authorization: 'Bearer ' + token }), ...(body && { 'content-type': 'application/json' }) },
    body, signal: AbortSignal.timeout(20000),
  });
}
async function ready(host) {
  address.set(host, 'http://' + compose(['port', host, '8787']));
  for (let n = 0; n < 50; n++) {
    try { if ((await call(host, '/me')).status === 401) return; } catch { /* starting */ }
    await delay(200);
  }
  throw new Error(host + ' did not become ready');
}
async function signedAttempt(host) {
  const challenge = await call(host, '/login/challenge', null, JSON.stringify({
    account, key_id: [...pqc.signerKeyId(signer.publicKey)],
  }));
  assert.equal(challenge.status, 200);
  const bytes = Buffer.from(await challenge.arrayBuffer());
  const proof = await signer.respondAsync(bytes, account, audience);
  return { ticket: challenge.headers.get('x-login-attempt'), proof, challenge: JSON.parse(bytes) };
}
function submit(host, { ticket, proof }) {
  return call(host, '/login/verify', ticket, proof);
}
async function issue(host, verifier = host) {
  const grant = await submit(verifier, await signedAttempt(host));
  assert.equal(grant.status, 200);
  const { access_token, expires_in } = await grant.json();
  assert.equal(expires_in, 900);
  return access_token;
}
async function checkBoth(token, expected) {
  for (const host of [a, b]) {
    const res = await call(host, '/me', token);
    assert.equal(res.status, expected, host + ' /me');
    if (expected === 200) assert.deepEqual(await res.json(), { account });
  }
}
function hashPredicate(token) {
  const hash = createHash('sha256').update(Buffer.from(token, 'hex')).digest('hex');
  return "token_hash = decode('" + hash + "', 'hex')";
}
function stored(token) {
  return 'FROM pqc_login.sessions WHERE ' + hashPredicate(token);
}

async function waitForSql(statement, expected) {
  const deadline = Date.now() + 10000;
  do {
    if (sql(statement) === expected) return;
    await delay(30);
  } while (Date.now() < deadline);
  assert.fail('Database barrier did not reach ' + expected);
}

async function race(attempt) {
  const count = () => Number(sql('SELECT count(*) FROM pqc_login.sessions'));
  const before = count();
  // Both workers have verified the same signature when they reach the issuance lock.
  const gate = spawn('docker', [...composeArgs, 'exec', '-T', 'db', 'psql', '-Xq', '-U', 'postgres',
    '-v', 'ON_ERROR_STOP=1'], { env, stdio: ['pipe', 'ignore', 'inherit'] });
  const exited = once(gate, 'exit');
  gate.stdin.write("SET application_name='login_race_gate'; SET idle_in_transaction_session_timeout='25s'; " +
    "BEGIN; SELECT pg_advisory_xact_lock(hashtextextended('" + audience + "', 437126));\n");
  let responses;
  try {
    await waitForSql("SELECT count(*) FROM pg_stat_activity WHERE application_name='login_race_gate' " +
      "AND state='idle in transaction'", '1');
    responses = Promise.allSettled([submit(a, attempt), submit(b, attempt)]);
    await waitForSql("SELECT count(DISTINCT client_addr) FROM pg_stat_activity WHERE usename='login_host' " +
      "AND wait_event='advisory'", '2');
  } finally {
    gate.stdin.end('COMMIT;\n');
    assert.equal((await exited)[0], 0);
  }
  const results = (await responses).map(result => {
    if (result.status === 'rejected') throw result.reason;
    return result.value;
  });
  assert.deepEqual(results.map(r => r.status).sort(), [200, 401]);
  const { access_token } = await results.find(r => r.ok).json();
  await checkBoth(access_token, 200);
  assert.equal(count(), before + 1);
  assert.equal(sql('SELECT count(*) FROM pqc_login.attempts WHERE ' + hashPredicate(attempt.ticket)), '0');
  assert.equal((await submit(b, attempt)).status, 401);
  assert.equal(count(), before + 1);
}

try {
  await writeFile(record, JSON.stringify({ account, public_key: signer.publicKey.toString('hex') }));
  compose(['build', a], { stdio: 'inherit' });
  compose(['up', '-d', '--wait', 'db']);
  sql(await readFile(new URL('../../login/sessions.sql', import.meta.url), 'utf8'));
  sql("CREATE ROLE login_host LOGIN PASSWORD 'isolated-test'; GRANT USAGE ON SCHEMA pqc_login TO login_host; " +
      'GRANT SELECT, INSERT, DELETE ON pqc_login.sessions, pqc_login.attempts TO login_host;');
  compose(['up', '-d', '--no-build', a, b]);
  await Promise.all([ready(a), ready(b)]);
  // Use an expired issuance fixture with a matching, otherwise valid signature.
  const expired = await signedAttempt(a);
  const expiredWhere = ' WHERE ' + hashPredicate(expired.ticket);
  const issued = Number(sql('UPDATE pqc_login.attempts SET issued_at = ' +
    'floor(extract(epoch FROM clock_timestamp()))::bigint - 120' + expiredWhere + ' RETURNING issued_at'));
  expired.challenge.issued_at = issued;
  expired.challenge.expires_at = issued + 120;
  expired.proof = await signer.respondAsync(Buffer.from(JSON.stringify(expired.challenge)), account, audience);
  assert.equal((await submit(b, expired)).status, 401);
  assert.equal(sql('SELECT count(*) FROM pqc_login.sessions'), '0');
  const before = sql('SELECT clock_timestamp()');
  const first = await issue(a, b);
  const second = await issue(b, a);
  console.log('Each host verified a challenge issued by the other host.');
  const pending = await signedAttempt(a);
  await checkBoth(first, 200);
  assert.equal(sql("SELECT count(DISTINCT client_addr) FROM pg_stat_activity WHERE usename = 'login_host'"), '2');
  const deadline = sql('SELECT expires_at ' + stored(first));
  assert.ok(deadline);
  assert.equal(sql("SELECT expires_at BETWEEN '" + before + "'::timestamptz + interval '900 seconds' " +
    "AND clock_timestamp() + interval '900 seconds' " + stored(first)), 't');

  compose(['restart', a, b]);
  await Promise.all([ready(a), ready(b)]);
  await checkBoth(first, 200);
  await checkBoth(second, 200);
  const other = await signedAttempt(b);
  assert.equal((await submit(b, { ticket: other.ticket, proof: pending.proof })).status, 401);
  const invalid = JSON.parse(pending.proof);
  invalid.signature[invalid.signature.length - 1] ^= 1;
  assert.equal((await submit(b, { ticket: pending.ticket, proof: JSON.stringify(invalid) })).status, 401);
  // Simulate a failed session write; a fresh request can still use the original valid proof.
  sql('REVOKE INSERT ON pqc_login.sessions FROM login_host');
  assert.equal((await submit(b, pending)).status, 503);
  sql('GRANT INSERT ON pqc_login.sessions TO login_host');
  assert.equal(sql('SELECT count(*) FROM pqc_login.attempts WHERE ' + hashPredicate(pending.ticket)), '1');
  await race(pending);
  console.log('Two verified responses raced across hosts: HTTP 200 and 401, one new session row.');
  assert.equal(sql('SELECT expires_at ' + stored(first)), deadline);
  console.log('Both restarted hosts accepted the original tokens with the original deadline.');

  for (const [host, token] of [[b, first], [a, second]]) {
    assert.equal((await call(host, '/logout', token)).status, 204);
    await checkBoth(token, 401);
    assert.equal(sql('SELECT count(*) ' + stored(token)), '0');
    if (token === first) await checkBoth(second, 200);
  }
  console.log('Logout in either direction revoked only that session on both hosts.');

  const concurrent = await issue(a);
  const logouts = await Promise.all([a, b].map(host => call(host, '/logout', concurrent)));
  assert.deepEqual(logouts.map(res => res.status).sort(), [204, 401]);
  await checkBoth(concurrent, 401);

  const expiring = await issue(a);
  const where = 'WHERE ' + hashPredicate(expiring);
  sql("UPDATE pqc_login.sessions SET audience = 'https://other.example.test' " + where);
  await checkBoth(expiring, 401);
  assert.equal((await call(b, '/logout', expiring)).status, 401);
  sql("UPDATE pqc_login.sessions SET audience = '" + audience + "' " + where);
  await checkBoth(expiring, 200);
  sql('REVOKE SELECT ON pqc_login.sessions FROM login_host');
  await checkBoth(expiring, 503);
  sql('GRANT SELECT ON pqc_login.sessions TO login_host');
  await checkBoth(expiring, 200);
  sql("UPDATE pqc_login.sessions SET expires_at = clock_timestamp() + interval '3 seconds' " + where);
  await checkBoth(expiring, 200);
  sql('SELECT pg_sleep(greatest(0, extract(epoch FROM expires_at - clock_timestamp()))::double precision) ' + stored(expiring));
  await checkBoth(expiring, 401);
  assert.equal((await call(b, '/logout', expiring)).status, 401);
  console.log('Both hosts rejected expired sessions and failed closed when the database denied reads.');
} finally {
  try { compose(['down', '--volumes', '--remove-orphans']); }
  finally { await rm(directory, { recursive: true, force: true }); }
}
