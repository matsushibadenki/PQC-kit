// Run by the Rust verifier's node_client_exchange integration test.
const { readFileSync, writeFileSync } = require('node:fs');
const { join } = require('node:path');
const { Signer } = require('../nodejs/index.cjs');

async function exchange(directory) {
  const seed = readFileSync(join(__dirname, '../swift/Tests/PQCKitTests/Profile1/signer.seed'));
  const signer = Signer.fromSeed(seed);
  for (const name of ['frozen', 'live']) {
    const json = readFileSync(join(directory, name + '.challenge'));
    const response = await signer.respondAsync(json, 'device-鍵', 'files.example');
    writeFileSync(join(directory, name + '.response'), response);
  }
}
exchange(process.argv[2]).catch(error => { console.error(error); process.exitCode = 1; });
