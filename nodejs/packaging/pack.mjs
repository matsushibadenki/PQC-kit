import { createHash } from 'node:crypto';
import { appendFileSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { buildAddon, directory } from '../build.mjs';
import { writeNotices } from './notices.mjs';
import { runNpm, verifyArchive } from './verify.mjs';

const { platform, arch } = process;
const cpu = { arm64: 'aarch64', x64: 'x86_64' }[arch];
const system = { darwin: 'apple-darwin', linux: 'unknown-linux-gnu', win32: 'pc-windows-msvc' }[platform];
if (!cpu || !system) throw new Error('Unsupported packaging target: ' + platform + '-' + arch);
if (platform === 'linux' && !process.report.getReport().header.glibcVersionRuntime) {
  throw new Error('The Linux package requires a glibc build host');
}
const libc = platform === 'linux' ? 'glibc' : undefined;
const suffix = [platform, arch, libc].filter(Boolean).join('-');
if (process.env.PQC_EXPECT_TARGET && process.env.PQC_EXPECT_TARGET !== suffix) {
  throw new Error('Expected ' + process.env.PQC_EXPECT_TARGET + ' but this Node.js process builds ' + suffix);
}
const dist = join(directory, 'dist');
mkdirSync(dist, { recursive: true });
const work = mkdtempSync(join(dist, '.pack-'));
try {
  const stage = join(work, 'package');
  mkdirSync(stage);
  const { name, version, license, engines, main, types } = JSON.parse(readFileSync(join(directory, 'package.json')));
  const manifest = { name, version, private: true, license, engines, main, types, os: [platform], cpu: [arch] };
  if (libc) manifest.libc = libc;
  writeFileSync(join(stage, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
  for (const file of [main, types]) copyFileSync(join(directory, file), join(stage, file));
  copyFileSync(join(directory, '..', 'LICENSE'), join(stage, 'LICENSE'));
  copyFileSync(join(directory, '..', 'docs', 'NODE-DISTRIBUTION.md'), join(stage, 'README.md'));
  const artifacts = buildAddon(join(stage, 'pqc-kit.node'), cpu + '-' + system);
  writeNotices(stage, artifacts);

  const [packed] = JSON.parse(runNpm(stage, join(work, 'npm-cache'), ['pack', '--json', '--pack-destination', work]));
  const archive = join(work, packed.filename);
  verifyArchive(archive);

  const filename = name + '-' + version + '-' + suffix + '.tgz';
  const destination = join(dist, filename);
  const sha256 = createHash('sha256').update(readFileSync(archive)).digest('hex');
  renameSync(archive, destination);
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, `filename=${filename}\nsha256=${sha256}\n`);
  }
  console.log('Verified ' + destination + '\nSHA-256 ' + sha256);
} finally {
  rmSync(work, { recursive: true, force: true });
}
