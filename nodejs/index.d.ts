import type { Buffer } from 'node:buffer';

export class Recipient {
  private constructor();
  static generate(): Recipient;
  static fromSeed(seed: Buffer): Recipient;
  readonly publicKey: Buffer;
  exportSeed(): Buffer;
  open(envelope: Buffer): Buffer;
}
export class RecipientKeyring {
  constructor(current: Recipient, previous: Recipient[]);
  readonly publicKey: Buffer;
  open(envelope: Buffer): Buffer;
}
export class Signer {
  private constructor();
  static generate(): Signer;
  static fromSeed(seed: Buffer): Signer;
  readonly publicKey: Buffer;
  exportSeed(): Buffer;
  sign(message: Buffer): Buffer;
}
export function seal(publicKey: Buffer, plaintext: Buffer): Buffer;
export function verify(publicKey: Buffer, message: Buffer, signature: Buffer): boolean;
