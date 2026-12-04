# Authenticated document delivery · 送信者認証付き文書配信 · 发送方认证文档投递

**English** — A document import service accepts binary documents from enrolled senders. Provision the recipient public key through an authenticated channel and enroll signing keys specifically for this workflow. Each inbox has a locally configured purpose, recipient keyring and trusted sender keyring. Share an in-memory inbox between threads, or open the same durable inbox file in each receiver process.

**日本語** — 文書取り込みサービスが、登録済みの送信者からバイナリ文書を受け取る用途を想定しています。受信公開鍵は本人性を確認できる経路で配布し、署名鍵はこの用途専用に登録します。受信側で用途、受信鍵、信頼する送信者鍵を設定し、スレッド間ではインメモリ受信箱を共有でき、プロセス間では同じ永続受信箱ファイルを開けます。

**简体中文** — 文档导入服务接收已登记发送方投递的二进制文档。通过已验证身份的渠道分发接收公钥，并为此用途登记专用签名密钥。接收方在本地配置用途、接收密钥环和可信发送方密钥环。同一邮箱的线程可共用一个内存收件箱实例，各接收进程可分别打开同一个持久化收件箱文件。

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
    let mut inbox = SqliteInbox::new(db_path, recipients, senders, "example.org/documents/import/v1")?;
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
