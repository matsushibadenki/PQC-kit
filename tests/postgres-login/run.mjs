// Starts a fresh database and two independent login hosts on random loopback ports.
import assert from 'node:assert/strict';
import { execFile, execFileSync, spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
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
const env = { ...process.env, PQC_TEST_SUBNET: subnet };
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
function challengeFor(host, device, owner = account) {
  return call(host, '/login/challenge', null, JSON.stringify({
    account: owner, key_id: [...pqc.signerKeyId(device.publicKey)],
  }));
}
async function signedAttempt(host, device = signer, owner = account) {
  const challenge = await challengeFor(host, device, owner);
  assert.equal(challenge.status, 200);
  const bytes = Buffer.from(await challenge.arrayBuffer());
  const proof = await device.respondAsync(bytes, owner, audience);
  return { ticket: challenge.headers.get('x-login-attempt'), proof, challenge: JSON.parse(bytes) };
}
function submit(host, { ticket, proof }) {
  return call(host, '/login/verify', ticket, proof);
}
async function issue(host, verifier = host, device = signer, owner = account) {
  const grant = await submit(verifier, await signedAttempt(host, device, owner));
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

async function withGrantGate(whileLocked) {
  const gate = spawn('docker', [...composeArgs, 'exec', '-T', 'db', 'psql', '-Xq', '-U', 'postgres',
    '-v', 'ON_ERROR_STOP=1'], { env, stdio: ['pipe', 'ignore', 'inherit'] });
  const exited = once(gate, 'exit');
  gate.stdin.write("SET application_name='login_race_gate'; SET idle_in_transaction_session_timeout='25s'; " +
    "BEGIN; SELECT pg_advisory_xact_lock(hashtextextended('" + audience + "', 437126));\n");
  try {
    await waitForSql("SELECT count(*) FROM pg_stat_activity WHERE application_name='login_race_gate' " +
      "AND state='idle in transaction'", '1');
    await whileLocked();
  } finally {
    gate.stdin.end('COMMIT;\n');
    assert.equal((await exited)[0], 0);
  }
}

async function race(attempt) {
  const count = () => Number(sql('SELECT count(*) FROM pqc_login.sessions'));
  const before = count();
  let responses;
  await withGrantGate(async () => {
    responses = Promise.allSettled([submit(a, attempt), submit(b, attempt)]);
    await waitForSql("SELECT count(DISTINCT client_addr) FROM pg_stat_activity WHERE usename='login_host' " +
      "AND wait_event='advisory'", '2');
  });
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

const auditColumns = '(audience, account, action, old_key_id, new_key_id)';
function operatorArgs(host, args, service) {
  return ['exec', '-T', '-e', 'PQC_LOGIN_DATABASE_URL=postgres://login_operator:isolated-test@db/postgres?sslmode=disable',
    '-e', 'PQC_LOGIN_AUDIENCE=' + service, host, 'pqc-login', ...args];
}
function operator(host, args, service = audience) {
  return compose(operatorArgs(host, args, service));
}

async function changeDuringVerification(pending, commandArgs) {
  let change;
  let proofs;
  await withGrantGate(async () => {
    const args = operatorArgs(a, commandArgs, audience);
    const command = spawn('docker', [...composeArgs, ...args], { env, stdio: ['ignore', 'ignore', 'inherit'] });
    change = once(command, 'exit');
    // Queue the registry change first. Both hosts can still read the challenge and verify its signature.
    await waitForSql("SELECT count(*) FROM pg_stat_activity WHERE usename='login_operator' AND wait_event='advisory'", '1');
    proofs = Promise.allSettled([submit(a, pending), submit(b, pending)]);
    await waitForSql("SELECT count(DISTINCT client_addr) FROM pg_stat_activity WHERE usename='login_host' AND wait_event='advisory'", '2');
  });
  assert.equal((await change)[0], 0);
  for (const result of await proofs) {
    if (result.status === 'rejected') throw result.reason;
    assert.equal(result.value.status, 401);
  }
}

async function copyRecord(host, name, device, owner = account) {
  const local = join(directory, name);
  const remote = '/tmp/' + name;
  await writeFile(local, JSON.stringify({ account: owner, public_key: device.publicKey.toString('hex') }));
  compose(['cp', local, host + ':' + remote]);
  return remote;
}

async function checkRevocation() {
  const other = pqc.Signer.generate();
  operator(b, ['enroll', await copyRecord(b, 'other.json', other)]);
  const retained = await issue(a, b, other);
  const active = await Promise.all([issue(a, b), issue(b, a)]);
  const pending = await Promise.all([signedAttempt(a), signedAttempt(b)]);
  await changeDuringVerification(pending[0], ['revoke', account, pqc.signerKeyId(signer.publicKey).toString('hex')]);
  const deviceScope = " WHERE audience='" + audience + "' AND account='alice' AND key_id=decode('" +
    pqc.signerKeyId(signer.publicKey).toString('hex') + "','hex')";
  for (const table of ['enrollments', 'attempts', 'sessions']) {
    assert.equal(sql('SELECT count(*) FROM pqc_login.' + table + deviceScope), '0');
  }
  for (const host of [a, b]) {
    assert.equal((await challengeFor(host, signer)).status, 401);
    for (const attempt of pending) assert.equal((await submit(host, attempt)).status, 401);
    for (const token of active) assert.equal((await call(host, '/me', token)).status, 401);
  }
  await checkBoth(retained, 200);
  await checkBoth(await issue(b, a, other), 200);
  console.log('Revocation on host A rejected new logins, outstanding proofs and active sessions on both running hosts.');
  operator(a, ['enroll', '/tmp/device.json']);
  await checkBoth(await issue(b, a), 200);
  for (const token of active) await checkBoth(token, 401);
  for (const attempt of pending) assert.equal((await submit(b, attempt)).status, 401);
  console.log('Another key on the same account stayed active. Re-enrollment did not revive old proofs or tokens.');
}

async function checkRotation() {
  const oldId = pqc.signerKeyId(signer.publicKey).toString('hex');
  const replacement = pqc.Signer.generate();
  const newRecord = await copyRecord(a, 'replacement.json', replacement);
  const newId = pqc.signerKeyId(replacement.publicKey).toString('hex');
  const rotate = ['rotate', account, oldId, newRecord, '--confirm', account, audience, newId];
  const sibling = pqc.Signer.generate();
  const siblingFile = await copyRecord(a, 'sibling.json', sibling);
  operator(a, ['enroll', siblingFile]);
  const siblingSession = await issue(b, a, sibling);
  const oldSessions = await Promise.all([issue(a, b), issue(b, a)]);
  const pending = await Promise.all([signedAttempt(a), signedAttempt(b)]);
  for (const host of [a, b]) assert.equal((await challengeFor(host, replacement)).status, 401);

  // Force a replacement conflict after the old row's cascading delete. The whole change must roll back.
  assert.throws(() => operator(a, [...rotate.slice(0, -1), oldId]), /device confirmation mismatch/);
  assert.throws(() => operator(a, ['rotate', account, oldId, siblingFile]), /replacement key already exists/);
  for (const token of oldSessions) await checkBoth(token, 200);
  assert.equal((await submit(b, pending[0])).status, 200);
  const saved = await signedAttempt(a);

  await changeDuringVerification(pending[1], rotate);
  for (const host of [a, b]) {
    assert.equal((await challengeFor(host, signer)).status, 401);
    assert.equal((await submit(host, saved)).status, 401);
  }
  for (const token of oldSessions) await checkBoth(token, 401);
  await checkBoth(await issue(a, b, replacement), 200);
  await checkBoth(await issue(b, a, replacement), 200);
  await checkBoth(siblingSession, 200);
  assert.throws(() => operator(a, rotate), /old key is not enrolled/);
  console.log('Rotation on A enabled fresh logins with the new key on both hosts and invalidated old proofs and sessions.');
}

async function checkConcurrentRotations() {
  const old = pqc.Signer.generate();
  const oldId = operator(a, ['enroll', await copyRecord(a, 'race-old.json', old)]);
  const hosts = [a, b];
  const sessions = await Promise.all(hosts.map(host => issue(host, host, old)));
  const pending = await Promise.all(hosts.map(host => signedAttempt(host, old)));
  const candidates = await Promise.all(hosts.map(async host => {
    const key = pqc.Signer.generate();
    return { key, id: pqc.signerKeyId(key.publicKey).toString('hex'),
      file: await copyRecord(host, host + '-candidate.json', key) };
  }));

  const run = promisify(execFile);
  let rotations;
  await withGrantGate(async () => {
    rotations = Promise.allSettled(hosts.map((host, i) => {
      const args = operatorArgs(host, ['rotate', account, oldId, candidates[i].file], audience);
      return run('docker', [...composeArgs, ...args], { env, encoding: 'utf8', timeout: 20000 });
    }));
    // One operator holds the admission lock and waits at the grant gate.
    // The other must contend for the admission lock before either command can commit.
    await waitForSql("SELECT count(DISTINCT client_addr) FROM pg_stat_activity " +
      "WHERE usename='login_operator' AND wait_event='advisory'", '2');
  });
  const results = await rotations;
  assert.deepEqual(results.map(r => r.status).sort(), ['fulfilled', 'rejected']);
  const win = results.findIndex(r => r.status === 'fulfilled');
  const lose = 1 - win;
  const winner = candidates[win];
  assert.equal(results[win].value.stdout.trim(), winner.id);
  assert.equal(results[lose].reason.code, 1);
  assert.match(results[lose].reason.stderr, /old key is not enrolled/);

  const ids = [oldId, ...candidates.map(c => c.id)].map(id => "decode('" + id + "','hex')");
  assert.equal(sql("SELECT encode(key_id,'hex') FROM pqc_login.enrollments WHERE audience='" + audience +
    "' AND account='alice' AND key_id IN (" + ids.join(',') + ")"), winner.id);

  for (const host of hosts) {
    await checkBoth(await issue(host, host, winner.key), 200);
    assert.equal((await challengeFor(host, candidates[lose].key)).status, 401);
    assert.equal((await challengeFor(host, old)).status, 401);
    for (const proof of pending) assert.equal((await submit(host, proof)).status, 401);
  }
  for (const token of sessions) await checkBoth(token, 401);
  console.log('Concurrent rotations: ' + hosts[win] + ' succeeded and ' + hosts[lose] +
    ' rejected the stale old key. Both live hosts accepted only the winning candidate and rejected old proofs and sessions.');
}

async function checkAccountRateLimit(otherDevice) {
  const owner = 'rate-limited';
  const devices = [pqc.Signer.generate(), pqc.Signer.generate()];
  for (const [i, key] of devices.entries()) {
    operator(a, ['enroll', await copyRecord(a, 'limited-' + i + '.json', key, owner)]);
  }
  sql("UPDATE pqc_login.account_rate_policy SET request_limit=6, window_seconds=10 WHERE audience='" + audience + "'");
  const hosts = [a, b];
  const attempts = await Promise.all(hosts.map((host, i) => signedAttempt(host, devices[i], owner)));
  assert.equal((await challengeFor(a, otherDevice, owner)).status, 401);
  const invalid = JSON.parse(attempts[0].proof);
  invalid.signature[6] ^= 1;
  for (const host of hosts) {
    assert.equal((await submit(host, { ...attempts[0], proof: JSON.stringify(invalid) })).status, 401);
  }
  assert.equal((await submit(a, { ...attempts[0], proof: attempts[1].proof })).status, 401);
  // Two valid proofs on different hosts compete for the sixth and final request.
  const final = await Promise.all([submit(b, attempts[0]), submit(a, attempts[1])]);
  assert.deepEqual(final.map(r => r.status).sort(), [200, 429]);
  const remaining = attempts[final.findIndex(r => r.status === 429)];
  const where = " WHERE audience='" + audience + "' AND account='rate-limited'";
  const deadline = sql('SELECT expires_at FROM pqc_login.account_rate_windows' + where);
  for (const host of hosts) {
    assert.equal((await challengeFor(host, devices[0], owner)).status, 429);
    assert.equal((await submit(host, remaining)).status, 429);
    assert.equal((await challengeFor(host, otherDevice, owner)).status, 401);
  }
  assert.equal(sql('SELECT requests FROM pqc_login.account_rate_windows' + where), '6');
  assert.equal(sql('SELECT expires_at FROM pqc_login.account_rate_windows' + where), deadline);
  const otherToken = await issue(b, a, otherDevice, 'neighbor');
  assert.deepEqual(await (await call(b, '/me', otherToken)).json(), { account: 'neighbor' });
  sql('SELECT pg_sleep(greatest(0, extract(epoch FROM expires_at - clock_timestamp()))::double precision) ' +
    'FROM pqc_login.account_rate_windows' + where);
  assert.equal((await submit(b, remaining)).status, 200);
  const fresh = await issue(a, b, devices[0], owner);
  assert.deepEqual(await (await call(a, '/me', fresh)).json(), { account: owner });
  console.log('Shared account budget: one of two final proofs admitted, both hosts returned 429, neighbor logged in, then the limited account logged in after expiry.');
}

async function checkProxyRateLimit(otherDevice) {
  compose(['up', '-d', 'proxy']);
  await ready('proxy');
  // Neither request can consume an account budget. Any 429 here is from the proxy.
  const unknown = JSON.stringify({ account: 'unregistered', key_id: Array(32).fill(0) });
  const burst = await Promise.all(Array.from({ length: 24 }, (_, i) => {
    const path = i % 2 ? '/login/challenge' : '/login/verify';
    return fetch(address.get('proxy') + path, { method: 'POST', body: unknown,
      headers: { 'content-type': 'application/json', 'x-forwarded-for': '192.0.2.' + (i + 1) },
      signal: AbortSignal.timeout(10000) });
  }));
  for (const path of ['/login/challenge', '/login/verify']) {
    assert.ok(burst.some(r => new URL(r.url).pathname === path && r.status === 429));
  }
  assert.ok(burst.some(r => r.status === 401));
  assert.ok(burst.every(r => [401, 429].includes(r.status)));
  assert.equal((await call('proxy', '/me')).status, 401);
  // A second socket peer can still reach the same listener using its loopback interface.
  compose(['exec', '-T', 'proxy', 'wget', '-q', '-O', '/dev/null', '--header', 'Content-Type: application/json',
    '--post-data', JSON.stringify({ account: 'neighbor', key_id: [...pqc.signerKeyId(otherDevice.publicKey)] }),
    'http://127.0.0.1:8787/login/challenge']);
  await delay(3000); // Drain the five-request burst at two requests per second.
  const token = await issue('proxy', 'proxy', otherDevice, 'neighbor');
  assert.deepEqual(await (await call('proxy', '/me', token)).json(), { account: 'neighbor' });
  console.log('Proxy IP budget: both login routes returned 429 for one peer, a second peer was admitted, and login recovered after refill.');
}

async function checkAudit(neighbor) {
  compose(['up', '-d', 'proxy']);
  await ready('proxy');
  const owner = 'audit-device';
  const key = pqc.Signer.generate();
  const replacement = pqc.Signer.generate();
  const registering = ['enroll', await copyRecord(a, 'audit-device.json', key, owner)];
  const oldId = operator(a, registering);
  assert.equal(operator(a, registering), oldId);
  const pending = await signedAttempt('proxy', key, owner);
  const invalid = JSON.parse(pending.proof);
  invalid.signature[6] ^= 1;
  const bad = { ...pending, proof: JSON.stringify(invalid) };
  const streak = () => Number(sql("SELECT consecutive FROM pqc_login.login_failures WHERE audience='" +
    audience + "' AND account='audit-device'"));
  const failures = await Promise.all([a, b, a, b].map(host => submit(host, bad)));
  assert.deepEqual(failures.map(r => r.status), [401, 401, 401, 401]);
  assert.equal(streak(), 4);
  const wrongNonce = JSON.parse(pending.proof);
  wrongNonce.nonce[0] ^= 1;
  assert.equal((await submit('proxy', { ...pending, proof: JSON.stringify(wrongNonce) })).status, 401);
  operator(b, ['enroll', await copyRecord(b, 'audit-neighbor.json', neighbor, 'audit-neighbor')]);
  await issue(b, a, neighbor, 'audit-neighbor');
  assert.equal((await submit(a, { ...bad, ticket: '00'.repeat(32) })).status, 401);
  assert.equal((await challengeFor(b, key, 'unregistered')).status, 401);
  assert.equal(streak(), 5);
  assert.equal(sql("SELECT count(*) FROM pqc_login.login_failures WHERE account='unregistered'"), '0');
  const aggregate = sql('SELECT row_to_json(f) FROM pqc_login.login_failures f');
  compose(['restart', b]);
  await ready(b);
  sql('REVOKE INSERT ON pqc_login.sessions FROM login_host');
  assert.equal((await submit(b, pending)).status, 503);
  sql('GRANT INSERT ON pqc_login.sessions TO login_host');
  assert.equal(streak(), 5);
  const grant = await submit('proxy', pending);
  assert.equal(grant.status, 200);
  const token = (await grant.json()).access_token;
  assert.deepEqual(await (await call('proxy', '/me', token)).json(), { account: owner });
  assert.equal((await submit(a, bad)).status, 401);
  assert.equal(streak(), 0);
  const next = await signedAttempt(b, key, owner);
  assert.equal((await submit(a, { ...next, proof: bad.proof })).status, 401);
  assert.equal(streak(), 1);
  const rotate = ['rotate', owner, oldId, await copyRecord(b, 'audit-next.json', replacement, owner)];
  sql('REVOKE INSERT ' + auditColumns + ' ON pqc_login.device_audit FROM login_operator');
  assert.throws(() => operator(b, rotate), /registry database operation failed \(SQLSTATE 42501\)/);
  assert.equal((await call(a, '/me', token)).status, 200);
  sql('GRANT INSERT ' + auditColumns + ' ON pqc_login.device_audit TO login_operator');
  const newId = operator(b, rotate);
  operator(a, ['revoke', owner, newId]);
  operator(a, ['revoke', owner, newId]);
  const events = sql("SELECT row_to_json(e) FROM pqc_login.device_audit e WHERE account='audit-device' ORDER BY event_id");
  const rows = events.split('\n').map(JSON.parse);
  assert.deepEqual(rows.map(r => [r.action, r.old_key_id?.slice(2), r.new_key_id?.slice(2)]), [
    ['enroll', undefined, oldId], ['rotate', oldId, newId], ['revoke', newId, undefined],
  ]);
  assert.ok(rows.every(r => r.audience === audience && r.actor === 'login_operator' && Date.parse(r.occurred_at)));
  assert.equal(sql("SELECT has_table_privilege('login_operator','pqc_login.device_audit','UPDATE') " +
    "OR has_table_privilege('login_operator','pqc_login.device_audit','DELETE') " +
    "OR has_any_column_privilege('login_host','pqc_login.device_audit','INSERT')"), 'f');

  // Read stdout AND stderr, including DB error logs. Never print a sentinel on test failure.
  const { stdout, stderr } = await promisify(execFile)('docker',
    [...composeArgs, 'logs', '--no-color', a, b, 'proxy', 'db'], { env });
  const logs = stdout + stderr;
  for (const service of [a, b, 'proxy', 'db']) assert.ok(logs.includes(service + '-1'));
  const captured = (logs + aggregate + sql('SELECT row_to_json(e) FROM pqc_login.device_audit e')).replace(/\s/g, '');
  const forbidden = [pending.ticket, token, ...[pending.ticket, token].map(value =>
    createHash('sha256').update(Buffer.from(value, 'hex')).digest('hex'))];
  for (const bytes of [pending.challenge.nonce, JSON.parse(pending.proof).signature, invalid.signature]) {
    for (const sample of [bytes, bytes.slice(0, 16), bytes.slice(-16)]) {
      forbidden.push(sample.join(','), Buffer.from(sample).toString('hex'), Buffer.from(sample).toString('base64'));
    }
  }
  forbidden.push('"access_token":', '"nonce":', '"signature":');
  assert.ok(forbidden.every(value => !captured.includes(value)), 'Credential material present in audit or service logs');
  console.log('Three committed key changes audited. Concurrent failures across hosts counted to five; only a committed login reset the streak. Credential sentinels absent from audit, host, proxy and DB logs.');
}

try {
  await writeFile(record, JSON.stringify({ account, public_key: signer.publicKey.toString('hex') }));
  compose(['build', a], { stdio: 'inherit' });
  compose(['up', '-d', '--wait', 'db']);
  const schema = await readFile(new URL('../../login/sessions.sql', import.meta.url), 'utf8');
  sql(schema);
  // Simulate a pre-registry database with a valid, previously issued session.
  const legacy = 'a5'.repeat(32);
  const digest = createHash('sha256').update(Buffer.from(legacy, 'hex')).digest('hex');
  const keyId = pqc.signerKeyId(signer.publicKey).toString('hex');
  sql("ALTER TABLE pqc_login.sessions DROP CONSTRAINT enrolled_device; " +
      "ALTER TABLE pqc_login.attempts DROP CONSTRAINT enrolled_device; DROP TABLE pqc_login.enrollments; " +
      "INSERT INTO pqc_login.sessions VALUES ('" + audience + "',decode('" + digest + "','hex'),'alice',decode('" +
      keyId + "','hex'),clock_timestamp()+interval '15 minutes')");
  sql(schema);
  sql(schema);
  sql("CREATE ROLE login_host LOGIN PASSWORD 'isolated-test'; GRANT USAGE ON SCHEMA pqc_login TO login_host; " +
      "CREATE ROLE login_operator LOGIN PASSWORD 'isolated-test'; GRANT USAGE ON SCHEMA pqc_login TO login_operator; " +
      'GRANT SELECT, INSERT, UPDATE(public_key), DELETE ON pqc_login.enrollments TO login_operator; ' +
      'GRANT INSERT ' + auditColumns + ' ON pqc_login.device_audit TO login_operator; ' +
      'GRANT SELECT, INSERT, UPDATE(consecutive, last_failed_at), DELETE ON pqc_login.login_failures TO login_host; ' +
      'GRANT SELECT ON pqc_login.enrollments, pqc_login.account_rate_policy TO login_host; ' +
      'GRANT SELECT, INSERT, UPDATE, DELETE ON pqc_login.account_rate_windows TO login_host; ' +
      'GRANT SELECT, INSERT, DELETE ON pqc_login.sessions, pqc_login.attempts TO login_host;');
  // Keep the pre-existing lifecycle and replay tests independent of the rate-limit boundary test.
  sql("INSERT INTO pqc_login.account_rate_policy VALUES ('" + audience + "', 180, 60)");
  compose(['up', '-d', '--no-build', a, b]);
  await Promise.all([ready(a), ready(b)]);
  await checkBoth(legacy, 401);
  compose(['cp', record, a + ':/tmp/device.json']);
  const confirmEnrollment = ['enroll', '/tmp/device.json', '--confirm'];
  for (const tuple of [['bob', audience, keyId], [account, 'https://other.example.test', keyId],
    [account, audience, '00'.repeat(32)]]) {
    assert.throws(() => operator(a, [...confirmEnrollment, ...tuple]), /device confirmation mismatch/);
    await checkBoth(legacy, 401);
  }
  assert.equal(operator(a, [...confirmEnrollment, account, audience, keyId]), keyId);
  await checkBoth(legacy, 200);
  assert.equal((await call(b, '/logout', legacy)).status, 204);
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
  operator(a, ['enroll', '/tmp/device.json'], 'https://other.example.test');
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
  await checkRevocation();
  await checkRotation();
  await checkConcurrentRotations();
  const neighbor = pqc.Signer.generate();
  operator(b, ['enroll', await copyRecord(b, 'neighbor.json', neighbor, 'neighbor')]);
  await checkAudit(neighbor);
  await checkAccountRateLimit(neighbor);
  await checkProxyRateLimit(neighbor);
} finally {
  try { compose(['down', '--volumes', '--remove-orphans']); }
  finally { await rm(directory, { recursive: true, force: true }); }
}
