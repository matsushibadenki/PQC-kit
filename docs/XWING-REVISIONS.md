# X-Wing and Profile 1 · X-WingとProfile 1 · X-Wing 与 Profile 1

## Decision · 採用判断 · 兼容性结论

**2026-12-04 · English.** Keep envelope suite ID `0x01`. The three published Appendix C vectors match byte for byte across drafts 06–11, including both seeds, the serialized private and public keys, the encapsulation and the shared secret. The first vector also reproduces the frozen Profile 1 envelope. CryptoKit and RustCrypto x-wing 0.1.1 both document draft 06 as their baseline. Draft 11 remains an Internet-Draft. These tests establish compatibility for the published examples. An incompatible future revision needs its own suite ID and a decoder for archived Profile 1 envelopes.

**日本語。** 暗号文の方式IDは `0x01` を継続します。草案06〜11の付録Cを照合し、全3組で鍵生成・カプセル化用のシード、秘密鍵、公開鍵、カプセル化結果、共有秘密がバイト単位で一致しました。先頭例から既存のProfile 1固定暗号文も再現できます。CryptoKitとRustCryptoのx-wing 0.1.1が対応を明記する基準は草案06で、草案11は現在もInternet-Draftです。今回の互換性確認は公開された既知解が対象です。将来、非互換の改訂を採用する場合は新しい方式IDを割り当て、旧暗号文はProfile 1で復号します。

**简体中文。** 密文继续使用方案标识符 `0x01`。草案 06 至 11 附录 C 的三组已知答案逐字节一致，涵盖密钥生成种子、封装种子、私钥、公钥、封装结果和共享密钥。第一组还可重现已有的 Profile 1 固定密文。CryptoKit 和 RustCrypto x-wing 0.1.1 均声明以草案 06 为基准，草案 11 仍为互联网草案。本次验证覆盖公开样例。未来若采用不兼容的修订，应分配新的方案标识符，并保留对 Profile 1 历史密文的解密支持。

[IETF revision history](https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/history/) · [Draft 06](https://www.ietf.org/archive/id/draft-connolly-cfrg-xwing-kem-06.html) · [Draft 11](https://www.ietf.org/archive/id/draft-connolly-cfrg-xwing-kem-11.html) · [CryptoKit](https://developer.apple.com/documentation/cryptokit/xwingmlkem768x25519) · [RustCrypto 0.1.1](https://docs.rs/crate/x-wing/0.1.1)

| Revisions | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| 06 → 07 | The SHAKE256 output lengths in the pseudocode are expressed in bits. Seed expansion still yields 96 bytes. | 疑似コードのSHAKE256出力長をビット表記に修正。シード展開の出力は96バイト。 | 伪代码中 SHAKE256 输出长度改用位数表示，种子扩展仍输出 96 字节。 |
| 07 → 08 | The construction clarifies how random inputs feed the deterministic functions. | 鍵生成とカプセル化で、決定的関数に渡す乱数の関係を明記。 | 明确了密钥生成、封装时随机输入与确定性函数的关系。 |
| 08 → 11 | The X-Wing Construction section and the three vectors agree across 08, 09, 10 and 11. | 08・09・10・11の構成手順と3組の既知解は一致。 | 08、09、10、11 四版的 X-Wing 构造步骤及三组已知答案一致。 |

## Suite assignment · 方式IDの割り当て · 方案标识符分配

On 2026-12-05 the IETF listed draft 11 as the latest revision. Reviewing the construction changes above and comparing all six revisions against the frozen vectors yielded one assignment for PQCE version 1, suite `0x01`. If a future review finds an incompatible change to key encoding, encapsulation or shared-secret derivation, assign an unused suite byte before emitting the new format. Keep the `0x01` decoder and its archived fixture. The independent generator also builds a negative control using the unassigned byte `0xff`, deriving the key and GCM tag over that header. Both the recipient and the keyring must reject it.

2026年12月5日時点でIETFに掲載された最新版は草案11です。上表の構成手順の変更と全6版の既知解を確認し、PQCEバージョン1には方式ID `0x01` のみを割り当てます。将来のレビューで鍵の符号化、カプセル化、共有秘密の導出に非互換な変更があれば、新形式の出力前に未使用のIDを割り当て、旧暗号文用の `0x01` デコーダーと固定データを維持します。独立生成器は未割り当ての `0xff` を含むヘッダーで鍵とGCMタグを計算した拒否検証用の暗号文も生成します。受信鍵とキーリングの両方で拒否を確認できます。

截至2026年12月5日，IETF 公布的最新版本为草案 11。审查上表的构造变化并比对全部六版的已知答案后，PQCE 版本 1 仅分配方案标识符 `0x01`。后续审查若发现密钥编码、封装或共享密钥派生存在不兼容变更，应在输出新格式前分配未使用的标识符，并保留 `0x01` 的解码器及历史密文样本。独立生成器还使用含未分配标识符 `0xff` 的标头派生密钥并计算 GCM 标签，以验证接收密钥和密钥环均拒绝此密文。

## Reproduce · 再検証 · 复现

Rust checks key reconstruction, deterministic encapsulation and decapsulation against all three vectors. Swift checks key reconstruction and decapsulation with CryptoKit. Node.js and Tauri 2 use the tested Rust core. The corpus is the exact [x-wing 0.1.1 test file](https://docs.rs/crate/x-wing/0.1.1/source/tests/test-vectors.json).

Rustでは3組すべてで鍵の復元、固定乱数によるカプセル化、共有秘密の復元を検証します。SwiftではCryptoKitで鍵と共有秘密を復元します。Node.jsとTauri 2は同じRust実装を使用します。

Rust 对三组样例验证密钥恢复、确定性封装和解封装。Swift 使用 CryptoKit 验证密钥恢复与解封装。Node.js 和 Tauri 2 共用已测试的 Rust 实现。

```sh
cargo test --locked -p pqc-kit --test xwing_vectors --test frozen_profile
swift test --package-path swift --filter 'XWingVectorTests|FrozenProfileTests'
node tests/profile1-reference.mjs swift/Tests/PQCKitTests/XWing/test-vectors.json
```

For a revision comparison, download the versioned IETF XML files and run the offline checker from the repository root.  
草案を再比較するには版指定のIETF XMLを取得し、リポジトリのルートからオフライン照合を実行します。  
如需复核草案，请下载指定版本的 IETF XML，在仓库根目录离线比对。

```sh
draft_dir=$(mktemp -d)
curl -fLsS 'https://www.ietf.org/archive/id/draft-connolly-cfrg-xwing-kem-[06-11].xml' -o "$draft_dir/draft-#1.xml"
python3 tests/compare-xwing-draft.py "$draft_dir"/draft-*.xml
```
