const test = require('node:test');
const assert = require('node:assert/strict');
const { Recipient, Signer, seal, verify } = require('./index.cjs');

test('encrypt and restore a recipient from its seed', () => {
  const key = Recipient.generate();
  const restored = Recipient.fromSeed(key.exportSeed());
  const data = Buffer.from([0, 255, 128]);
  const envelope = seal(restored.publicKey, data);
  assert.deepEqual(key.open(envelope), data);
  assert.throws(() => Recipient.generate().open(envelope));
  envelope[envelope.length - 1] ^= 1;
  assert.throws(() => key.open(envelope));
  assert.throws(() => Recipient.fromSeed(Buffer.alloc(31)));
});

test('both signature components must verify', () => {
  const signer = Signer.generate();
  const msg = Buffer.alloc(0);
  const sig = Signer.fromSeed(signer.exportSeed()).sign(msg);
  assert.ok(verify(signer.publicKey, msg, sig));
  for (const offset of [5, 6, 70]) {
    const modified = Buffer.from(sig);
    modified[offset] ^= 1;
    assert.equal(verify(signer.publicKey, msg, modified), false);
  }
});

test('frozen profile and key rotation', () => {
  const { readFileSync } = require('node:fs');
  const { join } = require('node:path');
  const { RecipientKeyring } = require('./index.cjs');
  const fixture = name => readFileSync(join(__dirname, '../swift/Tests/PQCKitTests/Profile1', name));
  const old = Recipient.fromSeed(fixture('recipient.seed'));
  const signer = Signer.fromSeed(fixture('signer.seed'));
  const envelope = fixture('envelope.bin');
  const message = fixture('plaintext.bin');
  assert.deepEqual(old.publicKey, fixture('recipient.pub'));
  assert.deepEqual(signer.publicKey, fixture('signer.pub'));
  assert.ok(verify(signer.publicKey, envelope, fixture('signature.bin')));
  assert.deepEqual(old.open(envelope), message);
  const current = Recipient.generate();
  const ring = new RecipientKeyring(current, [old]);
  assert.deepEqual(ring.publicKey, current.publicKey);
  assert.deepEqual(ring.open(envelope), message);
  assert.deepEqual(ring.open(seal(ring.publicKey, message)), message);
  assert.throws(() => new RecipientKeyring(current, []).open(envelope));
});
