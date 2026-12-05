# Device login · 端末ログイン · 设备登录

## English

The Rust HTTP service authenticates an enrolled device for a named account. The Node.js CLI signs a fresh challenge with Ed25519 and ML-DSA-65. The server checks both signatures before granting a 15-minute bearer session. The device keeps the signing seed locally.

**Try it on macOS or Linux.** Run the first block below at the repository root. It creates a private directory named `.pqc-login`. In a second terminal, run the client block. The CLI prints the authenticated account. Enter `me` to query it again or `logout` to revoke this session. Normal end of input also logs out.

**Enrollment and operation.** An operator confirms the account and public key through a trusted channel and copies only `enrollment.json` to an operator-controlled directory. Pass one record per device when starting the service. To remove a device, omit its record on every host and restart them. With the default memory store, restart clears all attempts and sessions. See below for shared PostgreSQL sessions. The CLI keeps the bearer token in memory and stores the unencrypted device seed in an owner-only file on POSIX. Mobile clients can use the existing Keychain or Keystore adapters.

## 日本語

RustのHTTPサービスが、登録済み端末をアカウントに結び付けて認証します。Node.jsのCLIは毎回新しいチャレンジにEd25519とML-DSA-65で署名します。両方の署名が有効な場合に、サーバーが15分間のセッションを発行します。署名シードは端末内に保存します。

**macOS・Linuxで試すには**、リポジトリのルートで下記の最初のコマンド群を実行します。次に、別のターミナルの同じ場所でクライアントを起動します。認証したアカウントが表示されます。`me` で再照会、`logout` でこのセッションを失効できます。標準入力を通常終了した場合もログアウトします。

**登録と運用**では、管理者が信頼できる経路でアカウントと公開鍵を照合し、`enrollment.json` だけを管理者のディレクトリにコピーします。起動時に端末ごとの登録ファイルを指定します。端末の登録を解除するには、全ホストでその登録ファイルを外して再起動します。既定のメモリ構成では、再起動すると全ログイン試行と全セッションが終了します。PostgreSQLを使う構成は下記を参照してください。CLIはトークンをメモリに保持し、署名シードを所有者だけが読める平文ファイルに保存します。モバイル端末では既存のKeychainまたはKeystore連携を利用できます。

## 简体中文

Rust HTTP 服务使用已登记设备验证账户身份。Node.js 命令行客户端使用 Ed25519 和 ML-DSA-65 为每次登录的新挑战签名。两种签名均通过验证后，服务器签发有效期为 15 分钟的会话令牌。签名种子保存在设备上。

**在 macOS 或 Linux 上试用。** 在仓库根目录运行下方第一组命令，然后在另一个终端的同一目录运行客户端。客户端显示已认证的账户。输入 `me` 可再次查询，输入 `logout` 可注销当前会话。正常结束标准输入也会注销。

**登记与运行。** 管理员通过可信渠道核对账户及公钥，仅将 `enrollment.json` 复制到管理员控制的目录。启动服务时传入每台设备的登记文件。要撤销设备，请在所有主机上移除对应的登记文件并重启。在默认的内存模式下，重启会清除所有登录尝试和会话。PostgreSQL 共享会话的配置见下文。客户端在内存中保存会话令牌，在 POSIX 系统上将未加密的签名种子存入仅所有者可读写的文件。移动客户端可使用已有的 Keychain 或 Keystore 适配器。

## Quick start · 起動手順 · 快速开始

```sh
npm --prefix nodejs run build
mkdir -m 700 .pqc-login
node login/device.mjs init .pqc-login/device alice http://127.0.0.1:8787
cp .pqc-login/device/enrollment.json .pqc-login/alice.json
cargo run --locked -p pqc-login -- .pqc-login/alice.json
```

```sh
node login/device.mjs login .pqc-login/device
```

## HTTP API

| Method | Path | Request · リクエスト · 请求 | Success · 成功 |
| --- | --- | --- | --- |
| POST | `/login/challenge` | JSON `{"account":"alice","key_id":[…]}` with the 32 SHA-256 bytes of the enrolled public key | v1 challenge JSON + `x-login-attempt` header |
| POST | `/login/verify` | `Authorization: Bearer <attempt>` + v1 JSON response with `nonce` and `signature` | `{"access_token":"…","expires_in":900}` |
| GET | `/me` | `Authorization: Bearer <access_token>` | `{"account":"alice"}` |
| POST | `/logout` | `Authorization: Bearer <access_token>` | HTTP 204 |

- The challenge lasts 120 seconds and belongs to its issuing attempt. Preserve the raw JSON bytes when signing. Authentication failures return 401. Capacity limits return 429. [Challenge format](DEVICE-AUTH.md)
- チャレンジは発行したログイン試行に結び付き、有効期間は120秒です。署名時には受信したJSONを生バイト列で渡します。認証失敗は401、処理上限は429です。[チャレンジ形式](DEVICE-AUTH.md)
- 挑战绑定到发起登录的尝试，有效期为 120 秒。签名时传入收到的原始 JSON 字节。认证失败返回 401，达到容量上限返回 429。[挑战格式](DEVICE-AUTH.md)

## Deployment · 配置 · 部署

