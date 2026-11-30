// Short sound effects with one prepared AVAudioPlayer per sound.
//
// The audio session uses the `.ambient` category: the Ring/Silent switch and the screen lock
// silence it and it mixes with audio from other apps. `play` is synchronous and returns as soon
// as playback starts; playing a sound again restarts it.

import AVFoundation
import Foundation
import WhiskerModule

@WhiskerModule
public final class SoundEffectModule: Module {
    public override func definition() -> ModuleDefinition {
        ModuleDefinition {
            Name("SoundEffect")

            // preload({ sounds: [{ id, path }] }) -> null once every sound is prepared
            AsyncFunction("preload") { args, promise in
                let sounds = Bridge.args(args)["sounds"] as? [[String: Any]] ?? []
                DispatchQueue.global(qos: .userInitiated).async {
                    do {
                        try SoundEffectStore.shared.preload(sounds)
                        Bridge.resolve(promise, nil)
                    } catch {
                        Bridge.reject(promise, error)
                    }
                }
            }

            // play({ id }) -> null; restarts the sound when it is already playing
            Function("play") { args in
                guard let id = Bridge.args(args)["id"] as? String else { return Bridge.err("No value for id") }
                guard SoundEffectStore.shared.play(id) else { return Bridge.err("sound is not preloaded: \(id)") }
                return Bridge.ok(nil)
            }
        }
    }
}

enum SoundEffectError: LocalizedError {
    case invalidSound
    case fileNotFound(String)

    var errorDescription: String? {
        switch self {
        case .invalidSound: return "each sound needs an id and a path"
        case let .fileNotFound(path): return "sound file not found: \(path)"
        }
    }
}

final class SoundEffectStore {
    static let shared = SoundEffectStore()

    private let lock = NSLock()
    private var players: [String: AVAudioPlayer] = [:]

    func preload(_ sounds: [[String: Any]]) throws {
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.ambient, mode: .default)
        try session.setActive(true)
        #endif
        var prepared: [String: AVAudioPlayer] = [:]
        for sound in sounds {
            guard let id = sound["id"] as? String, let path = sound["path"] as? String else {
                throw SoundEffectError.invalidSound
            }
            let url = Self.url(path)
            guard FileManager.default.fileExists(atPath: url.path) else {
                throw SoundEffectError.fileNotFound(path)
            }
            let player = try AVAudioPlayer(contentsOf: url)
            player.prepareToPlay()
            prepared[id] = player
        }
        lock.lock()
        players.merge(prepared) { _, new in new }
        lock.unlock()
    }

    func play(_ id: String) -> Bool {
        lock.lock()
        let player = players[id]
        lock.unlock()
        guard let player else { return false }
        player.currentTime = 0
        if !player.isPlaying {
            player.play()
        }
        return true
    }

    /// A whisker-asset path (absolute), a `file://` URL, or a path relative to the bundled
    /// `whisker_assets` directory.
    static func url(_ path: String) -> URL {
        if path.hasPrefix("file://"), let url = URL(string: path) {
            return url
        }
        if path.hasPrefix("/") {
            return URL(fileURLWithPath: path)
        }
        return Bundle.main.bundleURL
            .appendingPathComponent("whisker_assets")
            .appendingPathComponent(path)
    }
}
