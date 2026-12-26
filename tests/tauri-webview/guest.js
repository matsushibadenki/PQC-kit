import { invoke } from '@tauri-apps/api/core';
import { checkConformance } from './conformance.js';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { PQCDocument, publicKeys } from 'pqc-kit-tauri';

async function expectUnknown(operation, description) {
  try {
    await operation();
  } catch (error) {
    if (String(error) === 'unknown document') return;
    throw new Error(description + ': ' + String(error));
  }
  throw new Error(description + ' unexpectedly succeeded');
}

async function expectUnusable(doc, keys, description) {
  await expectUnknown(() => doc.sign(), description + ' sign');
  await expectUnknown(() => doc.verify(keys.signer, new Uint8Array()), description + ' verify');
  await expectUnknown(() => doc.seal(keys.recipient), description + ' seal');
  await expectUnknown(() => doc.open(), description + ' open');
  await expectUnknown(() => doc.release(), description + ' release');
}

// Tauri exposes its callback map for debugging. Observe the actual transport
// without replacing its callbacks, generating IDs, or changing IPC payloads.
function trackCall(start) {
  const callbacks = window.__TAURI_INTERNALS__.callbacks;
  const before = new Set(callbacks.keys());
  const promise = start();
  const ids = [...callbacks.keys()].filter(id => !before.has(id));
  if (ids.length !== 2) throw new Error('Expected success and error callbacks for one invoke');
  return { promise, ids };
}

async function checkLateReply(keys) {
  const input = await invoke('replacement_input');
  const doc = input && new PQCDocument(input[0]);
  const useKey = () => input[1] ? doc.sign() : doc.open();
  const callbacks = window.__TAURI_INTERNALS__.callbacks;
  const get = callbacks.get;
  const seen = new Set();
  callbacks.get = function(id) {
    seen.add(id);
    return get.call(this, id);
  };
  try {
    // Rust releases the original request only after this replacement is observing.
    const replacement = doc && useKey().then(
      () => { throw new Error('Replacement accepted the old approval'); },
      error => { if (error !== 'approval denied') throw error; }
    );
    const control = trackCall(() => invoke('resume_pending', { replacementId: doc?.rid }));
    const oldCallbacks = await control.promise;
    if (!seen.has(control.ids[0])) throw new Error('Replacement did not observe its own IPC reply');
    if (doc) {
      await replacement;
      const retry = useKey();
      await invoke('approve_retry', { id: doc.rid });
      const result = await retry;
      if (input[1]) {
        if (!await doc.verify(keys.signer, result)) throw new Error('Freshly approved signature is invalid');
      } else {
        const sample = new PQCDocument(await invoke('sample_document', { archived: false }));
        try {
          if (!await result.verify(keys.signer, await sample.sign())) throw new Error('Freshly approved plaintext differs');
        } finally {
          await result.release();
          await sample.release();
        }
      }
    }
    const damaged = new PQCDocument(await invoke('damaged_envelope'));
    try {
      const rejected = trackCall(() => damaged.open());
      await rejected.promise.then(
        () => { throw new Error('Damaged envelope opened in replacement'); },
        error => {
          if (error !== 'invalid or unauthenticated envelope') throw error;
        }
      );
      if (!seen.has(rejected.ids[1])) throw new Error('Replacement did not observe its own error callback');
    } finally {
      await damaged.release();
    }
    if (oldCallbacks.some(id => seen.has(id))) throw new Error('Old IPC reply reached replacement WebView');
  } finally {
    delete callbacks.get;
    if (doc) await doc.release();
  }
}

async function checkOtherPanel() {
  const [ownerId, retired] = await invoke('peer_handles');
  const keys = await publicKeys();
  await expectUnusable(new PQCDocument(ownerId), keys, 'Foreign owner handle');

  if (retired) {
    await checkLateReply(keys);
    for (const id of retired) {
      await expectUnusable(new PQCDocument(id), keys, 'Handle from the closed panel');
    }
  }

  // The host now explicitly attaches the same Rust document to this panel.
  const shared = new PQCDocument(await invoke('sample_document', { archived: false }));
  try {
    const signature = await shared.sign();
    if (!await shared.verify(keys.signer, signature)) throw new Error('Peer could not verify its own document');
  } finally {
    await shared.release();
  }
  await expectUnknown(() => shared.sign(), 'Sign after peer release');

  if (retired) {
    await invoke('finish', { result: { Ok: null } });
    return;
  }
  // Keep both entries live until the native window closes.
  const plaintext = new PQCDocument(await invoke('sample_document', { archived: false }));
  const envelope = await plaintext.seal(keys.recipient);
  const signature = await plaintext.sign();
  const opened = await envelope.open();
  try {
    if (!await opened.verify(keys.signer, signature)) throw new Error('Peer handles unusable before close');
  } finally {
    await opened.release();
  }
  const [id, sign] = await invoke('arm_pending', { envelope: envelope.rid });
  const input = new PQCDocument(id);
  const pending = trackCall(() => sign ? input.sign() : input.open());
  pending.promise.then(
    () => invoke('finish', { result: { Err: 'Old command returned before close' } }),
    error => invoke('finish', { result: { Err: String(error) } })
  );
  await invoke('ready_to_close', { input: id, handles: [plaintext.rid, envelope.rid], callbacks: pending.ids });
}

async function checkDocuments() {
  const keys = await publicKeys();
  const input = new PQCDocument(await invoke('sample_document', { archived: false }));
  const live = [input];
  try {
    const signature = await input.sign();
    await invoke('close_peer', { id: input.rid });
    if (!await input.verify(keys.signer, signature)) throw new Error('Owner handle lost while peer was closed');
    await invoke('reopen_peer');
    if (!await input.verify(keys.signer, signature)) throw new Error('Owner handle lost after peer reopened');
    const encrypted = await input.seal(keys.recipient);
    live.push(encrypted);
    const recovered = await encrypted.open();
    live.push(recovered);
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
    await expectUnknown(() => doc.sign(), 'Sign after owner release');
  }
  if (await invoke('conformance_enabled')) await checkConformance();
  await invoke('finish', { result: { Ok: null } });
}

const checks = getCurrentWebview().label === 'peer' ? checkOtherPanel : checkDocuments;
checks().catch(error => invoke('finish', { result: { Err: String(error) } }));
