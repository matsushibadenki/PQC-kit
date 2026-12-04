import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isEntryPoint } from './entrypoint.mjs';

export function runNpm(cwd, cache, args) {
  const cli = process.env.npm_execpath;
  if (!cli) throw new Error('Use the npm scripts pack:native or test:packed');
  return execFileSync(process.execPath, [cli, ...args, '--offline', '--ignore-scripts', '--no-audit',
    '--no-fund', '--cache', cache], { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
}

export function verifyArchive(archive, expectedSha256) {
  if (expectedSha256 !== undefined && !/^[0-9a-f]{64}$/i.test(expectedSha256)) {
    throw new Error('Expected SHA-256 must contain 64 hexadecimal characters');
  }
  const consumer = mkdtempSync(join(tmpdir(), 'pqc-node-consumer-'));
  try {
    const candidate = join(consumer, 'candidate.tgz');
    copyFileSync(archive, candidate);
    if (expectedSha256 !== undefined) {
      const digest = createHash('sha256').update(readFileSync(candidate)).digest('hex');
      if (digest !== expectedSha256.toLowerCase()) throw new Error('Archive SHA-256 mismatch');
    }
    writeFileSync(join(consumer, 'package.json'), '{"name":"pqc-consumer-test","version":"1.0.0","private":true}');
    runNpm(consumer, join(consumer, 'cache'), ['install', candidate]);
    copyFileSync(new URL('consumer.mjs', import.meta.url), join(consumer, 'check.mjs'));
    const fixtures = fileURLToPath(new URL('../../swift/Tests/PQCKitTests/Profile1/', import.meta.url));
    execFileSync(process.execPath, ['check.mjs', fixtures], { cwd: consumer, stdio: 'inherit' });
  } finally {
    rmSync(consumer, { recursive: true, force: true });
  }
}

if (isEntryPoint(import.meta.url)) {
  const [archive, option, digest] = process.argv.slice(2);
  if (!archive || !(process.argv.length === 3 || (process.argv.length === 5 && option === '--sha256'))) {
    throw new Error('Usage: npm run test:packed -- /path/to/package.tgz [--sha256 HEX]');
  }
  verifyArchive(archive, digest);
  if (process.env.PQC_CHECK_RECEIPT) {
    const { recordConsumer } = await import('./candidate.mjs');
    recordConsumer(archive, digest, process.env.PQC_ARTIFACT_ID, process.env.PQC_CHECK_RECEIPT);
  }
  console.log('Clean install and cryptographic checks passed.');
}
