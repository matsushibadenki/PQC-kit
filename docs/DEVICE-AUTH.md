# Device challenge–response · デバイス認証 · 设备挑战应答

**English** — Keep one `DeviceVerifier` for each account and audience. Enroll the device's dedicated signing public key through a trusted channel. The client reads the expected account and audience from its own configuration. Exchange the challenge and response over an authenticated connection. When using this proof for login, the host must associate the challenge with the login session that requested it.

**日本語** — アカウントと対象サービスの組ごとに1つの `DeviceVerifier` を保持し、信頼できる経路でデバイスの認証専用公開鍵を登録します。クライアントは自分の設定から期待するアカウントと対象サービスを読み、相手を認証した通信路でチャレンジと応答を交換します。ログインに使う場合、発行要求を行ったセッションとチャレンジの対応はホストが管理します。

**简体中文** — 每个账户和受众组合共用一个 `DeviceVerifier`。通过可信渠道登记设备专用于认证的签名公钥。客户端从自身配置读取预期账户和受众，通过已认证的连接交换挑战与应答。用于登录时，宿主须把挑战绑定到发起请求的登录会话。

```rust
use pqc_kit::{Signer, VerifierKeyring, signer_key_id};
use pqc_kit::device_auth::DeviceVerifier;

fn example() -> Result<(), Box<dyn std::error::Error>> {
    let device = Signer::generate()?;
    let enrolled = device.public_key();
    let keys = VerifierKeyring::new([&enrolled])?;
    let verifier = DeviceVerifier::new("alice", "files.example", keys)?;

    let challenge = verifier.issue(signer_key_id(&enrolled)?)?;
    let response = challenge.respond(&device, "alice", "files.example")?;
    verifier.verify(&response)?;
    assert!(verifier.verify(&response).is_err());
    Ok(())
}
```

## Signed message · 署名対象 · 签名消息

```text
ASCII("PQC-Kit/device-auth") || 0x00 || 0x01
|| nonce[32] || signer_key_id[32]
|| uint64_be(issued_at) || uint64_be(expires_at)
|| uint8(len(account_utf8)) || account_utf8
|| uint8(len(audience_utf8)) || audience_utf8
```

Account and audience are compared byte for byte, each 1–255 UTF-8 bytes. Times are Unix seconds. `Challenge` and `Response` support Serde. The client signs the binary message above with Profile 1. The response contains only the nonce and detached signature. The verifier reconstructs the message from its own issuance record.

アカウントと対象サービスはそれぞれUTF-8で1〜255バイトとし、バイト単位で照合します。時刻はUnix秒です。`Challenge` と `Response` はSerdeに対応しています。デバイスは上記バイト列にProfile 1で署名し、ノンスと分離署名を返します。検証側は自分の発行記録から署名対象を再構築します。

账户和受众各占 1–255 个 UTF-8 字节，按字节精确比较。时间使用 Unix 秒。`Challenge` 和 `Response` 支持 Serde。设备使用配置方案 1 签署上述字节，仅返回 nonce 和分离式签名。验证方根据自己的签发记录重建签名消息。

## Lifetime and enrollment · 有効期間と登録解除 · 有效期与密钥移除

- **English** — Each random challenge lasts 120 seconds and is consumed on success. Signature verification, the final expiry check and consumption share the same per-verifier lock as `replace_keys`. Removing a key discards its outstanding challenges. Other enrolled devices can finish theirs. Each instance holds up to 1,024 outstanding challenges in process memory. Restarting discards them. Multi-process deployments would need shared atomic consumption and enrollment state.
- **日本語** — チャレンジの有効期間は120秒で、認証成功時に消費します。署名検証・最後の期限判定・消費と `replace_keys` による登録更新には同じ検証器のロックを使います。登録解除した鍵の発行済みチャレンジは破棄し、他のデバイスのものは引き続き使えます。未消費の記録は検証器ごとに最大1,024件で、プロセスの再起動時に失効します。複数プロセスに拡張する場合は、鍵の登録状態と一度限りの消費を共有ストアで一貫して扱う必要があります。
- **简体中文** — 随机挑战有效期为 120 秒，验证成功后即被消费。签名验证、最后的期限检查、消费和 `replace_keys` 共用验证器的同一把锁。移除密钥会删除该密钥所有待验证的挑战，其他设备的挑战仍然有效。每个实例在进程内存中最多保存 1,024 条待验证记录，重启后全部失效。多进程部署需要在共享存储中协调原子消费与密钥登记状态。

## Test vector · 固定ベクター · 固定测试向量

[Challenge and expected bytes · 入力と期待バイト列 · 挑战与预期字节](../rust/tests/vectors/device-auth-v1.json) · [Detached signature · 分離署名 · 分离式签名](../rust/tests/vectors/device-auth-v1.sig) · [Fixture public key · テスト公開鍵 · 测试公钥](../swift/Tests/PQCKitTests/Profile1/signer.pub)

The fixture uses UTF-8 account `device-鍵`, the public Profile 1 test seed and a deterministic OpenSSL signature. The timestamp is historical so the vector checks encoding and signatures independently of the clock.

固定ベクターはアカウント `device-鍵`、公開のProfile 1テストシード、OpenSSLの決定的署名を使います。時刻を固定し、エンコードと署名を実行時の時計から独立して検証します。

固定向量使用账户 `device-鍵`、公开的配置方案 1 测试种子和 OpenSSL 确定性签名。历史时间戳使编码及签名测试独立于当前时钟。

```sh
cargo test --locked -p pqc-kit
```
