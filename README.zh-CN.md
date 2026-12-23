# PQC Kit

PQC Kit 是一个密码学库，让使用不同语言开发的应用和服务器能够交换加密消息、验证数字签名。它结合传统密码学与后量子密码学（PQC），也支持通过挑战应答验证已注册设备的身份。

[English](README.md) · [日本語](README.ja.md) · 简体中文

可以在 Swift 中加密消息，在 Node.js 中解密，也可以在 Rust 中签名，由 iOS 应用验证。包括 Android Java、C 和 C++ 在内的各软件包共用一种二进制格式。加密采用 X-Wing（ML-KEM-768 与 X25519）、HKDF-SHA384 和 AES-256-GCM。验证签名时，Ed25519 和 ML-DSA-65 必须同时通过。

轮换接收密钥时，可通过密钥环发布当前公钥，同时用保留的旧密钥解密历史消息。

可通过 Rust HTTP 服务和开发用 Node.js 命令行客户端体验[设备登录](docs/LOGIN.md)。[Swift 钥匙串](docs/SWIFT-KEYCHAIN.md)和 [Android Keystore](docs/ANDROID.md#device-login) 客户端每次登录都要求系统验证身份。[C 和 C++](docs/C-CXX.md#login-approval) 应用自行提供授权回调和 HTTP 客户端。

## 软件包的工作原理

```mermaid
flowchart TD
    Swift["Swift · PQCKit"] --> Apple["Apple CryptoKit"]
    Node["Node.js<br/>Node-API"] --> Rust["Rust · pqc-kit"]
    Android["Android Java · JNI"] --> Rust
    Native["C / C++ · C ABI"] --> Rust
    App["Rust API"] --> Rust
    View["Tauri 2 WebView"] -->|"命令和文档句柄"| Plugin["Rust 插件<br/>保存文档和密钥"]
    Plugin -->|"应答返回调用方"| View
    Plugin --> Rust
    Apple --> Format["Profile 1<br/>密文与分离式签名"]
    Rust --> Format
```

### 重新打开 Tauri 面板

```mermaid
sequenceDiagram
    participant A as 原面板
    participant R as Rust 宿主
    participant B as 重建后的面板
    A->>R: 请求解密密文
    Note over A: 窗口关闭
    Note over B: 同一标签下的新 WebView
    Note over R: 完成原 IPC 请求的应答
    B->>R: 使用新的文档句柄请求签名
    R-->>B: 本次请求的签名
```

## 软件包接入

| 软件包 | 接入方式 |
| --- | --- |
| [Swift](swift/) | 将本地 Swift 软件包添加到 iOS 26 及以上或 macOS 26 及以上的目标，底层使用 CryptoKit。 |
| [Android Java](android/) | 将 arm64-v8a AAR 作为文件依赖引入。[构建步骤、Java API 与 Keystore 存储](docs/ANDROID.md) |
| [Node.js](nodejs/) | 用 npm 安装与操作系统和 Node.js CPU 架构匹配的归档，内含 TypeScript 声明。 |
| [Rust](rust/) | 在 Cargo 中将 `pqc-kit` 添加为本地路径依赖。 |
| [C 与 C++](c/) | 包含 `pqc_kit.h`，通过 CMake 链接共享库。[构建步骤与 API](docs/C-CXX.md) |
| [Tauri 2](tauri2/) | 注册 Rust 插件，向所选 WebView 授予命令权限。前端通过句柄操作保存在 Rust 中的文档。 |

准备好 Rust 和 C 构建工具后，在仓库根目录运行以下命令即可生成经过验证的归档。使用方只需 Node.js 和 npm。[安装说明](docs/NODE-DISTRIBUTION.md)

```sh
npm --prefix nodejs run pack:native
```

应用负责验证公钥与身份的绑定，并保护导出的私钥种子。知道接收方公钥的人都可以为其加密消息。如需确认发送方身份，请同时验证签名。此初版协议尚未经独立安全审计。

[接入示例](docs/USAGE.md) · [Android Java、Swift、Node.js 与 Rust 设备认证](docs/DEVICE-AUTH.md) · [设计与二进制格式](docs/DESIGN.md) · [路线图与验证进度](docs/ROADMAP.md) · [MIT 许可证](LICENSE) · [稳定版条件和兼容性测试](docs/RELEASE-ASSURANCE.md)
