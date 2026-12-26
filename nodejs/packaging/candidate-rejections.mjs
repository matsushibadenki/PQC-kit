import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

// Use the downloaded candidate artifacts with the production CLI. Each
// negative check gets its own output path outside the publication directory.
const [receipts, android, windows, conformance] = process.argv.slice(2);
const filename = 'pqc-profile1.json';
const original = JSON.parse(readFileSync(join(conformance, filename)));
const jobs = JSON.parse(process.env.PQC_JOB_RESULTS);
const cli = fileURLToPath(new URL('candidate.mjs', import.meta.url));
const cases = [
  ['different commit', { ...original, commit: '0'.repeat(40) }, jobs, /conformance report source commit/],
  ['different corpus SHA-256', { ...original, corpusSha256: '0'.repeat(64) }, jobs, /conformance report corpus SHA-256/],
  ['missing report', null, jobs, /required Profile 1 conformance report/],
  ['skipped result', { ...original, results: { ...original.results,
    swift: { ...original.results.swift, result: 'skipped' } } }, jobs, /required conformance success: swift/],
  ['skipped producer', original, { ...jobs, macos: { result: 'skipped' } }, /required CI job: macos/],
];

const root = mkdtempSync(join(tmpdir(), 'pqc-conformance-rejection-'));
try {
  for (const [index, [description, report, jobResults, expected]] of cases.entries()) {
    const input = join(root, `conformance-${index}`);
    const output = join(root, `verification-${index}`);
    mkdirSync(input);
    if (report) writeFileSync(join(input, filename), JSON.stringify(report));
    const attempt = spawnSync(process.execPath, [cli, receipts, android, windows, input, output], {
      env: { ...process.env, PQC_JOB_RESULTS: JSON.stringify(jobResults) }, encoding: 'utf8',
    });
    assert.equal(attempt.status, 1, attempt.stderr);
    assert.match(attempt.stderr, expected, description);
    assert.ok(!existsSync(output), `candidate verification was created: ${description}`);
    console.log(`Rejected ${description}. No verification files were created.`);
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
