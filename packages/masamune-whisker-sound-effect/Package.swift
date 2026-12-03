// swift-tools-version:5.9
//
// SwiftPM manifest for the iOS implementation of `masamune-whisker-sound-effect`.
// The package name must match the crate name, and the product / target name is the
// crate name in PascalCase (whisker-cng resolves modules by that convention).

import PackageDescription

let package = Package(
    name: "masamune-whisker-sound-effect",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [
        .library(name: "MasamuneWhiskerSoundEffect", targets: ["MasamuneWhiskerSoundEffect"]),
    ],
    dependencies: [
        .package(url: "https://github.com/mathrunet/whisker.git", revision: "992dc9682f3efa0726a8586edf54c82657b2db8e"),
    ],
    targets: [
        .target(
            name: "MasamuneWhiskerSoundEffect",
            dependencies: [
                .product(name: "WhiskerModule", package: "whisker"),
            ],
            path: "ios/Sources/MasamuneWhiskerSoundEffect",
            plugins: [
                .plugin(name: "WhiskerModuleCodegenPlugin", package: "whisker"),
            ]
        ),
    ]
)
