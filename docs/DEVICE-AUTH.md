# Device challenge–response · デバイス認証 · 设备挑战应答

**English** — Keep one `DeviceVerifier` for each account and audience. Enroll the device's dedicated signing public key through a trusted channel. The client reads the expected account and audience from its own configuration. Exchange the challenge and response over an authenticated connection. For login, generate one `LoginSession` when the host starts the login attempt and keep it in server-side session state. Use `issue_for_session` and `verify_for_session` with the binding retrieved from the current request’s server-side session. Only challenge and response bytes travel to and from the device.

**日本語** — アカウントと対象サービスの組ごとに1つの `DeviceVerifier` を保持し、信頼できる経路でデバイスの認証専用公開鍵を登録します。クライアントは自分の設定から期待するアカウントと対象サービスを読み、相手を認証した通信路でチャレンジと応答を交換します。ログイン開始時にホストで `LoginSession` を1つ生成し、サーバー側のセッションに保存します。発行と検証では、現在の要求に対応するセッションからこの値を取り出し、`issue_for_session` と `verify_for_session` に渡します。デバイスとの間で交換するのはチャレンジと応答だけです。

**简体中文** — 每个账户和受众组合共用一个 `DeviceVerifier`。通过可信渠道登记设备专用于认证的签名公钥。客户端从自身配置读取预期账户和受众，通过已认证的连接交换挑战与应答。登录开始时，宿主生成一个 `LoginSession`，并将其保存在服务端会话中。签发与验证时，从当前请求对应的服务端会话取出该值，传给 `issue_for_session` 和 `verify_for_session`。设备端仅收发挑战和应答。

```rust
use pqc_kit::{Signer, VerifierKeyring, signer_key_id};
use pqc_kit::device_auth::{DeviceVerifier, LoginSession};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let device = Signer::generate()?;
    let enrolled = device.public_key();
    let keys = VerifierKeyring::new([&enrolled])?;
    let verifier = DeviceVerifier::new("alice", "files.example", keys)?;

    let login = LoginSession::generate()?;
    let challenge = verifier.issue_for_session(signer_key_id(&enrolled)?, &login)?;
    let response = challenge.respond(&device, "alice", "files.example")?;
    let other_login = LoginSession::generate()?;
    assert!(verifier.verify_for_session(&response, &other_login).is_err());
    verifier.verify_for_session(&response, &login)?;
    assert!(verifier.verify_for_session(&response, &login).is_err());

    let next = verifier.issue_for_session(signer_key_id(&enrolled)?, &other_login)?;
    let signed = next.respond(&device, "alice", "files.example")?;
    other_login.end();
    assert!(verifier.verify_for_session(&signed, &other_login).is_err());
    Ok(())
}
```

The verifier stores the login binding alongside the nonce. A submission in another session returns `AuthError::Rejected` and leaves the original session’s challenge available. The existing `issue` / `verify` methods accept unbound flows. Mixing the two API pairs is rejected in both directions. The host must check that the login session is still active before granting access.

検証器はログインセッションとの対応をノンスと一緒に保持します。別セッションから提出すると `AuthError::Rejected` を返し、発行元のチャレンジは消費されません。従来の `issue` / `verify` はセッションに結び付けない用途で利用できます。2組のAPIを交差させた検証はどちらの方向も拒否します。アクセスを許可する際は、ホスト側でもログインセッションが有効であることを確認してください。

验证器将登录会话与 nonce 一同记录。其他会话提交应答会得到 `AuthError::Rejected`，原会话的挑战仍可使用。原有的 `issue` / `verify` 用于无需会话绑定的流程。两组 API 交叉使用时均会拒绝验证。授权访问前，宿主还须确认当前登录会话仍然有效。

## Swift device client · Swiftデバイスクライアント · Swift 设备客户端

Pass the Rust challenge JSON directly to the device’s enrolled `Signer`. Read the expected account and audience from the device’s trusted settings. Swift compares their UTF-8 bytes and checks the full signing key ID before signing. Submit the returned JSON on the same login session. The Rust verifier enforces expiry and one-time use.

