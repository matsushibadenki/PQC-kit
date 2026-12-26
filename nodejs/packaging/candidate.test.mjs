import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { assemble } from './candidate.mjs';

const platforms = ['darwin-arm64', 'darwin-x64', 'linux-arm64-glibc', 'linux-x64-glibc', 'win32-x64'];
const jobs = Object.fromEntries(['packages', 'macos', 'ios', 'linux-webview', 'windows-webview', 'postgres-inbox']
  .map(name => [name, { result: 'success' }]));
const aar = Buffer.from([0x50, 0x4b, 0x03, 0x04, 0xff, 0x00]);
jobs.android = { result: 'success', outputs: {
  'artifact-id': '6', sha256: createHash('sha256').update(aar).digest('hex'), attempt: '1'
} };
const sdk = Buffer.from([0x50, 0x4b, 0x03, 0x04, 0x01]);
const sdkTests = { c_profile: 'success', cpp_profile: 'success', c_http_login: 'success', cpp_http_login: 'success' };
const sdkHash = createHash('sha256').update(sdk).digest('hex');
const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url)));
const corpus = readFileSync(new URL('../../swift/Tests/PQCKitTests/Profile1/conformance-v1.json', import.meta.url));
const corpusSha256 = createHash('sha256').update(corpus).digest('hex');
const caseCount = JSON.parse(corpus).cases.length;
const caseIds = JSON.parse(corpus).cases.map(item => item.id);
const tauriGuestSha = createHash('sha256').update(readFileSync(new URL('../../tauri2/index.js', import.meta.url))).digest('hex');
const cli = fileURLToPath(new URL('candidate.mjs', import.meta.url));

