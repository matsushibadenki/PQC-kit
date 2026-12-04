import { execFileSync } from 'node:child_process';
import { copyFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const directory = fileURLToPath(new URL('.', import.meta.url));
const output = execFileSync('cargo', [
  'build', '--release', '--locked', '-p', 'pqc-kit-node', '--message-format=json-render-diagnostics'
], { cwd: directory, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 * 1024 });
const artifact = output.trim().split('\n').map(line => JSON.parse(line))
  .find(event => event.reason === 'compiler-artifact' && event.target.name === 'pqc_kit_node');
const library = artifact?.filenames.find(file => /\.(dll|dylib|so)$/.test(file));
if (!library) throw new Error('Cargo did not produce a native library');
copyFileSync(library, new URL('pqc-kit.node', import.meta.url));
