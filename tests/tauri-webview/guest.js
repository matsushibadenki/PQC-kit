import { invoke } from '@tauri-apps/api/core';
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

async function checkLateReply() {
  const callbacks = window.__TAURI_INTERNALS__.callbacks;
  const get = callbacks.get;
  const seen = new Set();
  callbacks.get = function(id) {
    seen.add(id);
    return get.call(this, id);
  };
  try {
    // Rust releases the old open only after this replacement is observing.
    // Rust checks the result handle locally after the old responder returns.
    const control = trackCall(() => invoke('resume_pending'));
    const oldCallbacks = await control.promise;
    if (!seen.has(control.ids[0])) throw new Error('Replacement did not observe its own IPC reply');
    if (oldCallbacks.some(id => seen.has(id))) throw new Error('Old IPC reply reached replacement WebView');
  } finally {
    delete callbacks.get;
  }
}

async function checkOtherPanel() {
  const [ownerId, retired] = await invoke('peer_handles');
  const keys = await publicKeys();
  await expectUnusable(new PQCDocument(ownerId), keys, 'Foreign owner handle');

  if (retired) {
    await checkLateReply();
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
  await invoke('arm_pending');
  const pending = trackCall(() => envelope.open());
  pending.promise.then(
    () => invoke('finish', { result: { Err: 'Old open returned before close' } }),
    error => invoke('finish', { result: { Err: String(error) } })
  );
  await invoke('ready_to_close', { handles: [plaintext.rid, envelope.rid], callbacks: pending.ids });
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
  await invoke('finish', { result: { Ok: null } });
}

const checks = getCurrentWebview().label === 'peer' ? checkOtherPanel : checkDocuments;
checks().catch(error => invoke('finish', { result: { Err: String(error) } }));