- This service binds to IPv4 loopback, on port 8787 by default. For remote clients, provide HTTPS at a reverse proxy and set `PQC_LOGIN_AUDIENCE` to its exact public HTTPS origin on the server and use that origin at device initialization. `PQC_LOGIN_PORT` selects the private listener port. Handle bearer tokens as credentials and exclude authorization headers and token responses from proxy logs.
- 待ち受け先はIPv4ループバックで、既定ポートは8787です。遠隔端末から使う場合はリバースプロキシでHTTPSを終端し、公開HTTPSオリジンをサーバーの `PQC_LOGIN_AUDIENCE` と端末初期化時に同じ値で指定します。内部ポートは `PQC_LOGIN_PORT` で設定できます。プロキシのログから認証ヘッダーとトークンを含む応答を除外してください。
- 服务监听 IPv4 回环地址，默认端口为 8787。远程访问时由反向代理提供 HTTPS，将公开的 HTTPS 源同时用于服务端的 `PQC_LOGIN_AUDIENCE` 与设备初始化。内部端口可通过 `PQC_LOGIN_PORT` 指定。请从代理日志中排除认证请求头和含令牌的响应。

## PostgreSQL sessions · PostgreSQLでのセッション共有 · PostgreSQL 共享会话

**English.** Apply the schema once as the database owner. Give the application role the permissions below. On each host configure the same writable PostgreSQL primary, public audience and enrollment records. `PQC_LOGIN_DATABASE_URL` enables persistence. Omit it for the local in-memory demo. The listener defaults to loopback. Set `PQC_LOGIN_BIND` to the private interface address if the reverse proxy runs on another host.

**日本語。** DB所有者がスキーマを適用し、アプリ用ロールに下記の権限を付与します。各ホストに同じ書き込み可能なPostgreSQLプライマリ、公開オリジン、端末登録ファイルを指定します。`PQC_LOGIN_DATABASE_URL` を設定すると永続化が有効になり、省略するとローカル用のメモリ構成になります。既定の待ち受け先はループバックです。別ホストにリバースプロキシを置く場合は `PQC_LOGIN_BIND` にプライベートインターフェースのアドレスを指定できます。

**简体中文。** 数据库所有者先应用会话表结构，再授予应用角色下列权限。每台主机配置相同的 PostgreSQL 可写主库、公开源和设备登记记录。设置 `PQC_LOGIN_DATABASE_URL` 即可启用持久化，省略则使用本机内存。默认监听回环地址。如果反向代理位于另一台主机，请使用 `PQC_LOGIN_BIND` 指定私有接口地址。

**Upgrade · アップグレード · 升级**

- Before updating the hosts, reapply `login/sessions.sql` and grant access to the attempts table as shown below. Existing authenticated sessions keep their deadlines. Finish or restart any outstanding login attempts from the old version before distributing verification across hosts.
- ホストの更新前に `login/sessions.sql` を再適用し、下記の権限を試行テーブルにも付与します。発行済みセッションの期限は維持されます。旧版で開始した試行は完了するか、新版でやり直してから検証をホスト間で分散してください。
- 更新主机前，重新应用 `login/sessions.sql`，并按下文为尝试表授权。已签发会话保留原到期时间。在跨主机分配验证请求之前，请先完成旧版发起的登录尝试，或在新版重新发起。

```sh
psql "$ADMIN_DATABASE_URL" -v ON_ERROR_STOP=1 -f login/sessions.sql
psql "$ADMIN_DATABASE_URL" -v ON_ERROR_STOP=1 \
  -c 'GRANT USAGE ON SCHEMA pqc_login TO login_host' \
  -c 'GRANT SELECT, INSERT, DELETE ON pqc_login.sessions, pqc_login.attempts TO login_host'
```

```sh
export PQC_LOGIN_DATABASE_URL='postgresql://login_host@db.internal/login?sslmode=verify-full&sslrootcert=/etc/pqc/db-ca.pem'
export PQC_LOGIN_AUDIENCE='https://login.example.com'
cargo run --locked -p pqc-login -- .pqc-login/alice.json
```

- Any host can issue or verify a 120-second challenge, including after the issuer restarts. Send the original attempt ticket and signed response together. Verification consumes the attempt and creates the session in one transaction. Concurrent submissions yield one grant. Any host serves `/me` or `/logout`. PostgreSQL stores a SHA-256 token digest, audience, account, signing key ID and fixed deadline. Reads never extend the 15-minute lifetime. A successful logout deletes the row. A database failure returns 503. To revoke all sessions for a device before re-enrolling it, delete matching rows in both tables by audience, account and key ID. Existing in-memory tokens require a new login when switching storage.
- 120秒間のチャレンジは、発行元の再起動後も別のホストで検証できます。発行時の試行トークンと署名応答を一緒に送ってください。試行の消費とセッション発行は同じトランザクションで行い、同時に同じ応答が届いても発行は1件です。セッション発行後の `/me` と `/logout` は全ホストで利用できます。DBにはトークンのSHA-256、対象サービス、アカウント、署名鍵ID、固定の失効時刻を保存します。照会や再起動で15分の期限は延長されません。ログアウト成功時は行を削除し、DB障害時は503を返します。端末を再登録する前に既存セッションをすべて取り消す場合は、両テーブルから対象サービス・アカウント・鍵IDが一致する行を削除します。メモリ構成からの切り替え時は再ログインが必要です。
- 120 秒内，任一主机都可验证挑战，即使签发主机已经重启。一起提交原始尝试令牌和签名应答。消耗尝试和创建会话在同一事务中完成，并发提交同一应答只签发一个会话。登录成功后，任意主机均可处理 `/me` 和 `/logout`。数据库保存令牌的 SHA-256 摘要、受众、账户、签名密钥 ID 和固定到期时间。查询或重启均不会延长 15 分钟的有效期。注销成功即删除会话记录，数据库故障返回 503。如需在重新登记设备前撤销其全部会话，请按受众、账户和密钥 ID 删除两张表中的对应记录。从内存模式切换后需要重新登录。

**Two-host test · 2ホストでの検証 · 双主机测试**

```sh
npm --prefix nodejs run build
node tests/postgres-login/run.mjs
```
