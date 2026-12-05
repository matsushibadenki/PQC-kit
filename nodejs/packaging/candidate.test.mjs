import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url)));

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
  return { directory, androidDirectory, root, run };
}

test('CLI links the AAR, five Node archives and ten successful consumer checks, including earlier attempts of the same run', t => {
  const { directory, androidDirectory, root, run } = fixture(t);
  const output = join(root, 'result');
  const cli = fileURLToPath(new URL('candidate.mjs', import.meta.url));
  execFileSync(process.execPath, [cli, directory, androidDirectory, output], { cwd: root, env: { ...process.env, GITHUB_SHA: run.commit,
    GITHUB_SERVER_URL: 'https://example.invalid', GITHUB_REPOSITORY: 'test/repo', GITHUB_RUN_ID: '42',
    GITHUB_RUN_ATTEMPT: '2', PQC_JOB_RESULTS: JSON.stringify(jobs) } });
  const report = JSON.parse(readFileSync(join(output, 'verification.json')));
  assert.deepEqual(report.archives.map(a => a.target), platforms);
  assert.equal(report.commit, run.commit);
  assert.equal(report.checks['postgres-inbox'], 'success');
  assert.equal(report.checks.android, 'success');
  assert.deepEqual(report.android, { target: 'arm64-v8a', filename: 'library-release.aar',
    artifactId: '6', sha256: jobs.android.outputs.sha256,
    artifactUrl: run.runUrl + '/artifacts/6', attemptUrl: run.runUrl + '/attempts/1' });
  assert.equal(readFileSync(join(output, 'SHA256SUMS'), 'utf8'),
    report.archives.map(a => createHash('sha256').update(a.target).digest('hex') + '  ' + a.filename + '\n').join('')
    + jobs.android.outputs.sha256 + '  library-release.aar\n');
  for (const archive of report.archives) {
    assert.equal(archive.artifactUrl, run.runUrl + '/artifacts/' + archive.artifactId);
    assert.deepEqual(archive.consumers.map(c => [c.node, c.attemptUrl]), [
      ['20.1.0', run.runUrl + '/attempts/1'], ['24.1.0', run.runUrl + '/attempts/2']
    ]);
  }
});

test('incomplete checks and receipts for the wrong source, runtime or archive fail closed', t => {
  const { directory, androidDirectory, run } = fixture(t);
  const path = join(directory, 'pqc-check-darwin-arm64-node24', 'receipt.json');
  const original = JSON.parse(readFileSync(path));
  for (const field of [{ commit: '0'.repeat(40) }, { runUrl: 'another run' }, { attempt: '3' },
    { artifactId: '55' }, { sha256: '0'.repeat(64) }, { archive: '../other.tgz' }, { node: '20.5.0' }]) {
    writeFileSync(path, JSON.stringify({ ...original, ...field }));
    assert.throws(() => assemble(directory, androidDirectory, run, jobs), assert.AssertionError);
  }
  writeFileSync(path, JSON.stringify(original));
  for (const result of ['failure', 'cancelled', 'skipped']) {
    assert.throws(() => assemble(directory, androidDirectory, run, { ...jobs, macos: { result } }), /required CI job/);
  }
  for (const result of ['failure', 'cancelled', 'skipped', undefined]) {
    const postgresJob = result ? { result } : undefined;
    assert.throws(() => assemble(directory, androidDirectory, run, { ...jobs, 'postgres-inbox': postgresJob }),
      /required CI job: postgres-inbox/);
  }
  rmSync(join(directory, 'pqc-check-win32-x64-node20'), { recursive: true });
  assert.throws(() => assemble(directory, androidDirectory, run, jobs), /exactly ten/);
});

test('Android requires a successful build and the exact verified AAR bytes', t => {
  const { directory, androidDirectory, run } = fixture(t);
  const check = android => assemble(directory, androidDirectory, run, { ...jobs, android });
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
