import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { closeSync, mkdtempSync, openSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { arch, platform, release, tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const cwd = fileURLToPath(new URL('.', import.meta.url));
const fixtures = new URL('../../swift/Tests/PQCKitTests/Profile1/', import.meta.url);
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');
const manifest = readFileSync(new URL('conformance-v1.json', fixtures));
const corpus = JSON.parse(manifest);
for (const [file, digest] of Object.entries(corpus.fixtures)) {
  assert.equal(sha256(readFileSync(new URL(file, fixtures))), digest, file);
}
const installedGuest = join(cwd, 'node_modules/pqc-kit-tauri/index.js');
const sourceGuest = new URL('../../tauri2/index.js', import.meta.url);
assert.notEqual(realpathSync(installedGuest), realpathSync(sourceGuest), 'Tauri consumer must use the packed JS package');
const guestSha256 = sha256(readFileSync(installedGuest));
assert.equal(guestSha256, sha256(readFileSync(sourceGuest)));
const name = 'pqc-webview-test';
const args = ['build', '--locked', '-p', name, '--features', 'webview', '--message-format=json-render-diagnostics'];
if (process.platform === 'win32') args.push('--target', 'x86_64-pc-windows-msvc');
const artifacts = execFileSync('cargo', args, {
  cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 * 1024
});
const host = artifacts.trim().split('\n').map(line => JSON.parse(line)).find(
  item => item.reason === 'compiler-artifact' && item.target.name === name && item.executable
);
if (!host) throw new Error('Cargo did not report the WebView test executable');

// A GUI can exit successfully before the guest sends its results. Only trust the
// completion line from this invocation. A file also avoids waiting on browser
// subprocesses that inherit the host's stdout pipe after its main process exits.
function runCase(directory, scenario) {
  console.log(`Testing panel replacement (${scenario})`);
  const log = join(directory, scenario + '.log');
  const fd = openSync(log, 'w');
  let result;
  try {
    result = spawnSync(host.executable, [scenario], {
      cwd, stdio: ['ignore', fd, 'inherit'], timeout: 90_000, killSignal: 'SIGKILL'
    });
  } finally {
    closeSync(fd);
  }
  const output = readFileSync(log, 'utf8');
  process.stdout.write(output);
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`WebView test exited with ${result.signal ?? result.status}`);
  if (!output.split(/\r?\n/).includes('PQC WebView checks passed')) {
    throw new Error('WebView exited before the guest confirmed its checks');
  }
  return output;
}

const directory = mkdtempSync(join(tmpdir(), 'pqc-webview-'));
try {
  const conformance = runCase(directory, 'success');
  const lines = conformance.split(/\r?\n/);
  const marker = lines.filter(line => line.startsWith('Profile 1 cases: '));
  assert.deepEqual(marker, [`Profile 1 cases: ${corpus.cases.map(item => item.id).join(',')}`]);
  const webview = lines.find(line => line.startsWith('WebView runtime: '))?.slice('WebView runtime: '.length);
  assert.match(webview ?? '', /^\d+(?:\.\d+)+$/);
  runCase(directory, 'authentication-error');
  runCase(directory, 'approval-sign');
  runCase(directory, 'approval-open');
  if (process.env.PQC_TAURI_REPORT) {
    const commit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd, encoding: 'utf8' }).trim();
    const report = { schemaVersion: 1, profile: 1, commit, corpusSha256: sha256(manifest),
      target: `tauri-${platform()}-${arch()}`, runtime: { os: release(), webview },
      packageSha256: guestSha256, results: { tauri: marker[0].slice('Profile 1 cases: '.length).split(',') } };
    writeFileSync(process.env.PQC_TAURI_REPORT, JSON.stringify(report));
  }
} finally {
  rmSync(directory, { recursive: true, force: true });
}
