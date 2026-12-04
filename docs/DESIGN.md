# Profile 1 · プロファイル1 · 配置方案 1

## Architecture · 構成 · 架构

**English** — RustCrypto X-Wing handles encapsulation. AWS-LC handles signatures, key derivation, hashing, randomness for seeds and nonces, and authenticated encryption. Node-API and Tauri share the Rust crate. Swift uses Apple CryptoKit directly to avoid native packaging in Apple apps. The X-Wing wire revision is fixed at draft 06 for provider interoperability. A future incompatible change needs a new suite identifier.

**日本語** — RustではRustCryptoのX-Wingで鍵をカプセル化し、AWS-LCで署名、鍵導出、ハッシュ、シード・ノンスの乱数生成と認証付き暗号化を行います。Node.jsとTauriは同じRustクレートを呼びます。SwiftはAppleアプリへの組み込みを簡単にするためCryptoKitを直接利用します。両実装が扱えるX-Wing草案第06版に固定し、互換性が変わる場合は新しい方式IDを割り当てます。

**简体中文** — Rust 通过 RustCrypto X-Wing 封装密钥，使用 AWS-LC 完成签名、密钥派生、哈希、种子与 nonce 的随机生成及认证加密。Node.js 和 Tauri 共用 Rust 实现。Swift 直接使用 CryptoKit，方便 Apple 应用集成。为保证互操作性，X-Wing 固定使用草案第 06 版。未来不兼容的变更须使用新的方案标识符。

