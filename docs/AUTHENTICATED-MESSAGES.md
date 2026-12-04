# Authenticated document delivery · 送信者認証付き文書配信 · 发送方认证文档投递

**English** — A document import service accepts binary documents from enrolled senders. Provision the recipient public key through an authenticated channel and enroll signing keys specifically for this workflow. Each inbox has a locally configured purpose, recipient keyring and trusted sender keyring. Threads can share an in-memory inbox. Processes on one host can share a SQLite file, and application hosts can share a PostgreSQL database.

**日本語** — 文書取り込みサービスが、登録済みの送信者からバイナリ文書を受け取る用途を想定しています。受信公開鍵は本人性を確認できる経路で配布し、署名鍵はこの用途専用に登録します。受信側で用途、受信鍵、信頼する送信者鍵を設定し、スレッド間ではインメモリ受信箱を、同一ホストのプロセス間ではSQLiteファイルを、複数のアプリホスト間ではPostgreSQLの受理履歴を共有できます。

**简体中文** — 文档导入服务接收已登记发送方投递的二进制文档。通过已验证身份的渠道分发接收公钥，并为此用途登记专用签名密钥。接收方在本地配置用途、接收密钥环和可信发送方密钥环。线程可共用内存收件箱，同一主机上的进程可共享 SQLite 文件，多台应用主机可共享 PostgreSQL 接收记录。

```rust
use pqc_kit::{Recipient, RecipientKeyring, Signer, VerifierKeyring};
use pqc_kit::authenticated_message::{AuthenticatedInbox, MessageError, seal_authenticated};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sender = Signer::generate()?;
    let recipient = Recipient::generate()?;
    let purpose = "example.org/documents/import/v1";
    let envelope = seal_authenticated(&sender, &recipient.public_key(), purpose, b"document")?;

    let inbox = AuthenticatedInbox::new(
        RecipientKeyring::new(recipient, []),
        VerifierKeyring::new([sender.public_key()])?,
        purpose,
        10_000,
    )?;
    let inbox = inbox.with_max_envelope_bytes(16 * 1024 * 1024);
    let received = inbox.open(&envelope)?;
    assert_eq!(received.body.as_slice(), b"document");
    assert_eq!(inbox.open(&envelope), Err(MessageError::Replay));
    Ok(())
}
```

## Wire format · バイト形式 · 字节格式

```text
signed   = b"PQC-Kit/signed-message\0\x01" || sender_key_id[32] || recipient_key_id[32]
           || message_id[32] || purpose_byte_length[1] || purpose_utf8 || body
inner    = signed || PQCS_Profile_1_signature(signed)[3379]
envelope = PQCE_Profile_1_seal(recipient_public_key, inner)
```

**English** — Each key ID is the full SHA-256 digest of its Profile 1 public key. Each send generates 32 random bytes for the message ID. The purpose occupies 1–255 UTF-8 bytes and is compared byte for byte. The body may be empty. The fixed signature size delimits the body. The receiver checks that the signed recipient ID identifies the key that opened the envelope, checks its configured purpose, and verifies both signatures with the enrolled sender key before recording delivery.

**日本語** — 各鍵IDはProfile 1公開鍵のSHA-256全32バイトです。送信ごとに乱数32バイトのメッセージIDを生成します。用途はUTF-8で1〜255バイトとし、バイト単位で完全一致を確認します。本文は空でもよく、末尾の固定長署名で本文の終端を判定します。受信側は、署名対象の受信鍵IDが実際の復号鍵に一致すること、用途が設定値に一致すること、登録済みの送信者鍵で両方の署名が検証できることを確認してから受理を記録します。

**简体中文** — 每个密钥标识均为对应 Profile 1 公钥的完整 SHA-256 摘要。每次发送生成 32 字节随机消息标识。用途为 1–255 字节的 UTF-8 字符串，按字节精确匹配。正文可为空，末尾固定长度的签名确定正文边界。收件箱核对签名中的接收密钥标识与实际解密密钥、本地配置的用途，并以已登记的发送方公钥验证两部分签名，然后记录接收结果。

## Replay protection · 再送時の扱い · 重放防护