test('Tauri package files keep identical bytes with Windows checkout settings', t => {
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const checkout = mkdtempSync(join(tmpdir(), 'pqc checkout-'));
  t.after(() => rmSync(checkout, { recursive: true, force: true }));
  const files = ['tauri2/index.js', 'tauri2/index.d.ts'];
  const prefix = checkout.replaceAll('\\', '/') + '/';
  execFileSync('git', ['-c', 'core.autocrlf=true', 'checkout-index', `--prefix=${prefix}`, '--', ...files], {
    cwd: root,
  });
  for (const file of files) {
    const blob = execFileSync('git', ['show', `:${file}`], { cwd: root });
    assert.deepEqual(readFileSync(join(checkout, file)), blob, file);
  }
});

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'pqc candidate-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const directory = join(root, 'receipts');
  const git = args => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
  git(['init', '--quiet']);
  git(['-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgsign=false',
    '-c', 'core.hooksPath=disabled-hooks', 'commit', '--quiet', '--allow-empty', '-m', 'Test candidate']);
  const checkout = git(['rev-parse', 'HEAD']);
  const run = { commit: checkout,
    runUrl: 'https://example.invalid/test/repo/actions/runs/42', attempt: '2' };
  for (const [index, target] of platforms.entries()) {
    const archive = `${pkg.name}-${pkg.version}-${target}.tgz`;
    const sha256 = createHash('sha256').update(target).digest('hex');
    for (const major of ['20', '24']) {
      const path = join(directory, `pqc-check-${target}-node${major}`);
      mkdirSync(path, { recursive: true });
      writeFileSync(join(path, 'receipt.json'), JSON.stringify({
        ...run, attempt: major === '20' ? '1' : '2', target, archive, sha256,
        node: major + '.1.0', artifactId: String(index + 1)
      }));
    }
  }
  const androidDirectory = join(root, 'android artifact');
  mkdirSync(androidDirectory);
  writeFileSync(join(androidDirectory, 'library-release.aar'), aar);
  const windowsDirectory = join(root, 'Windows SDK artifact');
  mkdirSync(windowsDirectory);
  writeFileSync(join(windowsDirectory, 'sdk.zip'), sdk);
  const consumer = { commit: run.commit, attempt: '2', artifactId: '7', sha256: sdkHash, tests: sdkTests };
  const windows = { result: 'success', outputs: { 'artifact-id': '7', attempt: '1', sha256: sdkHash,
    consumer: JSON.stringify(consumer) } };
  const conformanceDirectory = join(root, 'conformance report');
  mkdirSync(conformanceDirectory);
  const conformancePath = join(conformanceDirectory, 'pqc-profile1.json');
  const conformance = {
    schemaVersion: 1, profile: 1, corpusSha256, commit: run.commit, workingTreeClean: true,
    platform: 'darwin', osRelease: '25.6.0', arch: 'arm64',
    results: {
      rust: { runtime: 'rustc 1.99.1 (test)', cases: caseCount, result: 'success' },
      node: { runtime: 'v22.24.0', cases: caseCount, result: 'success' },
      swift: { runtime: 'Apple Swift version 6.3.3 (test)\nTarget: arm64-apple-macosx26.0',
        cases: caseCount, result: 'success' }
    },
  };
  writeFileSync(conformancePath, JSON.stringify(conformance));
  const macos = { result: 'success', outputs: { 'conformance-artifact-id': '8', 'conformance-attempt': '1' } };
  const consumerReport = (target, runtime, packageSha256, names) => JSON.stringify({
    schemaVersion: 1, profile: 1, commit: run.commit, corpusSha256,
    target, runtime, packageSha256, results: Object.fromEntries(names.map(name => [name, caseIds])),
  });
  const webview = target => consumerReport(target, { os: '1.2.3', webview: '2.3.4' }, tauriGuestSha, ['tauri']);
  const cSdk = (target, cpu, sha) => consumerReport(target, { os: '1.2.3', cpu, librarySha256: sdkHash }, sha, ['c', 'cpp']);
  macos.outputs['tauri-conformance'] = webview('tauri-darwin-arm64');
  macos.outputs['c-sdk-conformance'] = cSdk('c-sdk-darwin-arm64', 'arm64', sdkHash);
  windows.outputs.conformance = cSdk('c-sdk-win32-x64', 'AMD64', sdkHash);
  const android = { ...jobs.android, outputs: { ...jobs.android.outputs,
    conformance: consumerReport('android-arm64-v8a', { api: 35, systemAbi: 'x86_64', packageAbi: 'arm64-v8a',
      nativeBridge: 'libndk_translation.so', fingerprint: 'test-image', pageSize: 4096 },
    jobs.android.outputs.sha256, ['java']) } };
  const candidateJobs = { ...jobs, android, macos, 'windows-sdk': windows,
    'linux-webview': { result: 'success', outputs: { conformance: webview('tauri-linux-x64') } },
    'windows-webview': { result: 'success', outputs: { conformance: webview('tauri-win32-x64') } } };
  const assembleWith = (evidence = candidateJobs) => assemble(directory, androidDirectory, windowsDirectory,
    conformanceDirectory, run, evidence);
  const output = join(root, 'result');
  const runCli = (evidence = candidateJobs) => spawnSync(process.execPath,
    [cli, directory, androidDirectory, windowsDirectory, conformanceDirectory, output], {
      cwd: root, encoding: 'utf8', env: { ...process.env, GITHUB_SHA: run.commit,
        GITHUB_SERVER_URL: 'https://example.invalid', GITHUB_REPOSITORY: 'test/repo', GITHUB_RUN_ID: '42',
        GITHUB_RUN_ATTEMPT: '2', PQC_JOB_RESULTS: JSON.stringify(evidence) }
    });
  return { directory, androidDirectory, windowsDirectory, run, candidateJobs, consumer, windows,
    conformancePath, conformance, assembleWith, output, runCli };
}

