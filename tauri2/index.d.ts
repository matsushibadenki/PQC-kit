import { Resource } from '@tauri-apps/api/core';
export class PQCDocument extends Resource {
  /** Release this WebView's document handle using pqc-kit:allow-release. */
  release(): Promise<void>;
  seal(publicKey: Uint8Array): Promise<PQCDocument>;
  open(): Promise<PQCDocument>;
  sign(): Promise<Uint8Array>;
  verify(publicKey: Uint8Array, signature: Uint8Array): Promise<boolean>;
}
export function publicKeys(): Promise<{ recipient: Uint8Array, signer: Uint8Array }>;