**English** — Retry by sending the original envelope. The in-memory `AuthenticatedInbox` atomically records each verified (sender key ID, message ID) pair before returning the body. Re-encrypting the same signed record preserves its ID. Calling `seal_authenticated` again creates a new delivery, even for identical content. The capacity counts accepted pairs. A full inbox keeps all history and rejects new deliveries. Recreating the inbox or restarting the process loses the in-memory history.

**日本語** — 配送を再試行するときは、元の暗号文を再送します。インメモリの `AuthenticatedInbox` は検証済みの（送信者鍵ID、メッセージID）を不可分に登録してから本文を返します。同じ署名済み文書を再暗号化してもIDは同じです。同じ本文でも `seal_authenticated` を呼び直すと新規配送になります。履歴の上限は受理件数で、満杯になると過去の履歴を保持したまま新規配送を拒否します。受信箱の再作成やプロセスの再起動で履歴は失われます。

**简体中文** — 重试投递时请重发原密文。内存收件箱 `AuthenticatedInbox` 先原子登记已验证的（发送方密钥标识，消息标识），再返回正文。重新加密同一份已签名文档会保留消息标识。再次调用 `seal_authenticated` 会创建新的投递，即使正文相同。容量按已接收的标识对计数，满额时保留所有历史并拒收新消息。重新创建收件箱或重启进程会丢失内存记录。

## Durable imports · 文書取り込みの永続化 · 持久化文档导入

**English** — Enable the Rust feature `sqlite-inbox`. Each receiver opens the same dedicated SQLite file on local disk with the same purpose and trusted keys. Restore the recipient keys on restart. The file contains decrypted document bodies, so place it and its backups in storage restricted to the application.

**日本語** — Rustの `sqlite-inbox` 機能を有効にし、各受信プロセスから同じローカルディスク上の専用SQLiteファイルを開きます。各プロセスに同じ用途と信頼する鍵を設定し、再起動時は受信鍵を復元します。復号済みの本文を保存するため、ファイルとバックアップはアプリだけがアクセスできる領域に置いてください。

**简体中文** — 启用 Rust 的 `sqlite-inbox` 功能。各接收进程以相同用途和可信密钥打开本地磁盘上的同一专用 SQLite 文件。重启时须恢复接收密钥。数据库保存解密后的正文，请将数据库及备份放在仅应用可访问的存储位置。

```rust
use pqc_kit::{RecipientKeyring, VerifierKeyring};
use pqc_kit::authenticated_message::sqlite::{ImportError, SqliteInbox};
use std::path::Path;

fn import_document(
    db_path: &Path, recipients: RecipientKeyring, senders: VerifierKeyring, envelope: &[u8],
) -> Result<i64, ImportError> {
    let mut inbox = SqliteInbox::new(db_path, recipients, senders, "example.org/documents/import/v1")?
        .with_max_envelope_bytes(16 * 1024 * 1024);
    inbox.import(envelope)
}
```

**English** — After verification, one transaction inserts a receipt keyed by (purpose, sender key ID, message ID) and the document body. A successful commit returns the document’s `receipt_id`. A duplicate returns `ImportError::Message(MessageError::Replay)`. A document write failure rolls back the receipt. On a storage error, retry the original envelope. Keep receipts even after deleting documents to retain replay protection.

**日本語** — 検証後、（用途、送信者鍵ID、メッセージID）を一意とする受理履歴と文書本文を1回のトランザクションで保存します。コミット成功時は文書の `receipt_id`、受理済みなら `ImportError::Message(MessageError::Replay)` を返します。文書の書き込みに失敗すると履歴もロールバックします。保存エラー時は元の暗号文で再試行できます。文書を削除した後も再送を防ぐには、受理履歴を保持してください。

**简体中文** — 验证成功后，在同一事务中写入以（用途、发送方密钥标识、消息标识）为唯一键的接收记录和文档正文。提交成功后返回文档的 `receipt_id`，重复投递返回 `ImportError::Message(MessageError::Replay)`。写入正文失败会一并回滚接收记录。遇到存储错误时可重试原密文。删除文档后，仍须保留接收记录以防止重放。

```sql
SELECT body FROM pqc_documents WHERE receipt_id = ?1;
```

```sh
cargo test --locked -p pqc-kit --features sqlite-inbox --test sqlite_inbox
```

## Shared PostgreSQL inbox · 複数ホストで共有する受信箱 · 跨主机 PostgreSQL 收件箱

