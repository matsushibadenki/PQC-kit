// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "PQCKit",
    platforms: [.macOS(.v26), .iOS(.v26)],
    products: [
        .library(name: "PQCKit", targets: ["PQCKit"]),
        .library(name: "PQCKitKeychain", targets: ["PQCKitKeychain"])
    ],
    targets: [
        .target(name: "PQCKit"),
        .target(name: "PQCKitKeychain", dependencies: ["PQCKit"]),
        .testTarget(name: "PQCKitTests", dependencies: ["PQCKit", "PQCKitKeychain"],
                    resources: [.copy("Profile1"), .copy("XWing")])
    ]
)
