// Plays haptic feedback (iOS) with UIKit's feedback generators.
//
// Generators are created on the main thread for each call. The call returns right away; the
// feedback itself plays on the main thread. Devices without a Taptic Engine (iPad, simulator)
// play nothing, which is not an error.

import Foundation
import UIKit
import WhiskerModule

@WhiskerModule
public final class HapticsModule: Module {
    public override func definition() -> ModuleDefinition {
        ModuleDefinition {
            Name("Haptics")

            // play({ kind }) -> true
            // kind: lightImpact | mediumImpact | heavyImpact | selection | success | warning | error
            Function("play") { args in
                let kind = Bridge.args(args)["kind"] as? String ?? ""
                guard Self.kinds.contains(kind) else { return Bridge.err("unknown haptic kind: \(kind)") }
                Bridge.onMain {
                    MainActor.assumeIsolated { Self.play(kind) }
                }
                return Bridge.ok(true)
            }
        }
    }

    private static let kinds: Set<String> = [
        "lightImpact", "mediumImpact", "heavyImpact", "selection", "success", "warning", "error",
    ]

    @MainActor
    private static func play(_ kind: String) {
        switch kind {
        case "lightImpact":
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
        case "mediumImpact":
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        case "heavyImpact":
            UIImpactFeedbackGenerator(style: .heavy).impactOccurred()
        case "selection":
            UISelectionFeedbackGenerator().selectionChanged()
        case "success":
            UINotificationFeedbackGenerator().notificationOccurred(.success)
        case "warning":
            UINotificationFeedbackGenerator().notificationOccurred(.warning)
        case "error":
            UINotificationFeedbackGenerator().notificationOccurred(.error)
        default:
            break
        }
    }
}
