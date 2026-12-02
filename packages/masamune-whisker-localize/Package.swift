// swift-tools-version:5.9
//
// SwiftPM manifest for the iOS implementation of `masamune-whisker-localize`.
// The package name must match the crate name, and the product / target name is the
// crate name in PascalCase (whisker-cng resolves modules by that convention).

import PackageDescription

let package = Package(
    name: "masamune-whisker-localize",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [
        .library(name: "MasamuneWhiskerLocalize", targets: ["MasamuneWhiskerLocalize"]),
    ],
    dependencies: [
        .package(url: "https://github.com/mathrunet/whisker.git", revision: "09b7ba95751c06cbc83d595db78ac4f2e03b5e5d"),
    ],
    targets: [
        .target(
            name: "MasamuneWhiskerLocalize",
            dependencies: [
                .product(name: "WhiskerModule", package: "whisker"),
            ],
            path: "ios/Sources/MasamuneWhiskerLocalize",
            plugins: [
                .plugin(name: "WhiskerModuleCodegenPlugin", package: "whisker"),
            ]
        ),
    ]
)
