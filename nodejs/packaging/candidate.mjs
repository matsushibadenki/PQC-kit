import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { isEntryPoint } from './entrypoint.mjs';

const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url)));
const targets = ['darwin-arm64', 'darwin-x64', 'linux-arm64-glibc', 'linux-x64-glibc', 'win32-x64'];
const majors = ['20', '24'];
const id = /^[1-9]\d*$/;
const hexDigest = /^[a-f0-9]{64}$/;
const filename = target => `${pkg.name}-${pkg.version}-${target}.tgz`;
const json = value => JSON.stringify(value, null, 2) + '\n';

function context() {
  const { GITHUB_SHA: commit, GITHUB_REPOSITORY: repository, GITHUB_RUN_ID: runId,
    GITHUB_RUN_ATTEMPT: attempt, GITHUB_SERVER_URL: server } = process.env;
  assert.match(commit, /^[a-f0-9]{40}$/);
  assert.equal(execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(), commit, 'checkout commit');
  assert.match(repository, /^[\w.-]+\/[\w.-]+$/);
  assert.match(runId, id);
  assert.match(attempt, id);
  const runUrl = `${new URL(server).origin}/${repository}/actions/runs/${runId}`;
  return { commit, runUrl, attempt };
}

export function recordConsumer(path, sha256, artifactId, output) {
  const run = context();
  let target = process.platform + '-' + process.arch;
  if (process.platform === 'linux' && process.report.getReport().header.glibcVersionRuntime) target += '-glibc';
  const archive = basename(path);
  assert.ok(targets.includes(target), 'supported consumer target');
  assert.ok(majors.includes(process.versions.node.split('.')[0]), 'supported consumer Node major');
  assert.equal(archive, filename(target));
  assert.match(artifactId, id);
  assert.match(sha256, hexDigest);
  writeFileSync(output, json({ ...run, target, node: process.versions.node, artifactId, archive, sha256 }));
}

