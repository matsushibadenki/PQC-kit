// Exchange fresh binary artifacts between CryptoKit and the installed Node-API module.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import kit from '../nodejs/index.cjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const dir = mkdtempSync(join(tmpdir(), 'pqc-interop-'));
try {
  const recipient = kit.Recipient.generate();
  const signer = kit.Signer.generate();
  const message = Buffer.from([0, 255, ...Buffer.from('PQC · 鍵 · 密钥')]);
  for (const [name, bytes] of Object.entries({
    'message': message, 'recipient.seed': recipient.exportSeed(), 'recipient.pub': recipient.publicKey,
    'node.signer.seed': signer.exportSeed(), 'node.pub': signer.publicKey, 'node.signature': signer.sign(message),
    'node.envelope': kit.seal(recipient.publicKey, message)
  })) writeFileSync(join(dir, name), bytes, { mode: 0o600 });
  execFileSync('swift', ['test', '--package-path', 'swift'], {
    cwd: root, stdio: 'inherit', env: { ...process.env, PQC_TEST_EXCHANGE: dir }
  });
  const read = name => readFileSync(join(dir, name));
  assert.deepEqual(recipient.open(read('swift.envelope')), message);
  assert.ok(kit.verify(read('swift.pub'), message, read('swift.signature')));
  assert.deepEqual(kit.Signer.fromSeed(read('swift.signer.seed')).publicKey, read('swift.pub'));
  console.log('Swift ↔ Node.js/Rust: encryption and signatures passed in both directions.');
} finally {
  rmSync(dir, { recursive: true, force: true });
}