Rustから受け取ったチャレンジJSONを、登録済みデバイスの `Signer` に渡します。期待するアカウントと対象サービスは端末の信頼できる設定から取得します。Swiftは両方をUTF-8バイト単位で照合し、署名鍵IDの全バイトが一致することを確認してから署名します。返されたJSONを同じログインセッションで提出してください。期限と一度限りの受理はRust検証器が判定します。

将 Rust 签发的挑战 JSON 直接传给已登记设备的 `Signer`。从设备可信配置读取预期账户和受众。Swift 在签名前逐字节比对两者的 UTF-8 编码，并核对完整的签名密钥标识。通过同一登录会话提交返回的 JSON，由 Rust 验证器检查有效期并保证应答只能被接受一次。

```swift
import Foundation
import PQCKit

func deviceResponse(challengeJSON: Data, enrolledSigner: Signer,
                    configuredAccount: String, configuredAudience: String) throws -> Data {
    try enrolledSigner.respond(to: challengeJSON, expectedAccount: configuredAccount,
                               expectedAudience: configuredAudience)
}
```

`DeviceAuthError.invalidChallenge` covers malformed challenges. `DeviceAuthError.contextMismatch` indicates a different account, audience or signing key. The response contains the nonce and signature as JSON byte arrays.

形式が不正なチャレンジは `DeviceAuthError.invalidChallenge`、アカウント・対象サービス・署名鍵の不一致は `DeviceAuthError.contextMismatch` になります。応答にはノンスと署名をJSONのバイト配列として格納します。

挑战格式错误时抛出 `DeviceAuthError.invalidChallenge`，账户、受众或签名密钥不匹配时抛出 `DeviceAuthError.contextMismatch`。应答中的 nonce 和签名均为 JSON 字节数组。

```sh
cargo test --locked -p pqc-kit --test device_auth swift_client_exchange -- --ignored --exact
```

## Node.js device client · Node.jsデバイスクライアント · Node.js 设备客户端

Pass the original UTF-8 challenge body as a `Buffer`. Rust reads both timestamps as unsigned 64-bit integers. Parsing and re-encoding the challenge with JavaScript `Number` can round those values. Use the enrolled signer and the account and audience from trusted local configuration. Send the returned JSON bytes on the issuing login session.

チャレンジのHTTP本文を元のUTF-8バイト列のまま `Buffer` で渡します。Rust側で2つの時刻を符号なし64ビット整数として読み取ります。JavaScriptの `Number` を経由してJSONを組み直すと、大きな時刻値が丸められます。登録済みの署名鍵と端末設定のアカウント・対象サービスを使い、返されたJSONを発行元のログインセッションで提出してください。

将挑战的原始 UTF-8 响应体作为 `Buffer` 传入。Rust 会把两个时间戳读取为无符号 64 位整数。使用 JavaScript 的 `Number` 解析并重新编码 JSON 可能导致精度损失。使用已登记的签名密钥和本机可信配置的账户与受众，在签发挑战的登录会话中提交返回的 JSON 字节。

```js
async function deviceResponse(challengeHttpResponse, enrolledSigner, account, audience) {
  const challenge = Buffer.from(await challengeHttpResponse.arrayBuffer());
  return enrolledSigner.respondAsync(challenge, account, audience);
}
```

The synchronous method is `Signer.respond`. Both methods check the account, audience and full signing key ID before signing. The asynchronous method copies the input bytes at submission.

同期版は `Signer.respond` です。どちらも署名前にアカウント・対象サービス・署名鍵ID全体を照合します。非同期版は呼び出し時の入力バイト列をコピーして使います。

同步方法为 `Signer.respond`。两种方法都在签名前核对账户、受众和完整的签名密钥标识。异步方法在调用时复制输入字节。

```sh
npm --prefix nodejs run build
cargo test --locked -p pqc-kit --test device_auth node_client_exchange -- --ignored --exact
```

## Android Java

