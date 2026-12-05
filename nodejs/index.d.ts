import type { Buffer } from 'node:buffer';

export class Recipient {
  private constructor();
  static generate(): Recipient;
  static fromSeed(seed: Buffer): Recipient;
  readonly publicKey: Buffer;
  exportSeed(): Buffer;
  open(envelope: Buffer): Buffer;
  openAsync(envelope: Buffer): Promise<Buffer>;
}
export class RecipientKeyring {
  constructor(current: Recipient, previous: Recipient[]);
  readonly publicKey: Buffer;
  open(envelope: Buffer): Buffer;
  openAsync(envelope: Buffer): Promise<Buffer>;
}
export class Signer {
  private constructor();
  static generate(): Signer;
  static fromSeed(seed: Buffer): Signer;
  readonly publicKey: Buffer;
  exportSeed(): Buffer;
  sign(message: Buffer): Buffer;
  signAsync(message: Buffer): Promise<Buffer>;
  /** Pass the original UTF-8 JSON bytes and the locally configured identity. */
  respond(challengeJson: Buffer, expectedAccount: string, expectedAudience: string): Buffer;
  respondAsync(challengeJson: Buffer, expectedAccount: string, expectedAudience: string): Promise<Buffer>;
}
export function seal(publicKey: Buffer, plaintext: Buffer): Buffer;
export function sealAsync(publicKey: Buffer, plaintext: Buffer): Promise<Buffer>;
export function verify(publicKey: Buffer, message: Buffer, signature: Buffer): boolean;
export function verifyAsync(publicKey: Buffer, message: Buffer, signature: Buffer): Promise<boolean>;
export function signerKeyId(publicKey: Buffer): Buffer;
export class VerifierKeyring {
  constructor(publicKeys: Buffer[]);
  verify(keyId: Buffer, message: Buffer, signature: Buffer): boolean;
  verifyAsync(keyId: Buffer, message: Buffer, signature: Buffer): Promise<boolean>;
}
