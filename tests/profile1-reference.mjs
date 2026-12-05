// Rebuild the frozen test artifacts without loading any PQC Kit implementation.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createCipheriv, createHash, createPrivateKey, createPublicKey, hkdfSync, sign } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [corpus, mode] = process.argv.slice(2);
if (!corpus || (mode && mode !== '--write') || process.argv.length > 4) {
  throw new Error('Usage: node tests/profile1-reference.mjs path/to/test-vectors.json [--write]');
}
const sha256 = bytes => createHash('sha256').update(bytes).digest();
const input = readFileSync(corpus);
assert.equal(sha256(input).toString('hex'), 'a8726596f4c7629590f727b1bbeb483f6932292fbf5fd85c9cbb803190014f00');
const kat = JSON.parse(input)[0]; // X-Wing 0.1.1, first upstream known-answer vector.
const hex = value => Buffer.from(value, 'hex');
const plaintext = Buffer.concat([hex('00ff80'), Buffer.from('PQC · 鍵 · 密钥')]);
const nonce = hex('000102030405060708090a0b');
function envelopeForSuite(suite) {
  const header = Buffer.concat([hex('5051434501'), Buffer.from([suite]), sha256(hex(kat.pk)), hex(kat.ct), nonce]);
  const key = hkdfSync('sha384', hex(kat.ss), header, 'PQC-Kit/envelope/key', 32);
  const cipher = createCipheriv('aes-256-gcm', key, nonce);
  cipher.setAAD(header);
  return Buffer.concat([header, cipher.update(plaintext), cipher.final(), cipher.getAuthTag()]);
}
const envelope = envelopeForSuite(0x01);

// All seeds and randomness in this directory are public test inputs.
const signerSeed = Buffer.from(Array.from({ length: 64 }, (_, i) => i));
const ed = createPrivateKey({ format: 'der', type: 'pkcs8', key: Buffer.concat([
  hex('302e020100300506032b657004220420'), signerSeed.subarray(0, 32)
]) });
const edPublic = createPublicKey(ed).export({ format: 'jwk' });
const dir = mkdtempSync(join(tmpdir(), 'pqc-kit-vector-'));
try {
  const pem = join(dir, 'test-key.pem');
  const transcriptFile = join(dir, 'message.bin');
  const openssl = (...args) => execFileSync('openssl', args);
  openssl('genpkey', '-algorithm', 'ML-DSA-65', '-pkeyopt', 'hexseed:' + signerSeed.subarray(32).toString('hex'), '-out', pem);
  const spki = openssl('pkey', '-in', pem, '-pubout', '-outform', 'DER');
  // RFC 9881 SubjectPublicKeyInfo. Check the full DER header before extracting the raw key.
  const pqHeader = hex('308207b2300b0609608648016503040312038207a100');
  assert.ok(spki.subarray(0, pqHeader.length).equals(pqHeader));
  assert.equal(spki.length, pqHeader.length + 1952);
  const signerPublic = Buffer.concat([Buffer.from(edPublic.x, 'base64url'), spki.subarray(pqHeader.length)]);
  const prefix = hex('505143530101');
  const transcript = Buffer.concat([prefix, sha256(signerPublic), envelope]);
  writeFileSync(transcriptFile, transcript);
  const pqSignature = openssl('pkeyutl', '-sign', '-inkey', pem, '-rawin', '-in', transcriptFile, '-pkeyopt', 'deterministic:1');
  const signature = Buffer.concat([prefix, sign(null, transcript, ed), pqSignature]);

  const fixtures = new URL('../swift/Tests/PQCKitTests/Profile1/', import.meta.url);
  for (const [name, data] of Object.entries({
    'recipient.seed': hex(kat.sk), 'recipient.pub': hex(kat.pk), 'signer.seed': signerSeed,
    'signer.pub': signerPublic, 'plaintext.bin': plaintext, 'envelope.bin': envelope, 'signature.bin': signature,
    '../XWing/unsupported-suite.bin': envelopeForSuite(0xff)
  })) {
    const target = new URL(name, fixtures);
    if (mode === '--write') writeFileSync(target, data);
    else assert.ok(readFileSync(target).equals(data), 'Fixture mismatch: ' + name);
  }
  console.log(mode === '--write' ? 'Wrote fixtures.' : 'Profile 1 fixtures and unsupported suite control match.');
} finally {
  rmSync(dir, { recursive: true, force: true });
}
