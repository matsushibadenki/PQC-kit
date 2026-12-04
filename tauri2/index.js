import { invoke, Resource } from '@tauri-apps/api/core';

export class PQCDocument extends Resource {
  release() {
    return invoke('plugin:pqc-kit|release', { id: this.rid });
  }

  async seal(publicKey) {
    const id = await invoke('plugin:pqc-kit|seal', { id: this.rid, publicKey: Array.from(publicKey) });
    return new PQCDocument(id);
  }

  async open() {
    return new PQCDocument(await invoke('plugin:pqc-kit|open', { id: this.rid }));
  }

  async sign() {
    return Uint8Array.from(await invoke('plugin:pqc-kit|sign', { id: this.rid }));
  }

  verify(publicKey, signature) {
    return invoke('plugin:pqc-kit|verify', {
      id: this.rid, publicKey: Array.from(publicKey), signature: Array.from(signature)
    });
  }
}

export async function publicKeys() {
  const keys = await invoke('plugin:pqc-kit|public_keys');
  return { recipient: Uint8Array.from(keys.recipient), signer: Uint8Array.from(keys.signer) };
}