export function assemble(directory, androidDirectory, windowsDirectory, run, jobs) {
  const checks = {};
  for (const name of ['packages', 'macos', 'ios', 'linux-webview', 'windows-webview', 'postgres-inbox', 'android', 'windows-sdk']) {
    assert.equal(jobs[name]?.result, 'success', 'required CI job: ' + name);
    checks[name] = jobs[name].result;
  }
  const expected = targets.flatMap(target => majors.map(major => `pqc-check-${target}-node${major}`));
  assert.deepEqual(readdirSync(directory).sort(), expected.sort(), 'expected exactly ten consumer checks');

  const ids = new Set();
  const archives = targets.map(target => {
    let artifact;
    const consumers = majors.map(major => {
      const path = join(directory, `pqc-check-${target}-node${major}`, 'receipt.json');
      const receipt = JSON.parse(readFileSync(path, 'utf8'));
      assert.equal(receipt.commit, run.commit, 'source commit');
      assert.equal(receipt.runUrl, run.runUrl, 'workflow run');
      assert.match(receipt.attempt, id);
      assert.ok(BigInt(receipt.attempt) <= BigInt(run.attempt), 'future run attempt');
      assert.equal(receipt.target, target);
      assert.match(receipt.node, /^\d+\.\d+\.\d+$/);
      assert.equal(receipt.node.split('.')[0], major, 'consumer Node major');
      assert.equal(receipt.archive, filename(target));
      assert.match(receipt.artifactId, id);
      assert.match(receipt.sha256, hexDigest);
      const verified = { filename: receipt.archive, sha256: receipt.sha256, artifactId: receipt.artifactId };
      if (artifact) assert.deepEqual(verified, artifact, 'consumers verified different artifacts');
      artifact = verified;
      return { node: receipt.node, result: 'success', attemptUrl: `${run.runUrl}/attempts/${receipt.attempt}` };
    });
    assert.ok(!ids.has(artifact.artifactId), 'artifact ID reused across targets');
    ids.add(artifact.artifactId);
    return { target, ...artifact, artifactUrl: `${run.runUrl}/artifacts/${artifact.artifactId}`, consumers };
  });
  const { 'artifact-id': artifactId, sha256, attempt } = jobs.android.outputs;
  assert.match(artifactId, id);
  assert.ok(!ids.has(artifactId), 'Android artifact ID reused by a Node archive');
  assert.match(attempt, id);
  assert.ok(BigInt(attempt) <= BigInt(run.attempt), 'future Android run attempt');
  assert.match(sha256, hexDigest);
  const aar = 'library-release.aar';
  assert.deepEqual(readdirSync(androidDirectory), [aar], 'expected the release AAR artifact');
  const digest = createHash('sha256').update(readFileSync(join(androidDirectory, aar))).digest('hex');
  assert.equal(digest, sha256, 'downloaded AAR differs from the verified Android build');
  const android = { target: 'arm64-v8a', filename: aar, sha256: digest, artifactId,
    artifactUrl: `${run.runUrl}/artifacts/${artifactId}`, attemptUrl: `${run.runUrl}/attempts/${attempt}` };
  ids.add(artifactId);
  const windows = jobs['windows-sdk'].outputs;
  const sdkId = windows['artifact-id'];
  assert.match(sdkId, id);
  assert.ok(!ids.has(sdkId), 'Windows SDK artifact ID reused by another package');
  assert.match(windows.attempt, id);
  assert.match(windows.sha256, hexDigest);
  const consumer = JSON.parse(windows.consumer);
  assert.equal(consumer.commit, run.commit, 'Windows SDK consumer source commit');
  assert.equal(consumer.artifactId, sdkId, 'Windows SDK consumer artifact ID');
  assert.equal(consumer.sha256, windows.sha256, 'Windows SDK consumer SHA-256');
  assert.match(consumer.attempt, id);
  assert.ok(BigInt(windows.attempt) <= BigInt(consumer.attempt)
    && BigInt(consumer.attempt) <= BigInt(run.attempt), 'invalid Windows SDK attempt order');
  const tests = { c_profile: 'success', cpp_profile: 'success', c_http_login: 'success', cpp_http_login: 'success' };
  assert.deepEqual(consumer.tests, tests, 'expected all four Windows SDK tests to pass');
  const files = readdirSync(windowsDirectory, { withFileTypes: true });
  assert.ok(files.length === 1 && files[0].isFile(), 'expected one Windows SDK ZIP');
  const zip = readFileSync(join(windowsDirectory, files[0].name));
  assert.equal(zip.subarray(0, 4).toString('hex'), '504b0304', 'expected the original Windows SDK ZIP bytes');
  const sdkDigest = createHash('sha256').update(zip).digest('hex');
  assert.equal(sdkDigest, windows.sha256, 'downloaded Windows SDK ZIP differs from the verified build');
  const windowsSdk = {
    target: 'x86_64-pc-windows-msvc', filename: `pqc-kit-windows-x64-msvc-${windows.attempt}.zip`,
    artifactId: sdkId, sha256: sdkDigest, artifactUrl: `${run.runUrl}/artifacts/${sdkId}`,
    attemptUrl: `${run.runUrl}/attempts/${windows.attempt}`,
    consumer: { attemptUrl: `${run.runUrl}/attempts/${consumer.attempt}`, tests }
  };
  return { schemaVersion: 1, package: pkg.name, version: pkg.version, ...run, checks, archives, android, windowsSdk };
}

if (isEntryPoint(import.meta.url)) {
  const [directory, androidDirectory, windowsDirectory, output] = process.argv.slice(2);
  if (process.argv.length !== 6) {
    throw new Error('Usage: node candidate.mjs RECEIPTS ANDROID_ARTIFACT_DIR WINDOWS_ARTIFACT_DIR OUTPUT_DIR');
  }
  const report = assemble(directory, androidDirectory, windowsDirectory, context(), JSON.parse(process.env.PQC_JOB_RESULTS));
  mkdirSync(output, { recursive: true });
  writeFileSync(join(output, 'verification.json'), json(report));
  const packages = [...report.archives, report.android, report.windowsSdk];
  writeFileSync(join(output, 'SHA256SUMS'), packages.map(a => a.sha256 + '  ' + a.filename + '\n').join(''));
}