**English** — Enable `postgres-inbox`. Apply `SCHEMA_SQL` once as the schema owner. On each trusted application host, connect to the same writable database using a synchronous `postgres::Client` with verified TLS, and configure the same mailbox purpose and enrolled keys. Grant the receiver role schema usage and insert/read access to the two tables and usage on the identity sequence. The database and its backups contain decrypted documents.

**日本語** — `postgres-inbox` を有効にし、スキーマ所有者が初回に `SCHEMA_SQL` を適用します。各アプリホストはサーバー証明書を検証した同期接続 `postgres::Client` で同じ書き込み先DBに接続し、同じ受信箱の用途と登録鍵を設定します。受信ロールにはスキーマの利用、2表の追加・参照、IDシーケンスの利用権限を付与します。DBとバックアップには復号済みの本文が保存されます。

**简体中文** — 启用 `postgres-inbox`，由模式所有者一次性执行 `SCHEMA_SQL`。各应用主机使用验证服务器证书的同步 `postgres::Client` 连接同一可写数据库，为同一邮箱配置相同的用途和登记密钥。接收角色需具备模式使用权、两张表的插入和读取权限，以及标识序列的使用权。数据库和备份包含解密后的正文。

```rust
use postgres::Client;
use pqc_kit::{RecipientKeyring, VerifierKeyring};
use pqc_kit::authenticated_message::{MessageError, postgres::PostgresInbox};

fn receiver(
    client: Client, recipients: RecipientKeyring, senders: VerifierKeyring,
) -> Result<PostgresInbox, MessageError> {
    Ok(PostgresInbox::new(client, recipients, senders, "example.org/documents/import/v1")?
        .with_max_envelope_bytes(16 * 1024 * 1024))
}
```

**English** — Call `inbox.import(&envelope)` to obtain the committed receipt ID. A unique constraint on the exact purpose bytes, sender key ID and message ID elects one writer. PostgreSQL commits the receipt and document together. A competing delivery returns `ImportError::Message(MessageError::Replay)`. If the connection drops during commit, reconnect and retry the original envelope. Retain the receipt for as long as replay protection is required.

**日本語** — `inbox.import(&envelope)` が成功すると、コミット済みの受理IDが返ります。用途のバイト列・送信者鍵ID・メッセージIDの一意制約により、競合時も1件だけが履歴と本文を同時にコミットします。再送は `ImportError::Message(MessageError::Replay)` です。コミット中に接続が切れた場合は再接続し、元の暗号文を再送します。再送を防ぎたい期間は履歴を保持してください。

**简体中文** — 调用 `inbox.import(&envelope)` 可获得已提交的接收记录 ID。用途的原始字节、发送方密钥标识和消息标识组成唯一约束，并发投递时仅一方能将接收记录和正文一起提交。重复投递返回 `ImportError::Message(MessageError::Replay)`。若提交期间断线，请重新连接并重试原密文。在需要防止重放的期间保留接收记录。

```sql
SELECT body FROM pqc_inbox.documents WHERE receipt_id = $1;
```

[Schema · スキーマ · 模式定义](../rust/src/authenticated_message/postgres.sql)

**English** — The integration test starts PostgreSQL 17 and two receiver containers on a private network. It waits for the database to report two distinct client IPs blocked on the receipt insert, then releases the lock. Each of three deliveries produced one matching document, one receipt and one replay. A separate check forces a document write failure and retries the same envelope after verifying both tables are empty.

**日本語** — 統合テストは専用ネットワークにPostgreSQL 17と受信コンテナ2台を起動します。DB側で異なるIPの両方が履歴の挿入待ちになったことを確認してからロックを解放します。3回とも元の本文と一致する文書1件・履歴1件だけが増え、他方は再送として拒否されました。文書の書き込み失敗時にも両表が空であることを確認し、同じ暗号文で再試行しています。

**简体中文** — 集成测试在专用网络中启动 PostgreSQL 17 和两个接收容器。确认数据库观察到来自两个不同 IP 的连接都在等待插入接收记录后，再释放锁。三轮投递每轮只增加一份与原文相符的文档和一条接收记录，另一方收到重放错误。测试还强制正文写入失败，确认两张表均为空，再重试同一密文。

**English** — The recovery test stops the dedicated PostgreSQL container after a fourth receipt has been inserted but while the document insert is blocked. It restarts the same database, checks all three committed bodies by receipt ID and rejects their replays. Retrying the interrupted envelope concurrently from both hosts adds exactly one receipt and one document.