[`PqcKit.respond` usage and emulator test · Java APIの使い方とエミュレータでの検証 · Java API 用法及模拟器验证](ANDROID.md#device-login--デバイス認証--设备认证)

## Ending a login · ログインの終了 · 结束登录

**English** — When the host cancels or expires a login, call `login.end()` before discarding its session state. This ends every clone in the process. New challenges are rejected, and an in-flight response is rejected if the login ends before the verifier’s final session check. An acceptance that already passed this check still requires the host’s usual session check before granting access. The verifier reclaims outstanding slots for ended logins before checking capacity for the next eligible issuance request. Start a new login with `LoginSession::generate()`.

**日本語** — ログインの取消やセッション期限切れの際は、ホスト側のセッション情報を破棄する前に `login.end()` を呼びます。同じプロセスの複製にも終了が反映され、新規発行を拒否します。検証中でも、最終のセッション確認より先に終了すればその応答は拒否されます。すでに最終確認を通過した要求へのアクセス許可は、ホスト側のセッション管理で判断します。検証器は次に有効な鍵とセッションで発行を試みる際、終了済みの未消費チャレンジを除いて空き枠を計算します。再ログイン時は `LoginSession::generate()` で新しいセッションを生成してください。

**简体中文** — 宿主取消登录或使会话过期时，应先调用 `login.end()` 再清除会话状态。结束操作对进程内的所有副本生效，此后拒绝签发新挑战。若登录在验证器最后检查会话之前结束，正在验证的应答也会被拒绝。已通过最终检查的请求仍由宿主在授权时确认会话有效。验证器在下一次符合签发条件的请求中回收已结束会话占用的挑战名额。重新登录时用 `LoginSession::generate()` 创建新会话。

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

- **English** — Each random challenge lasts 120 seconds and is consumed on success. Signature verification, the final expiry check and consumption share the same per-verifier lock as `replace_keys`. Removing a key discards its outstanding challenges. Other enrolled devices can finish theirs. Each instance holds up to 1,024 outstanding challenges in process memory. Restarting discards them. Use the PostgreSQL backend below when several processes handle one login.
- **日本語** — チャレンジの有効期間は120秒で、認証成功時に消費します。署名検証・最後の期限判定・消費と `replace_keys` による登録更新には同じ検証器のロックを使います。登録解除した鍵の発行済みチャレンジは破棄し、他のデバイスのものは引き続き使えます。未消費の記録は検証器ごとに最大1,024件で、プロセスの再起動時に失効します。複数プロセスでログインを扱う場合は、次のPostgreSQL版を利用できます。
- **简体中文** — 随机挑战有效期为 120 秒，验证成功后即被消费。签名验证、最后的期限检查、消费和 `replace_keys` 共用验证器的同一把锁。移除密钥会删除该密钥所有待验证的挑战，其他设备的挑战仍然有效。每个实例在进程内存中最多保存 1,024 条待验证记录，重启后全部失效。多个进程处理同一登录时，可使用下述 PostgreSQL 后端。

## PostgreSQL across hosts · 複数ホストでの利用 · 跨主机使用 PostgreSQL

**English** — Enable the Rust feature `postgres-device-auth`. Install `SCHEMA_SQL` once as the schema owner. Connect both hosts to the same writable PostgreSQL database over authenticated TLS. Configure each verifier with the trusted account and audience. Keep the `SessionId` in shared server-side login state and retrieve it from the current request’s session. Call `end_session` on cancellation, logout or session expiry. Removing a key invalidates its outstanding challenges even if the same key is enrolled again.

**日本語** — Rustの `postgres-device-auth` 機能を有効にし、スキーマ所有者として `SCHEMA_SQL` を一度適用します。両ホストを認証付きTLSで同じ書き込み可能なPostgreSQLに接続し、検証器には信頼できるアカウントと対象サービスを設定します。`SessionId` はサーバー間で共有するログイン状態に保存し、現在の要求のセッションから取得します。取消・ログアウト・セッション期限切れの際は `end_session` を呼びます。鍵の登録解除で発行済みチャレンジは失効し、同じ鍵を再登録しても復活しません。

**简体中文** — 启用 Rust 的 `postgres-device-auth` 功能，由架构所有者执行一次 `SCHEMA_SQL`。两台主机通过经过身份验证的 TLS 连接同一个可写的 PostgreSQL 数据库，并使用可信的账户和受众配置验证器。将 `SessionId` 保存在服务端共享的登录状态中，处理请求时从当前会话读取。取消登录、退出或会话过期时调用 `end_session`。移除密钥会使其已签发的挑战失效，重新登记同一密钥也无法恢复这些挑战。

### Shared login deadline · 共有ログインの有効期限 · 共享登录有效期

**English** — A login attempt expires five minutes after `start_session` on the database clock. Issuing a challenge leaves that deadline unchanged. Both the login and the 120-second challenge must still be valid when PostgreSQL consumes the response, even if the issuer is offline. Starting a login or successfully issuing a challenge reclaims up to 32 expired sessions for that account and audience. Challenges tied to expired sessions release their slots on issuance.

**日本語** — ログイン試行の有効期限は、DB時刻で `start_session` から5分です。チャレンジを発行しても期限は延びません。発行元ホストが停止していても、応答を消費する時点でログインと120秒のチャレンジの両方が有効である必要があります。ログイン開始またはチャレンジ発行の成功時には、同じアカウント・対象サービスの期限切れセッションを最大32件回収します。発行時には、期限切れセッションに紐づくチャレンジの枠も解放します。

**简体中文** — 登录尝试从 `start_session` 起按数据库时钟计时，五分钟后到期。签发挑战不会延长登录期限。即使签发主机离线，PostgreSQL 消费应答时，登录和有效期为 120 秒的挑战也必须同时有效。开始登录或成功签发挑战时，系统会为同一账户和受众回收最多 32 个过期会话。签发时还会释放过期会话所占的挑战名额。

**Upgrade from a schema without login deadlines** — Stop all old authentication hosts, reapply `SCHEMA_SQL` as the owner, then start the updated hosts. Sessions created by the old schema have no recorded start time and expire on migration. Enrolled keys remain available. Reapplying the schema preserves deadlines already set.

**ログイン期限のないスキーマからの移行** — 旧版の認証ホストをすべて停止し、所有者として `SCHEMA_SQL` を再適用してから新版を起動します。旧スキーマには開始時刻がないため、移行前のログイン試行は失効し、登録鍵は引き続き利用できます。設定済みの期限は再適用しても維持されます。

**从没有登录期限的架构升级** — 停止所有旧版认证主机，以架构所有者身份重新执行 `SCHEMA_SQL`，然后启动新版主机。旧架构未记录登录开始时间，迁移会使旧登录尝试失效。已登记的密钥仍可使用，重复执行架构脚本会保留已设置的期限。

**Runtime grants · 実行ロールの権限 · 运行角色权限** (`auth_host`)

```sql
GRANT USAGE ON SCHEMA pqc_device_auth TO auth_host;
GRANT SELECT, INSERT, UPDATE (account) ON pqc_device_auth.scopes TO auth_host;
GRANT SELECT, INSERT, DELETE ON pqc_device_auth.keys, pqc_device_auth.sessions,
    pqc_device_auth.challenges TO auth_host;
GRANT USAGE ON ALL SEQUENCES IN SCHEMA pqc_device_auth TO auth_host;
```

```rust,no_run
use postgres::Client;
use pqc_kit::{Signer, device_auth::postgres::{PostgresDeviceVerifier, SessionId}};

fn login(a: Client, b: Client, device: &Signer) -> Result<(), Box<dyn std::error::Error>> {
    let mut issuer = PostgresDeviceVerifier::new(a, "alice", "files.example")?;
    let mut verifier = PostgresDeviceVerifier::new(b, "alice", "files.example")?;
    let key = issuer.enroll(&device.public_key())?;
    let session = issuer.start_session()?;
    let challenge = issuer.issue_for_session(key, &session)?;
    let response = challenge.respond(device, "alice", "files.example")?;

    // Host B obtains these bytes from the current server-side login session.
    let current = SessionId::from_bytes(*session.as_bytes());
    verifier.verify_for_session(&response, &current)?;
    verifier.end_session(&current)?;
    Ok(())
}
```

**English** — PostgreSQL supplies the clock and enforces a limit of 1,024 outstanding challenges per account and audience. After checking both signatures, the host locks that scope and checks the 120-second expiry as it consumes the challenge. Only a confirmed commit can authenticate the response. If the database connection fails during commit, require a fresh challenge. Ending a login and removing a key use the same scope lock.

**日本語** — PostgreSQLの時刻を使い、アカウントと対象サービスの組ごとに未消費チャレンジを最大1,024件に制限します。両方の署名を検証してから、この組の行をロックし、消費時点で120秒の有効期限を判定します。認証成功を返すのはコミットを確認した場合だけです。コミット中に通信が切れた場合は、新しいチャレンジでやり直します。ログイン終了と鍵の登録解除にも同じ行ロックを使います。

**简体中文** — PostgreSQL 提供统一时钟，每个账户和受众组合最多保留 1,024 个待验证挑战。主机验证两份签名后锁定该组合，在消费挑战时检查 120 秒的有效期。只有确认提交成功才能通过认证。提交期间连接中断时应重新签发挑战。结束登录和移除密钥也使用同一行锁。

### Periodic cleanup · 定期回収 · 定期清理

**English** — On an existing database with login deadlines, reapply `SCHEMA_SQL` to add the cross-account expiry index. Call `reap_expired_sessions` from a periodic host job with a writable connection, including when accounts receive no traffic. Each call commits one batch and returns the number of sessions deleted. Choose a limit of 1–255 sessions per call. Their pending challenges are deleted in the same transaction. A busy account and audience pair is skipped, so schedule another run even when the count is zero.

**日本語** — ログイン期限に対応済みのDBでは `SCHEMA_SQL` を再適用して、アカウントを横断する期限検索用の索引を追加します。ログイン要求の途絶えたアカウントも回収するには、ホストの定期ジョブから書き込み可能な接続で `reap_expired_sessions` を呼びます。1回の上限は1〜255セッションで、戻り値はコミットした削除セッション数です。紐づくチャレンジは同じトランザクションで削除します。別の処理がロックしているアカウント・対象サービスの組はスキップするため、戻り値が0件でも次回の定期実行を続けてください。

**简体中文** — 对已支持登录期限的数据库，重新执行 `SCHEMA_SQL` 以添加跨账户的过期时间索引。宿主的定时任务可用可写连接调用 `reap_expired_sessions`，回收长期没有登录请求的账户记录。每次调用提交一个批次，上限可设为 1–255 个会话，返回实际删除的会话数。关联挑战会在同一事务中删除。任务会跳过已被锁定的账户和受众组合，即使返回零也应保留下一次定时执行。

```rust,no_run
use postgres::Client;
use pqc_kit::device_auth::postgres::{Error, reap_expired_sessions};

fn maintenance_tick(db: &mut Client) -> Result<u64, Error> {
    reap_expired_sessions(db, 64)
}
```

[Schema · スキーマ · 数据库架构](../rust/src/device_auth/postgres.sql) · [Two-host integration test · 2台での統合テスト · 双主机集成测试](../tests/postgres-inbox/run.py)

```sh
python3 tests/postgres-inbox/run.py
```

## Test vector · 固定ベクター · 固定测试向量

[Challenge and expected bytes · 入力と期待バイト列 · 挑战与预期字节](../rust/tests/vectors/device-auth-v1.json) · [Detached signature · 分離署名 · 分离式签名](../rust/tests/vectors/device-auth-v1.sig) · [Fixture public key · テスト公開鍵 · 测试公钥](../swift/Tests/PQCKitTests/Profile1/signer.pub)

The fixture uses UTF-8 account `device-鍵`, the public Profile 1 test seed and a deterministic OpenSSL signature. The timestamp is historical so the vector checks encoding and signatures independently of the clock.

固定ベクターはアカウント `device-鍵`、公開のProfile 1テストシード、OpenSSLの決定的署名を使います。時刻を固定し、エンコードと署名を実行時の時計から独立して検証します。

固定向量使用账户 `device-鍵`、公开的配置方案 1 测试种子和 OpenSSL 确定性签名。历史时间戳使编码及签名测试独立于当前时钟。

```sh
cargo test --locked -p pqc-kit
```
