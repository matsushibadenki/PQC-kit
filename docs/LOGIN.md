# Device login · 端末ログイン · 设备登录

## English

The Rust HTTP service authenticates an enrolled device for a named account. The Node.js CLI signs a fresh challenge with Ed25519 and ML-DSA-65. The server checks both signatures before granting a 15-minute bearer session. The device keeps the signing seed locally.

**Try it on macOS or Linux.** Run the first block below at the repository root. It creates a private directory named `.pqc-login`. In a second terminal, run the client block. The CLI prints the authenticated account. Enter `me` to query it again or `logout` to revoke this session. Normal end of input also logs out.

**Enrollment and operation.** An operator confirms the account and public key through a trusted channel and copies only `enrollment.json` to an operator-controlled directory. Pass one record per device when starting the service. To revoke a device, restart with its record omitted. Restarting clears all attempts and sessions. The CLI keeps the bearer token in memory and stores the unencrypted device seed in an owner-only file on POSIX. Mobile clients can use the existing Keychain or Keystore adapters.

## 日本語

RustのHTTPサービスが、登録済み端末をアカウントに結び付けて認証します。Node.jsのCLIは毎回新しいチャレンジにEd25519とML-DSA-65で署名します。両方の署名が有効な場合に、サーバーが15分間のセッションを発行します。署名シードは端末内に保存します。

**macOS・Linuxで試すには**、リポジトリのルートで下記の最初のコマンド群を実行します。次に、別のターミナルの同じ場所でクライアントを起動します。認証したアカウントが表示されます。`me` で再照会、`logout` でこのセッションを失効できます。標準入力を通常終了した場合もログアウトします。

**登録と運用**では、管理者が信頼できる経路でアカウントと公開鍵を照合し、`enrollment.json` だけを管理者のディレクトリにコピーします。起動時に端末ごとの登録ファイルを指定します。端末を失効させるには、その登録ファイルを外して再起動します。再起動すると全ログイン試行と全セッションが終了します。CLIはトークンをメモリに保持し、署名シードを所有者だけが読める平文ファイルに保存します。モバイル端末では既存のKeychainまたはKeystore連携を利用できます。

## 简体中文

Rust HTTP 服务使用已登记设备验证账户身份。Node.js 命令行客户端使用 Ed25519 和 ML-DSA-65 为每次登录的新挑战签名。两种签名均通过验证后，服务器签发有效期为 15 分钟的会话令牌。签名种子保存在设备上。

**在 macOS 或 Linux 上试用。** 在仓库根目录运行下方第一组命令，然后在另一个终端的同一目录运行客户端。客户端显示已认证的账户。输入 `me` 可再次查询，输入 `logout` 可注销当前会话。正常结束标准输入也会注销。

**登记与运行。** 管理员通过可信渠道核对账户及公钥，仅将 `enrollment.json` 复制到管理员控制的目录。启动服务时传入每台设备的登记文件。要撤销设备，请移除对应的启动参数并重启。重启会清除所有进行中的登录和已签发的会话。客户端在内存中保存会话令牌，在 POSIX 系统上将未加密的签名种子存入仅所有者可读写的文件。移动客户端可使用已有的 Keychain 或 Keystore 适配器。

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

- This service binds to IPv4 loopback, on port 8787 by default. For remote clients, provide HTTPS at a reverse proxy and set `PQC_LOGIN_AUDIENCE` to its exact public HTTPS origin on the server and use that origin at device initialization. `PQC_LOGIN_PORT` selects the private listener port. Sessions are held by one process. Handle bearer tokens as credentials and exclude authorization headers and token responses from proxy logs.
- 待ち受け先はIPv4ループバックで、既定ポートは8787です。遠隔端末から使う場合はリバースプロキシでHTTPSを終端し、公開HTTPSオリジンをサーバーの `PQC_LOGIN_AUDIENCE` と端末初期化時に同じ値で指定します。内部ポートは `PQC_LOGIN_PORT` で設定できます。セッションは単一プロセスで管理します。プロキシのログから認証ヘッダーとトークンを含む応答を除外してください。
- 服务监听 IPv4 回环地址，默认端口为 8787。远程访问时由反向代理提供 HTTPS，将公开的 HTTPS 源同时用于服务端的 `PQC_LOGIN_AUDIENCE` 与设备初始化。内部端口可通过 `PQC_LOGIN_PORT` 指定。会话由单个进程管理。请从代理日志中排除认证请求头和含令牌的响应。
