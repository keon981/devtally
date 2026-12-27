// swift-tools-version: 6.2
import PackageDescription

// `scripts/bundle-macos.sh` builds the Rust library and writes Sources/Engine and EngineFFI first.
let rustLibrary = "\(Context.packageDirectory)/../target/release"

let package = Package(
    name: "DevTally",
    defaultLocalization: "zh-Hant",
    platforms: [.macOS(.v26)],
    targets: [
        .systemLibrary(name: "devtally_ffiFFI", path: "EngineFFI"),
        .target(name: "Engine", dependencies: ["devtally_ffiFFI"]),
        .executableTarget(
            name: "DevTally",
            dependencies: ["Engine"],
            linkerSettings: [
                .unsafeFlags(["-L\(rustLibrary)"]),
                .linkedLibrary("devtally_ffi"),
                .linkedLibrary("iconv"),
                .linkedLibrary("z"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("IOKit"),
            ]
        ),
        .testTarget(name: "DevTallyTests", dependencies: ["DevTally"]),
    ],
    swiftLanguageModes: [.v5]
)
