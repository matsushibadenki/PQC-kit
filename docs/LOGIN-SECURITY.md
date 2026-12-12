# Login security · ログインの保護 · 登录安全

## English

**Device and enrollment.** The Node CLI's owner-only plaintext seed file is for development. In production, store the seed using a device-only Keychain item on Apple platforms or wrap it with an Android Keystore key. Check the wrapping key's actual security level when hardware protection is required. Gate each sensitive operation on fresh OS user approval, release the restored signer after use, and abort on cancellation. A restored signer can sign again while it remains accessible. The C/C++ Windows adapter combines user-scoped DPAPI storage with Windows Hello for each login. [Windows login](C-CXX.md#windows-login) Rust clears owned seed buffers and the X-Wing shared secret, and the CLI clears its temporary seed buffer. Managed copies, crash dumps and swap need their own controls. Before enrollment or rotation, confirm the device owner's identity and compare the account, origin and full fingerprint over an independent authenticated channel. [Operator commands](LOGIN.md) · [Apple adapter](SWIFT-KEYCHAIN.md) · [Android Keystore](https://developer.android.com/privacy-and-security/keystore)

**Transport and sessions.** Login signs challenges. TLS protects the HTTP traffic, including the 15-minute bearer token. For clients supporting hybrid key exchange, configure the TLS terminator for TLS 1.3 and test the negotiated group. Decide explicitly whether incompatible clients must be rejected. A captured token can be used while it is valid, even when the original TLS connection used hybrid key exchange. For services that require proof of possession on every request, evaluate certificate-bound tokens or DPoP, including token binding and a replay policy across hosts. [OpenSSL groups](https://docs.openssl.org/3.5/man3/SSL_CTX_set1_curves/) · [DPoP](https://www.rfc-editor.org/rfc/rfc9449.html) · [Certificate-bound tokens](https://www.rfc-editor.org/rfc/rfc8705.html)

**Admission and logs.** Send compact JSON. Challenge requests allow 2 KiB and verification requests 16 KiB, inclusive. Oversize bodies return 413. Verification first reads the bearer header, then checks the attempt, nonce, registration and lifetime before checking Ed25519 and ML-DSA-65. Acceptance rechecks validity. Invalid credentials return 401. This gives neither constant-time HTTP responses nor account-enumeration protection for a known account/key pair. The server bounds concurrent signature work and outstanding attempts. Deploy IP rate limits at the trusted ingress and take the source IP only from the connection or a trusted proxy. Exclude authorization headers, attempt headers and request/response bodies from logs and traces. The CLI journals committed key changes and PostgreSQL counts consecutive failed proofs across hosts. The audit tables contain operator and account metadata, public key IDs and counts. For database diagnostics the integration deployment uses `log_statement=none`, `log_error_verbosity=terse`, `log_parameter_max_length=0` and `log_parameter_max_length_on_error=0`. Check the equivalent settings at deployment, including any external trace collectors. [Audit queries and rate limits](LOGIN.md) · [PostgreSQL logging settings](https://www.postgresql.org/docs/17/runtime-config-logging.html)

**Protocol.** The signature binds purpose, version, nonce, account, key ID, origin and both timestamps. Profile 1 envelopes use a fresh X-Wing encapsulation, derived AES key and nonce per message. No change to either wire format was needed. Tokens are looked up by their full SHA-256 digest. Independent review of the protocol and a retirement policy for future profiles remain release work.

## 日本語

**鍵の保管と登録。** Node CLIの平文シードは開発用です。本番のApple端末では端末限定のKeychain項目に保存し、AndroidではKeystore鍵でシードを暗号化します。ハードウェア保護が要件なら、対象端末でラッピング鍵の保護レベルを確認してください。復元した署名鍵は保持中に再利用できるため、署名などの操作ごとにOSの本人確認を行い、取消時は中断し、使用後は鍵を解放します。C・C++のWindowsアダプターではユーザー単位のDPAPIに保管し、ログインごとにWindows Helloで本人確認します。[Windowsログイン](C-CXX.md#windows-login)Rustは所有するシードバッファとX-Wing共有秘密を、CLIは一時シードバッファを消去します。ランタイムのコピー、ダンプ、スワップには別途対策が必要です。登録・切り替え時には本人確認を行い、独立した信頼できる経路でアカウント・オリジン・完全な鍵IDを照合します。[管理手順](LOGIN.md) · [Apple向け実装](SWIFT-KEYCHAIN.md) · [Android Keystore](https://developer.android.com/privacy-and-security/keystore)

**通信とセッション。** ログインではチャレンジに署名し、15分間有効なBearerトークンを含むHTTP通信はTLSで保護します。対応クライアント向けにはTLS終端にTLS 1.3のハイブリッド鍵交換を設定し、実際の合意グループを確認してください。非対応端末を拒否するかは配備先で決めます。ハイブリッド鍵交換を使っても、有効期間中に漏えいしたトークンは利用できます。要求ごとに鍵の所持証明が必要な場合は、証明書に結び付ける方式や標準DPoPを評価し、トークンとの対応と全ホストでの再送対策を検証します。[OpenSSL](https://docs.openssl.org/3.5/man3/SSL_CTX_set1_curves/) · [DPoP](https://www.rfc-editor.org/rfc/rfc9449.html) · [証明書に結び付ける方式](https://www.rfc-editor.org/rfc/rfc8705.html)

**負荷制御と記録。** JSONはコンパクトに送信します。チャレンジ発行要求の上限は2 KiB、検証要求は16 KiBで、上限を超える本文は413になります。検証はBearerヘッダーを先に読み、試行・Nonce・登録鍵・期限を確認してからEd25519、ML-DSA-65の順に進み、受理時にも有効性を再確認します。資格情報の不一致は401です。応答時間には差があり、アカウントと公開鍵IDの組を知る相手は発行結果から登録の有無を判別できます。同時検証数と未完了試行数には上限があります。IP別の頻度制限は信頼する入口に置き、接続元または信頼済みプロキシが示すIPを使います。ログやトレースから認証・試行ヘッダーと要求・応答本文を除外します。CLIで確定した登録変更を記録し、有効な試行の連続失敗をホスト間で集計します。監査表には操作者・アカウントなどのメタデータと公開鍵ID、集計表には件数と最終失敗日時を保存します。検証用DBでは `log_statement=none`、`log_error_verbosity=terse`、`log_parameter_max_length=0`、`log_parameter_max_length_on_error=0` を設定しています。配備時は外部トレースも含めて機密が記録されない設定を確認してください。[監査の照会と頻度制限](LOGIN.md) · [PostgreSQLログ設定](https://www.postgresql.org/docs/17/runtime-config-logging.html)

**暗号プロトコル。** 認証署名は用途・版・Nonce・アカウント・鍵ID・オリジン・発行時刻・期限を含みます。Profile 1の文書暗号化はメッセージごとにX-Wingをカプセル化し、新しく導出したAES鍵とNonceを使います。既存のワイヤ形式を維持しました。トークンの検索にはSHA-256の完全なダイジェストを使います。第三者レビューと将来の旧プロファイル廃止手順はロードマップで追跡します。

## 简体中文

**密钥保护与登记。** Node CLI 的明文种子文件仅供开发。生产环境在 Apple 设备上使用限本机的 Keychain 项，在 Android 上使用 Keystore 密钥加密种子。如果必须提供硬件保护，应在目标设备核实封装密钥的安全级别。已恢复的签名密钥可以重复使用，因此每次敏感操作都应重新请求系统验证，取消时中止，用完即释放。C/C++ Windows 适配器使用用户范围的 DPAPI 保存种子，并在每次登录时请求 Windows Hello 验证。[Windows 登录](C-CXX.md#windows-login)Rust 清除其持有的种子缓冲区及 X-Wing 共享秘密，CLI 清除临时种子缓冲区。运行时副本、崩溃转储及交换空间需单独保护。登记或轮换前核实持有人身份，通过独立可信渠道核对账户、源及完整密钥 ID。[操作说明](LOGIN.md) · [Apple 适配器](SWIFT-KEYCHAIN.md) · [Android Keystore](https://developer.android.com/privacy-and-security/keystore)

**传输与会话。** 登录使用挑战签名，包含 15 分钟有效令牌的 HTTP 流量由 TLS 保护。对于支持混合密钥交换的客户端，在 TLS 终端启用 TLS 1.3 并核实实际协商组，明确是否拒绝不兼容客户端。即使使用混合密钥交换，泄露的持有者令牌在有效期内仍可使用。若每次请求都需要证明持有密钥，可评估证书绑定令牌或标准 DPoP，同时验证令牌绑定和跨主机防重放。[OpenSSL](https://docs.openssl.org/3.5/man3/SSL_CTX_set1_curves/) · [DPoP](https://www.rfc-editor.org/rfc/rfc9449.html) · [证书绑定令牌](https://www.rfc-editor.org/rfc/rfc8705.html)

**负载与日志。** 使用紧凑 JSON。挑战请求上限为 2 KiB，验证请求上限为 16 KiB，超限返回 413。验证先读取持有者令牌头，检查尝试记录、随机数、登记状态和有效期，再依次验证 Ed25519 和 ML-DSA-65，受理时再次检查有效性。认证失败统一返回 401。响应耗时可能不同，已知账户和公钥 ID 的一方也能通过挑战签发结果判断登记状态。服务已限制并发验证数和待处理挑战数。在可信入口按来源 IP 限流，只使用连接或受信代理提供的地址。日志与跟踪应排除认证头、尝试令牌头及请求和响应正文。CLI 记录已提交的密钥变更，PostgreSQL 跨主机汇总有效尝试的连续失败。审计表保存操作者、账户等元数据及公钥 ID，汇总表保存次数和最后失败时间。测试数据库设置了 `log_statement=none`、`log_error_verbosity=terse`、`log_parameter_max_length=0`、`log_parameter_max_length_on_error=0`。部署时请同时核实数据库及外部跟踪系统的记录配置。[审计查询与限流](LOGIN.md) · [PostgreSQL 日志设置](https://www.postgresql.org/docs/17/runtime-config-logging.html)

**协议。** 签名绑定用途、版本、随机数、账户、密钥 ID、源、签发时间及有效期。Profile 1 每条消息使用新的 X-Wing 封装、派生 AES 密钥及随机数。现有线格式保持兼容。令牌以完整 SHA-256 摘要查询。协议的独立审查和旧方案的停用策略已列入路线图。

## Verify the TLS endpoint · TLS終端の確認 · 检查 TLS 终端

```sh
openssl s_client -connect login.example.com:443 -servername login.example.com \
  -verify_hostname login.example.com -verify_return_error -brief \
  -tls1_3 -groups X25519MLKEM768 </dev/null
```

On loopback, OpenSSL 3.5.9 with a trusted test certificate reported `Verification: OK` and `Negotiated TLS1.3 group: X25519MLKEM768`. A client offering only `X25519` failed against the hybrid-only listener. Repeat against the deployed proxy with its actual trust anchors and supported clients.

ローカルではOpenSSL 3.5.9でテスト証明書の検証に成功し、合意グループが `X25519MLKEM768` になりました。ハイブリッド必須の待受に `X25519` だけを提示すると接続は拒否されました。配備先では実際の信頼ルートと対応クライアントを使って確認してください。

本机使用 OpenSSL 3.5.9 验证测试证书成功，协商组为 `X25519MLKEM768`。仅提供 `X25519` 的客户端被只允许混合组的服务端拒绝。部署后请使用实际信任根及支持的客户端复验。
