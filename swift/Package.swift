// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "PQCKit",
    platforms: [.macOS(.v26), .iOS(.v26)],
    products: [.library(name: "PQCKit", targets: ["PQCKit"])],
    targets: [.target(name: "PQCKit"), .testTarget(name: "PQCKitTests", dependencies: ["PQCKit"],
                                               resources: [.copy("Profile1"), .copy("XWing")])]
)
