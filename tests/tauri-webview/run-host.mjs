import { execFileSync, spawnSync } from 'node:child_process';
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const cwd = fileURLToPath(new URL('.', import.meta.url));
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
}

const directory = mkdtempSync(join(tmpdir(), 'pqc-webview-'));
try {
  runCase(directory, 'success');
  runCase(directory, 'authentication-error');
  runCase(directory, 'approval-sign');
  runCase(directory, 'approval-open');
} finally {
  rmSync(directory, { recursive: true, force: true });
}
