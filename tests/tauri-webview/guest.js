import { invoke } from '@tauri-apps/api/core';
import { PQCDocument, publicKeys } from 'pqc-kit-tauri';

async function checkDocuments() {
  const keys = await publicKeys();
  const input = new PQCDocument(await invoke('sample_document', { archived: false }));
  const live = [input];
  try {
    const encrypted = await input.seal(keys.recipient);
    live.push(encrypted);
    const recovered = await encrypted.open();
    live.push(recovered);
    const signature = await input.sign();
    if (!await recovered.verify(keys.signer, signature)) throw new Error('Recovered document differs');
    if (await encrypted.verify(keys.signer, signature)) throw new Error('Ciphertext verified as plaintext');
    const archived = new PQCDocument(await invoke('sample_document', { archived: true }));
    live.push(archived);
    const previous = await archived.open();
    live.push(previous);
    if (!await previous.verify(keys.signer, signature)) throw new Error('Archived document differs');
  } finally {
    await Promise.all(live.map(doc => doc.release()));
  }
  for (const doc of live) {
    try {
      await doc.sign();
    } catch (error) {
      if (String(error) === 'unknown document') continue;
      throw error;
    }
    throw new Error('Released document can still sign');
  }
}

checkDocuments().then(
  () => invoke('finish', { result: { Ok: null } }),
  error => invoke('finish', { result: { Err: String(error) } })
);
