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

test('ESM verifier keyring owns its trusted keys and requires the full ID', async () => {
  const { VerifierKeyring, signerKeyId } = await import('./index.cjs');
  const { createHash } = require('node:crypto');
  const signer = Signer.generate();
  const key = signer.publicKey;
  const id = signerKeyId(key);
  assert.deepEqual(id, createHash('sha256').update(key).digest());
  const ring = new VerifierKeyring([key]);
  key.fill(0);
  const msg = Buffer.from('registered device');
  const sig = signer.sign(msg);
  assert.ok(ring.verify(id, msg, sig));
  assert.equal(ring.verify(id.subarray(0, 8), msg, sig), false);
  assert.equal(new VerifierKeyring([]).verify(id, msg, sig), false);
  assert.throws(() => new VerifierKeyring([id]), /invalid key/);
  assert.throws(() => signerKeyId(id), /invalid key/);
});

test('async operations use the supplied Buffer slices as they were at submission', async () => {
  const { RecipientKeyring, VerifierKeyring, signerKeyId, sealAsync, verifyAsync } = await import('./index.cjs');
  const recipient = Recipient.generate();
  const rotated = new RecipientKeyring(Recipient.generate(), [recipient]);
  const signer = Signer.generate();
  const trusted = new VerifierKeyring([signer.publicKey]);

  const backing = Buffer.from([0xff, 0, 128, 42, 0xff]);
  const message = backing.subarray(1, 4);
  const expected = Buffer.from(message);
  const destination = recipient.publicKey;
  const encrypted = sealAsync(destination, message);
  const signed = signer.signAsync(message);
  backing.fill(0);
  destination.fill(0);
  const [envelope, signature] = await Promise.all([encrypted, signed]);
  assert.ok(verify(signer.publicKey, expected, signature));
  assert.deepEqual(recipient.open(envelope), expected);

  const key = signer.publicKey;
  const id = signerKeyId(key);
  const original = Buffer.from(expected);
  const results = Promise.all([
    recipient.openAsync(envelope), rotated.openAsync(envelope),
    verifyAsync(key, original, signature), trusted.verifyAsync(id, original, signature)
  ]);
  for (const input of [envelope, key, id, original, signature]) input.fill(0);
  assert.deepEqual(await results, [expected, expected, true, true]);
});

test('async operations preserve synchronous failures, empty messages and rotation', async () => {
  const { RecipientKeyring, VerifierKeyring, sealAsync, signerKeyId, verifyAsync } = require('./index.cjs');
  const recipient = Recipient.generate();
  const signer = Signer.generate();
  const message = Buffer.alloc(0);
  const envelope = seal(recipient.publicKey, message);
  const signature = signer.sign(message);
  assert.deepEqual(await recipient.openAsync(envelope), message);
  assert.ok(await verifyAsync(signer.publicKey, message, signature));
  assert.equal(await new VerifierKeyring([]).verifyAsync(signerKeyId(signer.publicKey), message, signature), false);
  signature[70] ^= 1;
  assert.equal(await verifyAsync(signer.publicKey, message, signature), false);
  await assert.rejects(sealAsync(Buffer.alloc(0), message), /invalid key/);
  const retired = new RecipientKeyring(Recipient.generate(), []);
  await assert.rejects(retired.openAsync(envelope), /invalid or unauthenticated envelope/);
  envelope[envelope.length - 1] ^= 1;
  await assert.rejects(recipient.openAsync(envelope), /invalid or unauthenticated envelope/);
});

test('the event loop advances while concurrent signing requests are outstanding', async () => {
  const signer = Signer.generate();
  const message = Buffer.alloc(64 * 1024, 42);
  let turns = 0;
  let tick;
  function heartbeat() {
    turns++;
    tick = setImmediate(heartbeat);
  }
  tick = setImmediate(heartbeat);
  try {
    await Promise.all(Array.from({ length: 8 }, async () => {
      for (let i = 0; i < 8; i++) {
        const signature = await signer.signAsync(message);
        assert.ok(verify(signer.publicKey, message, signature));
      }
    }));
    assert.ok(turns > 1, 'Expected multiple event loop turns before the signing batch completed');
  } finally {
    clearImmediate(tick);
  }
});

test('device responses preserve exact u64 times and snapshot the raw JSON', async () => {
  const { readFileSync } = require('node:fs');
  const { join } = require('node:path');
  const fixture = require('../rust/tests/vectors/device-auth-v1.json');
  const signer = Signer.fromSeed(readFileSync(join(__dirname, '../swift/Tests/PQCKitTests/Profile1/signer.seed')));
  const { challenge } = fixture;
  const expires = (1n << 64n) - 1n;
  const issued = expires - 120n;
  const json = JSON.stringify(challenge)
    .replace('"issued_at":1700000000', '"issued_at":' + issued)
    .replace('"expires_at":1700000120', '"expires_at":' + expires);
  const bytes = Buffer.from(fixture.signing_bytes_hex, 'hex');
  const timeOffset = Buffer.byteLength('PQC-Kit/device-auth\0') + 1 + 32 + 32;
  bytes.writeBigUInt64BE(issued, timeOffset);
  bytes.writeBigUInt64BE(expires, timeOffset + 8);
  const frame = Buffer.from('!' + json + '!');
  const input = frame.subarray(1, -1);
  const sync = signer.respond(input, challenge.account, challenge.audience);
  const async = signer.respondAsync(input, challenge.account, challenge.audience);
  frame.fill(0);
  for (const response of [sync, await async]) {
    const { nonce, signature } = JSON.parse(response.toString('utf8'));
    assert.deepEqual(nonce, challenge.nonce);
    assert.ok(verify(signer.publicKey, bytes, Buffer.from(signature)));
  }
});

test('device signing rejects malformed JSON, incorrect identity and incorrect signing key', async () => {
  const { signerKeyId } = require('./index.cjs');
  const signer = Signer.generate();
  const wire = { ...require('../rust/tests/vectors/device-auth-v1.json').challenge,
    key_id: [...signerKeyId(signer.publicKey)], account: 'café', audience: 'login.example' };
  const json = JSON.stringify(wire);
  const requests = [
    [json, 'cafe\u0301', wire.audience],
    [json, wire.account, 'other.example'],
    [JSON.stringify({ ...wire, account: '\ufffd' }), '\ud800', wire.audience],
    [JSON.stringify({ ...wire, key_id: Array(32).fill(0) }), wire.account, wire.audience],
    ...[json.replace('1700000120', '18446744073709551616'), json.replace('1700000000', '-1'),
      JSON.stringify({ ...wire, version: 2 }), JSON.stringify({ ...wire, extra: true }),
      JSON.stringify(Object.values(wire)), '{}'
    ].map(input => [input, wire.account, wire.audience])
  ];
  for (const [input, account, audience] of requests) {
    assert.throws(() => signer.respond(Buffer.from(input), account, audience));
    await assert.rejects(signer.respondAsync(Buffer.from(input), account, audience));
  }
});
