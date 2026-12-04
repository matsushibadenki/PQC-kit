# Swift Keychain · シードの保管と復元 · 种子存储与恢复

Add the optional `PQCKitKeychain` product to the app target. Use an app-specific service string and a stable account or key identifier. A service and account can hold both a recipient and a signer. Saving a second key of the same type returns `alreadyExists` and preserves the first key. During rotation, save the new key under a new identifier before retiring the old one.

アプリのターゲットに任意の製品 `PQCKitKeychain` を追加します。アプリ固有のサービス名と、毎回同じアカウント名または鍵IDを指定してください。同じサービス・アカウントに受信用と署名用のシードを1つずつ保管できます。同じ種類の鍵を再保存すると `alreadyExists` が返り、先に登録した鍵が維持されます。鍵更新時は新しいIDで保存してから旧鍵を廃止します。

在应用目标中添加可选产品 `PQCKitKeychain`。使用应用专属的服务名和稳定的账户名或密钥标识。同一服务和账户可以分别保存接收密钥及签名密钥。重复保存同一类型会返回 `alreadyExists`，原密钥仍然有效。轮换时先用新标识保存新密钥，再停用旧密钥。

```swift
import Foundation
import LocalAuthentication
import PQCKit
import PQCKitKeychain

let store = SeedKeychain(service: "com.example.files.pqc")

func enrollDevice() throws {
    try store.save(Signer(), account: "signing-v1", protection: .biometryCurrentSet)
}

func signDocument(_ document: Data, prompt: String) throws -> Data {
    let context = LAContext()
    context.localizedReason = prompt
    let signer = try store.restoreSigner(account: "signing-v1", context: context)
    return try signer.sign(document)
}
```

| Operation · 操作 · 操作 | Swift |
| --- | --- |
| Save recipient · 受信鍵を保存 · 保存接收密钥 | `try store.save(recipient, account: id)` |
| Restore recipient · 受信鍵を復元 · 恢复接收密钥 | `let key = try store.restoreRecipient(account: id)` |
| Remove one seed · 指定のシードを削除 · 删除指定种子 | `try store.remove(.recipient, account: id)` |

## Access · アクセス条件 · 访问条件

Items use the data-protection Keychain and stay on the device. The default is `whenUnlocked`. Selecting `biometryCurrentSet` at save time also requires the enrolled biometrics for subsequent reads. Changing the enrolled biometric set invalidates the item. Include a localized `NSFaceIDUsageDescription` in apps that use Face ID. Use an appropriately signed host with Keychain access. Call these synchronous APIs off the UI thread. The ACL governs restoration. A restored key can perform operations for as long as the app retains it. [Apple accessibility](https://developer.apple.com/documentation/security/ksecattraccessiblewhenunlockedthisdeviceonly) · [Apple biometric access control](https://developer.apple.com/documentation/security/secaccesscontrolcreateflags/biometrycurrentset)

データ保護Keychainに保存し、既定では端末のロック解除中にこの端末から読み出せます。保存時に `biometryCurrentSet` を選ぶと、復元には登録済みの生体情報が必要です。登録内容が変わると項目は無効になります。Face IDを使うアプリは `NSFaceIDUsageDescription` をローカライズし、Keychain利用権限のある署名済みホストから呼び出してください。同期APIなのでUIスレッド外で実行します。生体認証が保護するのは鍵の復元です。復元した鍵は、アプリが保持している間は署名・復号に使えます。

种子保存在数据保护钥匙串中，默认只能在本设备解锁时读取。保存时选择 `biometryCurrentSet` 会要求读取时使用已登记的生物特征。变更登记的生物特征后，该项将失效。使用 Face ID 的应用需提供本地化的 `NSFaceIDUsageDescription`。请从具有钥匙串权限的已签名宿主调用，并在 UI 线程之外执行同步操作。生物认证保护密钥的恢复过程，应用持有已恢复的密钥期间可以继续签名或解密。

## Errors · エラーの扱い · 错误处理

| `SeedKeychainError` | English | 日本語 | 简体中文 |
| --- | --- | --- | --- |
| `userCancelled` | The OS reported user cancellation. | OSがユーザーの取消を通知。 | 系统报告用户取消。 |
| `credentialUnavailable(status)` | Item missing, authentication failed, interaction unavailable or Keychain locked/unavailable. | 項目なし、認証不成立、対話不可、Keychainのロック・利用不可。 | 项目不存在、认证失败、无法交互或钥匙串锁定、不可用。 |
| `cryptographicFailure` | The read succeeded but the stored seed could not reconstruct the requested key. | 読み取りには成功したが、シードから鍵を再構築できない。 | 读取成功，但无法从种子重建密钥。 |
| `alreadyExists` | The slot is occupied. | 同じ保存先に登録済み。 | 同一位置已有密钥。 |
| `keychainFailure(status)` | Other Keychain errors, including a missing entitlement. | 権限設定の不足など、その他のKeychainエラー。 | 其他钥匙串错误，包括宿主缺少权限。 |

`SeedKeychainError` applies to storage and restoration. Subsequent cryptographic operations use the error types of `PQCKit` and CryptoKit.  
`SeedKeychainError` は保存・復元時のエラーです。復元後の署名・復号では `PQCKit` とCryptoKitのエラーを扱います。  
`SeedKeychainError` 用于存储和恢复阶段。后续签名及解密使用 `PQCKit` 和 CryptoKit 的错误类型。