[Apple CryptoKit](https://developer.apple.com/documentation/cryptokit/xwingmlkem768x25519) · [RustCrypto X-Wing 0.1.1](https://docs.rs/x-wing/0.1.1/x_wing/) · [X-Wing draft 06](https://datatracker.ietf.org/doc/html/draft-connolly-cfrg-xwing-kem-06) · [AWS-LC signatures](https://docs.rs/aws-lc-rs/1.19.0/aws_lc_rs/signature/) · [FIPS 203](https://doi.org/10.6028/NIST.FIPS.203) · [FIPS 204](https://doi.org/10.6028/NIST.FIPS.204)

[Drafts 06–11 and the Profile 1 suite ID · 草案06〜11と方式IDの判断 · 草案 06–11 与 Profile 1 方案标识符](XWING-REVISIONS.md)

## Binary format · バイナリ形式 · 二进制格式

All offsets and lengths are in bytes. 位置と長さはバイト単位です。偏移量和长度均以字节为单位。 `||` denotes concatenation（連結、拼接）.

| Envelope · 暗号文 · 密文 | Offset | Bytes |
| --- | ---: | ---: |
| ASCII `PQCE` | 0 | 4 |
| Version `0x01` | 4 | 1 |
| Suite `0x01` | 5 | 1 |
| SHA-256(raw X-Wing public key) | 6 | 32 |
| X-Wing encapsulation | 38 | 1120 |
| AES-GCM nonce | 1158 | 12 |
| AES-GCM ciphertext | 1170 | N |
| AES-GCM tag | 1170 + N | 16 |

```text
header = envelope[0..1170]                 # end exclusive
key = HKDF-SHA384(IKM = X-Wing shared secret, salt = header,
                  info = ASCII("PQC-Kit/envelope/key"), L = 32)
(ciphertext, tag) = AES-256-GCM(key, nonce, plaintext, AAD = header)
```

| Detached signature · 分離署名 · 分离式签名 | Offset | Bytes |
| --- | ---: | ---: |
| ASCII `PQCS` followed by `01 01` (hex) | 0 | 6 |
| Ed25519 signature | 6 | 64 |
| ML-DSA-65 signature (pure, empty context) | 70 | 3309 |

```text
recipient.publicKey = X-Wing encapsulation key (1216 bytes)
recipient.seed      = X-Wing seed (32 bytes)
signer.publicKey    = Ed25519 public key (32) || ML-DSA-65 public key (1952)
signer.seed         = Ed25519 seed (32) || ML-DSA-65 seed (32)
signed bytes        = ASCII("PQCS") || 0x01 || 0x01 || SHA-256(signer.publicKey) || message
accept              = Ed25519.verify(signed bytes) AND ML-DSA-65.verify(signed bytes)
```

## Trust boundaries · 信頼の境界 · 信任边界

**English** — Each seal generates a fresh encapsulation and nonce. Open authenticates the header and ciphertext before returning plaintext. Signature verification binds both public keys to the same exact message bytes. Unknown versions and suites fail closed. Public keys need an authenticated distribution channel. Anyone can encrypt, and valid messages can be replayed. Applications that need sender authentication or freshness must verify signatures and track freshness in their signed content. Protect exported seeds in the platform keystore. The envelope and signature framing are specific to this project and await independent review.

**日本語** — 暗号化のたびにカプセル化とノンス生成を行い、復号時にはヘッダーと暗号文の認証に成功してから平文を返します。署名は両方の公開鍵とメッセージの正確なバイト列を結び付けます。未知の版や方式は拒否します。公開鍵は本人性を確認できる経路で配布してください。誰でも暗号化でき、有効なメッセージは再送できます。送信者確認や再送防止が必要な用途では、署名を検証し、署名対象の識別子や時刻を利用側で照合します。秘密シードはプラットフォームの鍵保管機構で保護してください。暗号文・署名の格納形式はこのプロジェクト独自のもので、第三者レビューは未実施です。

**简体中文** — 每次加密都重新封装密钥并生成 nonce。解密会先验证标头和密文，再返回明文。签名将两个公钥与消息的确切字节绑定。遇到未知版本或方案即拒绝处理。请通过经过身份验证的渠道分发公钥。任何人都可以加密，合法消息也可以被重放。需要验证发送方或防止重放时，应用应验证签名，并检查已签名内容中的标识符或时间。导出的种子应存入平台的安全密钥存储。密文和签名的封装格式由本项目定义，尚待独立审查。

[Authenticated document delivery · 送信者認証付き文書配信 · 发送方认证文档投递](AUTHENTICATED-MESSAGES.md)

## Profile 1 review material · プロファイル1のレビュー資料 · 配置方案 1 审查资料

| Area | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| Key routing | Read the 32-byte recipient ID only after checking the prefix and minimum length. Select one retained key by exact ID. Release plaintext only after GCM authenticates the entire header. | 版・方式・最小長を確認し、32バイトの鍵IDで受信鍵を1本選びます。ヘッダー全体のGCM認証に成功してから平文を返します。 | 检查版本、方案和最小长度后，根据完整的32字节 ID 选择一个接收密钥。仅在 GCM 验证整个标头后返回明文。 |
| Retention | The visible ID links envelopes for the same recipient. Retaining old seeds also retains the ability to decrypt recorded traffic for those keys. | 平文の鍵IDから同じ受信鍵宛ての暗号文を関連付けられます。旧シードを保管する期間は、記録済みの暗号文も復号できます。 | 可见的密钥 ID 能关联发往同一密钥的密文。保留旧种子期间，使用它加密的历史消息仍可解密。 |
| Review scope | Independently assess the draft-06 KEM to HKDF/GCM composition, the signature transcript binding, and how the consuming application authenticates rotated public keys. | 第三者による確認対象は、草案第06版KEMとHKDF・GCMの組み合わせ、署名対象への鍵の結び付け、利用側が更新後の公開鍵の本人性を確認する方法です。 | 独立审查范围包括草案第06版 KEM 与 HKDF、GCM 的组合，签名输入与密钥的绑定，以及应用如何验证轮换后公钥的身份。 |

### Frozen bytes · 固定テストデータ · 固定测试数据

The seven binary files under the Swift **test** target are shared by the Rust, Swift and Node.js tests. They contain public test seeds. The first upstream X-Wing vector supplies the recipient, encapsulation and shared secret. A separate generator uses Node crypto for HKDF, AES-GCM and Ed25519, and the OpenSSL CLI for deterministic ML-DSA-65. The detached signature covers the complete envelope. The production signing and encryption APIs continue to use their providers' randomness.

7個のバイナリはSwiftのテストターゲットにまとめ、Rust・Swift・Node.jsのテストで共用します。シードは公開のテスト専用品です。X-Wingの既知解の先頭例から受信鍵・カプセル化・共有秘密を取得し、Node標準暗号APIとOpenSSLで暗号文とその全体を覆う署名を独立に生成します。固定乱数の利用は再現テストに限ります。

7个二进制文件仅位于 Swift 测试目标，由 Rust、Swift 和 Node.js 测试共用。其中的种子是公开测试值。接收密钥、封装和共享秘密取自第一组 X-Wing 已知答案，随后由 Node 标准加密接口和 OpenSSL 独立生成密文及覆盖完整密文的签名。固定随机输入仅用于复现测试。

[Binary fixtures](../swift/Tests/PQCKitTests/Profile1/) · [Independent generator](../tests/profile1-reference.mjs) · [Pinned X-Wing corpus](https://docs.rs/crate/x-wing/0.1.1/source/tests/test-vectors.json) · [OpenSSL deterministic test mode](https://docs.openssl.org/3.5/man7/EVP_SIGNATURE-ML-DSA/)

From the repository root, use Node.js and OpenSSL 3.5+ on PATH to verify the bundled corpus SHA-256 and compare all seven files byte for byte.

ルートでNode.jsとOpenSSL 3.5以降を使い、同梱データのSHA-256と7ファイルの全バイトを照合できます。

在仓库根目录使用 Node.js 和 OpenSSL 3.5 及以上版本，即可校验随附样本的 SHA-256 并逐字节比对七个文件。

```sh
node tests/profile1-reference.mjs swift/Tests/PQCKitTests/XWing/test-vectors.json
```