test('CLI preserves the conformance report and links the SDKs and Node archives', t => {
  const { output, run, runCli, candidateJobs, conformance, conformancePath } = fixture(t);
  const result = runCli();
  assert.equal(result.status, 0, result.stderr);
  const report = JSON.parse(readFileSync(join(output, 'verification.json')));
  assert.deepEqual(report.archives.map(a => a.target), platforms);
  assert.equal(report.commit, run.commit);
  assert.equal(report.checks['postgres-inbox'], 'success');
  assert.equal(report.checks.android, 'success');
  assert.deepEqual(report.android, { target: 'arm64-v8a', filename: 'library-release.aar',
    artifactId: '6', sha256: jobs.android.outputs.sha256,
    artifactUrl: run.runUrl + '/artifacts/6', attemptUrl: run.runUrl + '/attempts/1' });
  assert.equal(report.checks['windows-sdk'], 'success');
  assert.deepEqual(report.windowsSdk, { target: 'x86_64-pc-windows-msvc',
    filename: 'pqc-kit-windows-x64-msvc-1.zip', artifactId: '7', sha256: sdkHash,
    artifactUrl: run.runUrl + '/artifacts/7', attemptUrl: run.runUrl + '/attempts/1',
    consumer: { attemptUrl: run.runUrl + '/attempts/2', tests: sdkTests } });
  const originalReport = readFileSync(conformancePath);
  assert.deepEqual(readFileSync(join(output, 'pqc-profile1.json')), originalReport);
  const { consumers, ...primary } = report.conformance;
  assert.deepEqual(primary, { ...conformance,
    filename: 'pqc-profile1.json', sha256: createHash('sha256').update(originalReport).digest('hex'),
    artifactId: '8', artifactUrl: run.runUrl + '/artifacts/8', attemptUrl: run.runUrl + '/attempts/1',
  });
  assert.deepEqual(consumers['android-arm64-v8a'].results.java, caseIds);
  assert.deepEqual(consumers['c-sdk-win32-x64'].results, { c: caseIds, cpp: caseIds });
  assert.deepEqual(consumers['tauri-darwin-arm64'].results.tauri, caseIds);
  assert.equal(Object.keys(consumers).length, 6);
  assert.equal(consumers['android-arm64-v8a'].packageSha256, candidateJobs.android.outputs.sha256);
  assert.equal(readFileSync(join(output, 'SHA256SUMS'), 'utf8'),
    report.archives.map(a => createHash('sha256').update(a.target).digest('hex') + '  ' + a.filename + '\n').join('')
    + jobs.android.outputs.sha256 + '  library-release.aar\n'
    + sdkHash + '  pqc-kit-windows-x64-msvc-1.zip\n');
  for (const archive of report.archives) {
    assert.equal(archive.artifactUrl, run.runUrl + '/artifacts/' + archive.artifactId);
    assert.deepEqual(archive.consumers.map(c => [c.node, c.attemptUrl]), [
      ['20.1.0', run.runUrl + '/attempts/1'], ['24.1.0', run.runUrl + '/attempts/2']
    ]);
  }
});

test('incomplete checks and receipts for the wrong source, runtime or archive fail closed', t => {
  const { directory, candidateJobs, assembleWith } = fixture(t);
  const path = join(directory, 'pqc-check-darwin-arm64-node24', 'receipt.json');
  const original = JSON.parse(readFileSync(path));
  for (const field of [{ commit: '0'.repeat(40) }, { runUrl: 'another run' }, { attempt: '3' },
    { artifactId: '55' }, { sha256: '0'.repeat(64) }, { archive: '../other.tgz' }, { node: '20.5.0' }]) {
    writeFileSync(path, JSON.stringify({ ...original, ...field }));
    assert.throws(() => assembleWith(), assert.AssertionError);
  }
  writeFileSync(path, JSON.stringify(original));
  for (const result of ['failure', 'cancelled', 'skipped']) {
    assert.throws(() => assembleWith({ ...candidateJobs, macos: { result } }), /required CI job/);
  }
  for (const result of ['failure', 'cancelled', 'skipped', undefined]) {
    const postgresJob = result ? { result } : undefined;
    assert.throws(() => assembleWith({ ...candidateJobs, 'postgres-inbox': postgresJob }),
      /required CI job: postgres-inbox/);
  }
  rmSync(join(directory, 'pqc-check-win32-x64-node20'), { recursive: true });
  assert.throws(() => assembleWith(), /exactly ten/);
});

test('Android requires a successful build and the exact verified AAR bytes', t => {
  const { androidDirectory, candidateJobs, assembleWith } = fixture(t);
  const check = android => assembleWith({ ...candidateJobs, android });
  for (const result of ['failure', 'cancelled', 'skipped', undefined]) {
    assert.throws(() => check(result && { result }), /required CI job: android/);
  }
  for (const fields of [{ 'artifact-id': '' }, { 'artifact-id': '1' }, { attempt: '3' },
    { sha256: 'invalid' }, { sha256: '0'.repeat(64) }]) {
    assert.throws(() => check({ ...jobs.android, outputs: { ...jobs.android.outputs, ...fields } }),
      assert.AssertionError);
  }
  const path = join(androidDirectory, 'library-release.aar');
  writeFileSync(path, Buffer.concat([aar, Buffer.from([0])]));
  assert.throws(() => check(jobs.android), /downloaded AAR differs/);
  rmSync(path);
  assert.throws(() => check(jobs.android), /expected the release AAR/);
});

