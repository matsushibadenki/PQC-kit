// Executed from a fresh consumer directory after installing the packed tarball.
import assert from 'node:assert/strict';
import { readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { Recipient, RecipientKeyring, Signer, seal, verify } from 'pqc-kit-native';

const require = createRequire(import.meta.url);
const cjs = require('pqc-kit-native');
assert.equal(cjs.Signer, Signer);
assert.equal(realpathSync(require.resolve('pqc-kit-native')), join(realpathSync('.'), 'node_modules', 'pqc-kit-native', 'index.cjs'));
const manifest = require('pqc-kit-native/package.json');
assert.deepEqual(manifest.os, [process.platform]);
assert.deepEqual(manifest.cpu, [process.arch]);
assert.equal(manifest.scripts, undefined);
if (process.platform === 'linux') assert.equal(manifest.libc, 'glibc');

const fixture = name => readFileSync(join(process.argv[2], name));
const message = fixture('plaintext.bin');
const legacyKey = Recipient.fromSeed(fixture('recipient.seed'));
const current = Recipient.generate();
const keyring = new RecipientKeyring(current, [legacyKey]);
const archived = fixture('envelope.bin');
assert.deepEqual(keyring.open(archived), message);
assert.ok(verify(fixture('signer.pub'), archived, fixture('signature.bin')));
assert.equal(cjs.seal, seal);
const envelope = seal(keyring.publicKey, message);
const signer = Signer.generate();
const signature = signer.sign(envelope);
assert.ok(cjs.verify(signer.publicKey, envelope, signature));
assert.deepEqual(keyring.open(envelope), message);
signature[70] ^= 1;
assert.equal(verify(signer.publicKey, envelope, signature), false);
