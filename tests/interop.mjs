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
  const replyRecipient = kit.Recipient.generate();
  const signer = kit.Signer.generate();
  const message = Buffer.from([0, 255, ...Buffer.from('PQC · 鍵 · 密钥')]);
  for (const [name, bytes] of Object.entries({
    'message': message, 'recipient.seed': recipient.exportSeed(), 'reply.recipient.pub': replyRecipient.publicKey,
    'node.signer.seed': signer.exportSeed(), 'node.pub': signer.publicKey, 'node.id': kit.signerKeyId(signer.publicKey),
    'node.signature': signer.sign(message),
    'node.envelope': kit.seal(recipient.publicKey, message)
  })) writeFileSync(join(dir, name), bytes, { mode: 0o600 });
  execFileSync('swift', ['test', '--package-path', 'swift'], {
    cwd: root, stdio: 'inherit', env: { ...process.env, PQC_TEST_EXCHANGE: dir }
  });
  const read = name => readFileSync(join(dir, name));
  const expectedReply = Buffer.concat([Buffer.from([1]), message]);
  const publicKey = read('swift.pub');
  const signature = read('swift.signature');
  assert.deepEqual(replyRecipient.open(read('swift.envelope')), expectedReply);
  assert.notDeepEqual(publicKey, signer.publicKey, 'Swift must use its own signing key');
  assert.ok(kit.verify(publicKey, expectedReply, signature));
  assert.ok(new kit.VerifierKeyring([publicKey]).verify(read('swift.id'), expectedReply, signature));
  assert.equal(kit.verify(publicKey, message, signature), false);
  assert.deepEqual(kit.Signer.fromSeed(read('swift.signer.seed')).publicKey, publicKey);
  console.log('Swift ↔ Node.js/Rust: encryption and signatures passed in both directions.');
} finally {
  rmSync(dir, { recursive: true, force: true });
}
