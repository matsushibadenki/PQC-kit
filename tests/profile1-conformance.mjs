import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { arch, platform, release } from 'node:os';

const root = new URL('../', import.meta.url);
const directory = new URL('swift/Tests/PQCKitTests/Profile1/', root);
const fixture = name => readFileSync(new URL(name, directory));
const sha256 = data => createHash('sha256').update(data).digest('hex');
const manifest = fixture('conformance-v1.json');
const corpus = JSON.parse(manifest);
const supported = ['rust', 'node', 'swift'];
const selected = process.argv.length > 2 ? process.argv.slice(2) : supported;
assert.ok(selected.every(name => supported.includes(name)) && new Set(selected).size === selected.length,
  'Use each implementation at most once: rust, node, swift');
assert.equal(corpus.schemaVersion, 1);
assert.equal(corpus.profile, 1);
assert.deepEqual(Object.keys(corpus.fixtures).sort(), [
  'envelope.bin', 'plaintext.bin', 'recipient.pub', 'recipient.seed',
  'signature.bin', 'signer.pub', 'signer.seed',
]);
for (const [name, digest] of Object.entries(corpus.fixtures)) {
  assert.equal(sha256(fixture(name)), digest, name);
}
assert.ok(corpus.cases.length > 0);
assert.equal(new Set(corpus.cases.map(item => item.id)).size, corpus.cases.length, 'duplicate case ID');
for (const { id, operation, expected, mutation, at } of corpus.cases) {
  assert.ok(typeof id === 'string' && id.length > 0);
  const opens = operation === 'open';
  assert.ok(opens || operation === 'verify', id);
  assert.ok(expected === 'reject' || expected === (opens ? 'plaintext' : 'valid'), id);
  let source;
  switch (mutation) {
    case 'original':
    case 'appendZero':
      assert.equal(at, undefined, id);
      continue;
    case 'flip':
    case 'truncate':
      source = opens ? 'envelope.bin' : 'signature.bin';
      break;
    case 'flipMessage':
    case 'truncateKey':
      assert.ok(!opens, id);
      source = mutation === 'flipMessage' ? 'envelope.bin' : 'signer.pub';
      break;
    default:
      assert.fail(`Unknown mutation in ${id}`);
  }
  assert.ok(Number.isInteger(at) && at >= 0 && at < fixture(source).length, id);
}

function run(file, args) {
  execFileSync(file, args, { cwd: root, stdio: ['ignore', 2, 2] });
}

function version(file, args) {
  return execFileSync(file, args, { cwd: root, encoding: 'utf8' }).trim();
}

function runRequiredTest(file, args, passed) {
  const output = execFileSync(file, args, { cwd: root, stdio: ['ignore', 'pipe', 2], encoding: 'utf8' });
  process.stderr.write(output);
  assert.match(output, passed, 'The selected test must run and pass');
}

function runNode() {
  run(process.execPath, ['nodejs/build.mjs']);
  const { Recipient, verify } = createRequire(import.meta.url)('../nodejs/index.cjs');
  const recipient = Recipient.fromSeed(fixture('recipient.seed'));
  const plaintext = fixture('plaintext.bin');
  for (const { id, operation, expected, mutation, at } of corpus.cases) {
    const message = fixture('envelope.bin');
    let key = fixture('signer.pub');
    let input = operation === 'open' ? Buffer.from(message) : fixture('signature.bin');
    switch (mutation) {
      case 'original': break;
      case 'flip': input[at] ^= 1; break;
      case 'truncate': input = input.subarray(0, at); break;
      case 'appendZero': input = Buffer.concat([input, Buffer.alloc(1)]); break;
      case 'flipMessage': message[at] ^= 1; break;
      case 'truncateKey': key = key.subarray(0, at); break;
      default: assert.fail(`Unknown mutation in ${id}`);
    }
    if (operation === 'open' && expected === 'plaintext') {
      assert.deepEqual(recipient.open(input), plaintext, id);
    } else if (operation === 'open' && expected === 'reject') {
      assert.throws(() => recipient.open(input), { message: 'invalid or unauthenticated envelope' }, id);
    } else if (operation === 'verify' && (expected === 'valid' || expected === 'reject')) {
      assert.equal(verify(key, message, input), expected === 'valid', id);
    } else {
      assert.fail(`Unknown operation or outcome in ${id}`);
    }
  }
}

const results = {};
for (const name of selected) {
  let runtime;
  if (name === 'rust') {
    runRequiredTest('cargo', ['test', '--locked', '-p', 'pqc-kit', '--test', 'frozen_profile',
      'shared_profile1_conformance', '--', '--exact'], /test shared_profile1_conformance \.\.\. ok/);
    runtime = version('rustc', ['--version']);
  } else if (name === 'swift') {
    runRequiredTest('swift', ['test', '--package-path', 'swift', '--filter',
      'ProfileConformanceTests.testSharedProfile1Conformance'], /Test Case .*testSharedProfile1Conformance.* passed/);
    runtime = version('swift', ['--version']);
  } else {
    runNode();
    runtime = process.version;
  }
  results[name] = { runtime, cases: corpus.cases.length, result: 'success' };
}

console.log(JSON.stringify({
  schemaVersion: corpus.schemaVersion,
  profile: corpus.profile,
  corpusSha256: sha256(manifest),
  commit: version('git', ['rev-parse', 'HEAD']),
  workingTreeClean: !version('git', ['status', '--porcelain']),
  platform: platform(),
  osRelease: release(),
  arch: arch(),
  results,
}, null, 2));
