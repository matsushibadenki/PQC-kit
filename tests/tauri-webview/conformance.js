import { invoke } from '@tauri-apps/api/core';
import { PQCDocument } from 'pqc-kit-tauri';
import corpus from '../../swift/Tests/PQCKitTests/Profile1/conformance-v1.json';
import envelope from '../../swift/Tests/PQCKitTests/Profile1/envelope.bin';
import signature from '../../swift/Tests/PQCKitTests/Profile1/signature.bin';
import publicKey from '../../swift/Tests/PQCKitTests/Profile1/signer.pub';

export async function checkConformance() {
  const passed = [];
  for (const item of corpus.cases) {
    const open = item.operation === 'open';
    let input = Uint8Array.from(open ? envelope : signature);
    const message = Uint8Array.from(envelope);
    let key = publicKey;
    switch (item.mutation) {
      case 'original': break;
      case 'flip': input[item.at] ^= 1; break;
      case 'truncate': input = input.slice(0, item.at); break;
      case 'appendZero': input = Uint8Array.of(...input, 0); break;
      case 'flipMessage': message[item.at] ^= 1; break;
      case 'truncateKey': key = key.slice(0, item.at); break;
      default: throw new Error(`Unknown mutation in ${item.id}`);
    }
    const doc = new PQCDocument(await invoke('conformance_document', { bytes: [...(open ? input : message)] }));
    try {
      if (open && item.expected === 'plaintext') {
        const recovered = await doc.open();
        try {
          if (!await invoke('conformance_plaintext', { id: recovered.rid })) throw new Error('Plaintext differs');
        } finally {
          await recovered.release();
        }
      } else if (open && item.expected === 'reject') {
        await doc.open().then(async recovered => {
          await recovered.release();
          throw new Error('Unexpected plaintext');
        }, error => {
          if (String(error) !== 'invalid or unauthenticated envelope') throw error;
        });
      } else if (item.operation === 'verify' && ['valid', 'reject'].includes(item.expected)) {
        if (await doc.verify(key, input) !== (item.expected === 'valid')) throw new Error('Unexpected signature result');
      } else {
        throw new Error('Unknown operation or expected outcome');
      }
    } catch (error) {
      throw new Error(`${item.id}: ${error}`);
    } finally {
      await doc.release();
    }
    passed.push(item.id);
  }
  await invoke('conformance_passed', { cases: passed });
}
