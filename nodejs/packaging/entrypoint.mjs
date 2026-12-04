import { existsSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

// Node may canonicalize import.meta.url while leaving a symlink or junction in argv.
export function isEntryPoint(url) {
  const entry = process.argv[1];
  return Boolean(entry && existsSync(entry) &&
    realpathSync.native(entry) === realpathSync.native(fileURLToPath(url)));
}