test('every installed consumer is required and must attest to the same corpus and package', t => {
  const { candidateJobs, assembleWith, runCli, output } = fixture(t);
  for (const [job, key] of [
    ['android', 'conformance'], ['macos', 'c-sdk-conformance'], ['macos', 'tauri-conformance'],
    ['linux-webview', 'conformance'], ['windows-webview', 'conformance'], ['windows-sdk', 'conformance'],
  ]) {
    const original = candidateJobs[job];
    const changed = raw => ({ ...candidateJobs, [job]: { ...original, outputs: { ...original.outputs, [key]: raw } } });
    assert.throws(() => assembleWith(changed(undefined)), /required consumer conformance report/);
    const report = JSON.parse(original.outputs[key]);
    for (const [fields, error] of [
      [{ corpusSha256: '0'.repeat(64) }, /consumer conformance corpus SHA-256/],
      [{ commit: '0'.repeat(40) }, /consumer conformance commit/],
      [{ results: {} }, /required consumer implementations/],
      [{ results: Object.fromEntries(Object.keys(report.results).map(name => [name, caseIds.slice(1)])) }, /consumer conformance cases/],
      [{ packageSha256: '0'.repeat(64) }, /tested package SHA-256/],
    ]) {
      assert.throws(() => assembleWith(changed(JSON.stringify({ ...report, ...fields }))), error);
    }
    assertNoRecord(runCli(changed(undefined)), output, /required consumer conformance report/);
  }
});

test('Windows SDK requires both consumers and the exact downloaded ZIP', t => {
  const { windowsDirectory, candidateJobs, consumer, windows, assembleWith } = fixture(t);
  const check = job => assembleWith(
    { ...candidateJobs, 'windows-sdk': job });
  assert.throws(() => check({ result: 'failure' }), /required CI job: windows-sdk/);
  for (const change of [
    { commit: '0'.repeat(40) }, { artifactId: '8' }, { sha256: '0'.repeat(64) },
    { attempt: '3' }, { tests: { ...sdkTests, cpp_http_login: 'failure' } },
    { tests: { c_profile: 'success', c_http_login: 'success' } }
  ]) {
    assert.throws(() => check({ ...windows, outputs: {
      ...windows.outputs, consumer: JSON.stringify({ ...consumer, ...change })
    } }), assert.AssertionError);
  }
  writeFileSync(join(windowsDirectory, 'sdk.zip'), Buffer.concat([sdk, Buffer.from([0])]));
  assert.throws(() => check(windows), /downloaded Windows SDK ZIP differs/);
});

test('candidate CLI leaves no record when mandatory conformance evidence fails', async t => {
  const { output, candidateJobs, conformance, conformancePath, runCli } = fixture(t);
  const { results } = conformance;
  const nodeResult = fields => ({ results: { ...results, node: { ...results.node, ...fields } } });
  const omitImplementation = { rust: results.rust, node: results.node };
  for (const [scenario, change, expected] of [
    ['different commit', { commit: '0'.repeat(40) }, /conformance report source commit/],
    ['different corpus SHA-256', { corpusSha256: '0'.repeat(64) }, /conformance report corpus SHA-256/],
    ['dirty checkout', { workingTreeClean: false }, /conformance report checkout was dirty/],
    ['wrong platform', { platform: 'linux' }, /conformance report platform/],
    ['wrong architecture', { arch: 'x64' }, /conformance report architecture/],
    ['wrong OS version', { osRelease: '24.6.0' }, /conformance report macOS 26 release/],
    ['wrong runtime', nodeResult({ runtime: 'v24.1.0' }), /conformance runtime: node/],
    ['too few cases', nodeResult({ cases: caseCount - 1 }), /conformance case count: node/],
    ['missing implementation', { results: omitImplementation }, /required Rust, Node.js and Swift conformance results/],
    ['skipped implementation', nodeResult({ result: 'skipped' }), /required conformance success: node/],
    ['missing report file', null, /required Profile 1 conformance report/],
  ]) {
    await t.test(scenario, () => {
      if (change) writeFileSync(conformancePath, JSON.stringify({ ...conformance, ...change }));
      else rmSync(conformancePath);
      assertNoRecord(runCli(), output, expected);
    });
  }
  await t.test('missing artifact ID', () => {
    assertNoRecord(runCli({ ...candidateJobs, macos: { result: 'success' } }), output, /required conformance report artifact ID/);
  });
  await t.test('skipped producer job', () => {
    assertNoRecord(runCli({ ...candidateJobs, macos: { result: 'skipped' } }), output, /required CI job: macos/);
  });
});

function assertNoRecord(result, output, expected) {
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, expected);
  assert.equal(existsSync(output), false, 'candidate record directory must not be published');
}
