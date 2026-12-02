// swift-tools-version:5.9
//
// SwiftPM manifest for the iOS implementation of `masamune-whisker-audio-playlist`.
// The package name must match the crate name, and the product / target name is the
// crate name in PascalCase (whisker-cng resolves modules by that convention).

import PackageDescription

let package = Package(
    name: "masamune-whisker-audio-playlist",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [
        .library(name: "MasamuneWhiskerAudioPlaylist", targets: ["MasamuneWhiskerAudioPlaylist"]),
    ],
    dependencies: [
        .package(url: "https://github.com/mathrunet/whisker.git", revision: "5f727e97054197acc532bdad738147218ef2e2ef"),
    ],
    targets: [
        .target(
            name: "MasamuneWhiskerAudioPlaylist",
            dependencies: [
                .product(name: "WhiskerModule", package: "whisker"),
            ],
            path: "ios/Sources/MasamuneWhiskerAudioPlaylist",
            plugins: [
                .plugin(name: "WhiskerModuleCodegenPlugin", package: "whisker"),
            ]
        ),
        // Plays generated audio on an iOS simulator or device and checks output deadlines and
        // output events against the clock (`xcodebuild test -scheme masamune-whisker-audio-playlist`).
        .testTarget(
            name: "MasamuneWhiskerAudioPlaylistTests",
            dependencies: [
                "MasamuneWhiskerAudioPlaylist",
                .product(name: "WhiskerModule", package: "whisker"),
            ],
            path: "ios/Tests/MasamuneWhiskerAudioPlaylistTests"
        ),
    ]
)
