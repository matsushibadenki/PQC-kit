import { execFileSync } from 'node:child_process';
import { copyFileSync } from 'node:fs';
import { isEntryPoint } from './packaging/entrypoint.mjs';
import { fileURLToPath } from 'node:url';

export const directory = fileURLToPath(new URL('.', import.meta.url));

export function buildAddon(destination, target) {
  const args = ['build', '--release', '--locked', '-p', 'pqc-kit-node', '--message-format=json-render-diagnostics'];
  if (target) args.push('--target', target);
  const output = execFileSync('cargo', args, {
    cwd: directory, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 * 1024
  });
  const artifacts = output.trim().split('\n').map(line => JSON.parse(line))
    .filter(event => event.reason === 'compiler-artifact');
  const addon = artifacts.find(event => event.target.name === 'pqc_kit_node');
  const library = addon?.filenames.find(file => /\.(dll|dylib|so)$/.test(file));
  if (!library) throw new Error('Cargo did not produce a native library');
  copyFileSync(library, destination);
  return artifacts;
}

if (isEntryPoint(import.meta.url)) {
  buildAddon(new URL('pqc-kit.node', import.meta.url));
}
