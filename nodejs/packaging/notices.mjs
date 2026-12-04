import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { directory } from '../build.mjs';

// Use the artifacts of this target's locked build, including the bundled AWS-LC sources.
function licenseFiles(root) {
  const files = [];
  for (const entry of readdirSync(root, { withFileTypes: true })) {
    const path = join(root, entry.name);
    if (entry.isDirectory()) files.push(...licenseFiles(path));
    if (entry.isFile() && /^(license|licence|copying|copyright|notice|unlicense)(?:$|[-.])/i.test(entry.name)) {
      files.push(path);
    }
  }
  return files.sort();
}

export function writeNotices(stage, artifacts) {
  const manifests = [...new Set(artifacts.filter(item => item.package_id.startsWith('registry+'))
    .map(item => item.manifest_path))].sort();
  const sections = [];
  for (const manifest of manifests) {
    const root = dirname(manifest);
    const crate = basename(root);
    const files = licenseFiles(root);
    if (!files.length && /^napi(?:-[a-z-]+)?-\d/.test(crate)) {
      // The napi-rs workspace license is omitted from these crates.io archives.
      files.push(join(directory, 'packaging', 'LICENSE-napi-rs'));
    }
    if (!files.length) throw new Error('Missing dependency notice for ' + crate);
    for (const file of files) {
      const name = file.startsWith(root) ? file.slice(root.length + 1) : basename(file);
      sections.push(crate + '/' + name + '\n\n' + readFileSync(file, 'utf8').trim());
    }
  }
  if (!sections.length) throw new Error('No registry dependency notices found');
  const sysroot = execFileSync(process.env.RUSTC || 'rustc', ['--print', 'sysroot'], { cwd: directory, encoding: 'utf8' }).trim();
  const stdNotice = ['rust', 'rustc'].map(dir => join(sysroot, 'share', 'doc', dir, 'COPYRIGHT-library.html')).find(existsSync);
  if (stdNotice) copyFileSync(stdNotice, join(stage, 'RUST-STDLIB-NOTICES.html'));
  writeFileSync(join(stage, 'THIRD-PARTY-NOTICES.txt'), sections.join('\n\n-----\n\n') + '\n');
}