**日本語** — 復旧テストでは、4件目の受理履歴を挿入し、本文の挿入がロック待ちになった時点で専用のPostgreSQLコンテナを強制停止します。同じDBを再起動し、コミット済み3件の本文を元の受理IDで照合して再送が拒否されることを確認します。中断した暗号文を2台から同時に再送すると、履歴と文書が各1件だけ増えます。

**简体中文** — 恢复测试在第四条接收记录已插入、正文仍在等待写锁时强制停止专用 PostgreSQL 容器。重启同一数据库后，按原接收记录 ID 核对三份已提交的正文，并确认重投均被拒绝。两台主机同时重试中断的密文，仅增加一条接收记录和一份文档。

```sh
python3 tests/postgres-inbox/run.py
```

## Input limits and peak memory · 入力上限とピークメモリ · 输入上限与峰值内存

**English** — `with_max_envelope_bytes` limits the complete encoded envelope, including the signature and framing. All three Rust inboxes accept the exact limit and return a message validation error above it, before decryption or recording a receipt. The default is unlimited. The examples use 16 MiB. Choose a limit for the application's memory budget and concurrent requests, and enforce it while reading the transport body to bound the initial allocation.

**日本語** — `with_max_envelope_bytes` の対象は、署名とヘッダーを含む暗号文全体です。3種類のRust受信箱はいずれも上限ちょうどは受理でき、1バイトでも超えると復号や受理履歴の登録に入る前に検証エラーを返します。既定は無制限で、使用例では16 MiBを指定しています。アプリのメモリ予算と同時処理数に合わせて上限を選び、最初の入力バッファも制限できるよう通信データの読み込み時から適用してください。

**简体中文** — `with_max_envelope_bytes` 限制包含签名和标头的整个密文包。三种 Rust 收件箱均允许大小恰好等于上限的输入，超过上限则在解密和登记接收记录前返回消息验证错误。默认不设上限，示例使用 16 MiB。请根据应用内存预算和并发量选择上限，并在读取传输数据时执行相同限制，以约束初始缓冲区。

| Body / 本文 / 正文 (MiB) | Baseline / 入力保持 / 持有输入 | Sign / 署名 / 签名 | Verify / 署名検証 / 验签 | Inbox accept / 受理 / 接收 | Over limit / 上限超過 / 超限 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 2.4 | 2.8 | 2.6 | 2.7 | 2.5 |
| 1 | 3.4 | 4.8 | 4.6 | 5.8 | 3.6 |
| 16 | 18.4 | 34.8 | 34.6 | 50.8 | 18.6 |
| 64 | 66.4 | 130.8 | 130.6 | 194.8 | 66.6 |

**English** — Values are whole-process peak RSS in MiB on macOS 27.2.1 arm64, Rust 1.99.1, release build. Each cell is the median of three fresh processes with one operation each. The baseline holds the key and input. Sign and verify use detached Profile 1 signatures. The last two columns load the same envelope into an in-memory inbox, with the limit set to its exact size or one byte less. The current signature format is retained. Reproduce the measurement from the repository root with the command below.

**日本語** — 数値はmacOS 27.2.1 arm64・Rust 1.99.1のreleaseビルドで測ったプロセス全体のピークRSS（MiB）です。各条件を別プロセスで3回ずつ、1回1操作で測った中央値を示します。基準値は鍵と入力を保持した状態です。署名・検証はProfile 1の分離署名を使用し、右の2列は同じ暗号文をインメモリ受信箱に渡し、上限を暗号文長ちょうどと1バイト小さい値に設定した結果です。既存の署名形式を継続して使用します。リポジトリのルートで次のコマンドを実行すると再測定できます。

**简体中文** — 数值为 macOS 27.2.1 arm64、Rust 1.99.1 发布构建的进程峰值 RSS（MiB）。每项操作在三个独立的新进程中各运行一次，表中为中位数。基线进程持有密钥和输入。签名和验签使用 Profile 1 分离签名。最后两列将同一密文读入内存收件箱，上限分别等于密文大小和比密文少一个字节。继续使用现有签名格式。在仓库根目录执行以下命令可复现测量。

```sh
python3 tests/signature-memory.py
```
