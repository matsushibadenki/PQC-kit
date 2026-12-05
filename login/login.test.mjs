import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { text } from 'node:stream/consumers';
import { test } from 'node:test';
import { initialize, login } from './device.mjs';
import pqc from '../nodejs/index.cjs';

async function launch(t, devices, port = '0') {
  const binary = resolve(process.env.CARGO_TARGET_DIR || 'target', 'debug', 'pqc-login');
  const server = spawn(binary, devices.map(dir => join(dir, 'enrollment.json')), {
    env: { ...process.env, PQC_LOGIN_PORT: port, PQC_LOGIN_AUDIENCE: undefined,
      PQC_LOGIN_DATABASE_URL: undefined, PQC_LOGIN_BIND: undefined },
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const exited = once(server, 'exit');
  const stop = async () => { server.kill(); await exited; };
  t.after(stop);
  const lines = createInterface({ input: server.stdout });
  const [line] = await Promise.race([
    once(lines, 'line'), exited.then(() => { throw new Error('Server exited before startup'); }),
  ]);
  const origin = /^Listening on (http:\/\/127\.0\.0\.1:\d+)$/.exec(line)[1];
  return { origin, stop };
}

test('enrolled devices log in over HTTP and receive isolated, revocable sessions', { timeout: 20000 }, async t => {
  const dir = await mkdtemp(join(tmpdir(), 'pqc-login-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const alice = join(dir, 'alice');
  const bob = join(dir, 'bob');
  const initialOrigin = 'http://127.0.0.1';
  await initialize(alice, 'alice', initialOrigin);
  await initialize(bob, 'bob', initialOrigin);
  // The trusted display must still identify Alice's local signing key if the export is replaced.
  const aliceRecord = await readFile(join(alice, 'enrollment.json'));
  await writeFile(join(alice, 'enrollment.json'), await readFile(join(bob, 'enrollment.json')));
  const fingerprint = JSON.parse(execFileSync(process.execPath, ['login/device.mjs', 'fingerprint', alice]));
  assert.deepEqual(fingerprint, { account: 'alice', origin: initialOrigin,
    key_id: pqc.signerKeyId(Buffer.from(JSON.parse(aliceRecord).public_key, 'hex')).toString('hex') });
  await writeFile(join(alice, 'enrollment.json'), aliceRecord);
  await assert.rejects(initialize(alice, 'alice', initialOrigin), { code: 'EEXIST' });
  const { origin, stop } = await launch(t, [alice, bob]);
  for (const [directory, account] of [[alice, 'alice'], [bob, 'bob']]) {
    // Pin the origin selected by the OS for this test before signing.
    await writeFile(join(directory, 'profile.json'), JSON.stringify({ account, origin }));
  }
  const signer = pqc.Signer.fromSeed(await readFile(join(alice, 'device.seed')));
  const key_id = [...pqc.signerKeyId(signer.publicKey)];
  const call = (path, method, ticket, body) => fetch(origin + path, {
    method, body, headers: {
      ...(body && { 'content-type': 'application/json' }),
      ...(ticket && { authorization: 'Bearer ' + ticket }),
    },
  });
  const challenge = (account, id = key_id) => call('/login/challenge', 'POST', null, JSON.stringify({ account, key_id: id }));
  assert.equal((await call('/me', 'GET')).status, 401);
  assert.equal((await challenge('unknown')).status, 401);
  assert.equal((await challenge('bob')).status, 401);
  const startBody = JSON.stringify({ account: 'alice', key_id });
  assert.equal((await call('/login/challenge', 'POST', null, startBody.padEnd(2049))).status, 413);
  assert.equal((await call('/login/challenge', 'POST', null, startBody.padEnd(2048))).status, 200);
  const a = await challenge('alice');
  assert.equal(a.status, 200);
  assert.equal(a.headers.get('cache-control'), 'no-store');
  const bytes = Buffer.from(await a.arrayBuffer());
  const attempt = a.headers.get('x-login-attempt');
  await assert.rejects(signer.respondAsync(bytes, 'alice', 'https://other.example'));
  const response = (await signer.respondAsync(bytes, 'alice', origin)).toString('utf8');
  const verify = (ticket, body) => call('/login/verify', 'POST', ticket, body);
  assert.equal((await verify(null, 'invalid JSON')).status, 401);
  assert.equal((await verify(attempt, response.padEnd(16385))).status, 413);
  const other = (await challenge('alice')).headers.get('x-login-attempt');
  assert.equal((await verify(other, response)).status, 401);
  assert.equal((await call('/me', 'GET', attempt)).status, 401);
  for (const index of [6, 6 + 64]) {
    const altered = JSON.parse(response);
    altered.signature[index] ^= 1;
    assert.equal((await verify(attempt, JSON.stringify(altered))).status, 401);
  }
  const submissions = await Promise.all([verify(attempt, response.padEnd(16384)), verify(attempt, response.padEnd(16384))]);
  assert.deepEqual(submissions.map(r => r.status).sort(), [200, 401]);
  assert.equal((await verify(attempt, response)).status, 401);
  const grant = await submissions.find(r => r.ok).json();
  assert.equal(grant.expires_in, 900);
  assert.notEqual(grant.access_token, attempt);
  assert.deepEqual(await (await call('/me', 'GET', grant.access_token)).json(), { account: 'alice' });
  const second = await login(bob);
  assert.equal((await call('/logout', 'POST', grant.access_token)).status, 204);
  assert.equal((await call('/me', 'GET', grant.access_token)).status, 401);
  assert.deepEqual(await second.me(), { account: 'bob' });
  await second.logout();
  await assert.rejects(second.me(), /HTTP 401/);

  const cli = spawn(process.execPath, ['login/device.mjs', 'login', alice]);
  const exit = once(cli, 'exit');
  const output = text(cli.stdout);
  cli.stdin.end('me\nlogout\n');
  assert.equal((await exit)[0], 0);
  assert.deepEqual((await output).trim().split('\n').map(JSON.parse), [{ account: 'alice' }, { account: 'alice' }]);

  const oldSession = await login(alice);
  await stop();
  await launch(t, [alice], new URL(origin).port);
  await assert.rejects(oldSession.me(), /HTTP 401/);
  await assert.rejects(login(bob), /HTTP 401/);
  const renewed = await login(alice);
  assert.deepEqual(await renewed.me(), { account: 'alice' });
  await renewed.logout();
});
