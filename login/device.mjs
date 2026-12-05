import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import pqc from '../nodejs/index.cjs';

const { Signer, signerKeyId } = pqc;

function serviceOrigin(value) {
  const url = new URL(value);
  const local = url.protocol === 'http:' && url.hostname === '127.0.0.1';
  if (value !== url.origin || (!local && url.protocol !== 'https:')) {
    throw new Error('Expected an HTTPS origin or http://127.0.0.1[:port]');
  }
  return url.origin;
}

export async function initialize(directory, account, origin) {
  serviceOrigin(origin);
  if (!account || Buffer.byteLength(account) > 255 || /\p{Cc}/u.test(account)) {
    throw new Error('Invalid account');
  }
  const signer = Signer.generate();
  // Exclusive directory creation also prevents overwriting an enrolled device.
  await mkdir(directory, { mode: 0o700 });
  const seed = signer.exportSeed();
  try {
    await writeFile(join(directory, 'device.seed'), seed, { flag: 'wx', mode: 0o600 });
  } finally {
    seed.fill(0);
  }
  const save = (name, record) => writeFile(join(directory, name), JSON.stringify(record) + '\n',
    { flag: 'wx', mode: 0o600 });
  await save('profile.json', { account, origin });
  await save('enrollment.json', { account, public_key: signer.publicKey.toString('hex') });
}

async function request(origin, path, method, token, body) {
  const headers = {};
  if (token) headers.authorization = 'Bearer ' + token;
  if (body) headers['content-type'] = 'application/json';
  const response = await fetch(origin + path, {
    method, headers, body, redirect: 'error', signal: AbortSignal.timeout(10000),
  });
  if (!response.ok) throw new Error(method + ' ' + path + ' (HTTP ' + response.status + ')');
  return response;
}

async function loadDevice(directory) {
  const profile = JSON.parse(await readFile(join(directory, 'profile.json'), 'utf8'));
  const origin = serviceOrigin(profile.origin);
  const seed = await readFile(join(directory, 'device.seed'));
  try {
    return { account: profile.account, origin, signer: Signer.fromSeed(seed) };
  } finally {
    seed.fill(0);
  }
}

export async function login(directory) {
  const { account, origin, signer } = await loadDevice(directory);
  const challenge = await request(origin, '/login/challenge', 'POST', null, JSON.stringify({
    account, key_id: [...signerKeyId(signer.publicKey)],
  }));
  const attempt = challenge.headers.get('x-login-attempt');
  if (!/^[0-9a-f]{64}$/.test(attempt)) throw new Error('Invalid login attempt');
  const response = await signer.respondAsync(Buffer.from(await challenge.arrayBuffer()), account, origin);
  const grant = await (await request(origin, '/login/verify', 'POST', attempt, response)).json();
  if (!/^[0-9a-f]{64}$/.test(grant.access_token)) throw new Error('Invalid access token');
  return {
    async me() { return (await request(origin, '/me', 'GET', grant.access_token)).json(); },
    async logout() { await request(origin, '/logout', 'POST', grant.access_token); },
  };
}

async function main([command, directory, account, origin, ...extra]) {
  if (command === 'init' && directory && account && origin && !extra.length) {
    await initialize(directory, account, origin);
    console.log(join(directory, 'enrollment.json'));
  } else if (command === 'fingerprint' && directory && account === undefined) {
    const device = await loadDevice(directory);
    console.log(JSON.stringify({ account: device.account, origin: device.origin,
      key_id: signerKeyId(device.signer.publicKey).toString('hex') }));
  } else if (command === 'login' && directory && !account) {
    const session = await login(directory);
    try {
      console.log(JSON.stringify(await session.me()));
      const lines = createInterface({ input: process.stdin, output: process.stdout });
      if (process.stdin.isTTY) console.log('me | logout');
      for await (const line of lines) {
        if (line.trim() === 'logout') break;
        if (line.trim() === 'me') console.log(JSON.stringify(await session.me()));
        else console.log('me | logout');
      }
    } finally {
      await session.logout();
    }
  } else {
    throw new Error('device.mjs init DIR ACCOUNT ORIGIN | fingerprint DIR | login DIR');
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv.slice(2)).catch(error => { console.error(error.message); process.exitCode = 1; });
}
