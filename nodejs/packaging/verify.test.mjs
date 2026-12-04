import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { verifyArchive } from './verify.mjs';

test('digest errors reject the candidate before npm runs', t => {
  const dir = mkdtempSync(join(tmpdir(), 'pqc digest test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const candidate = join(dir, 'candidate.tgz');
  writeFileSync(candidate, 'different bytes');
  assert.throws(() => verifyArchive(candidate, ''), /64 hexadecimal/);
  assert.throws(() => verifyArchive(candidate, '0'.repeat(64)), /SHA-256 mismatch/);
});

test('a linked CLI reports a missing archive instead of silently succeeding', t => {
  const dir = mkdtempSync(join(tmpdir(), 'pqc cli test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const alias = join(dir, 'linked packaging');
  symlinkSync(fileURLToPath(new URL('.', import.meta.url)), alias, 'junction');
  const result = spawnSync(process.execPath, [join(alias, 'verify.mjs'), join(dir, 'missing.tgz')], { encoding: 'utf8' });
  assert.ifError(result.error);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /ENOENT/);
});
