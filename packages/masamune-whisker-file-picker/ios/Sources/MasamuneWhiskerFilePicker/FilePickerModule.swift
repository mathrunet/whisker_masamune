// File picking with UIDocumentPickerViewController. Moves the picker's copies into the caches
// directory, like the Android module.

import UIKit
import UniformTypeIdentifiers
import WhiskerModule

@WhiskerModule
public final class FilePickerModule: Module {
    /// Sessions waiting for the user (the picker holds its delegate weakly).
    private var sessions: [ObjectIdentifier: PickSession] = [:]

    public override func definition() -> ModuleDefinition {
        ModuleDefinition {
            Name("FilePicker")

            // pickFiles({ multiple, maxBytes }) -> { files: [{ path, name, mime, size }], too_large: [name] }
            AsyncFunction("pickFiles") { [weak self] args, promise in
                let json = Bridge.args(args)
                let multiple = json["multiple"] as? Bool ?? false
                let maxBytes = (json["maxBytes"] as? NSNumber)?.int64Value ?? Int64.max
                Bridge.onMain {
                    guard let self else {
                        Bridge.reject(promise, "FilePicker module released")
                        return
                    }
                    guard let presenter = Self.presenter() else {
                        Bridge.reject(promise, "no window")
                        return
                    }
                    let session = PickSession(maxBytes: maxBytes, promise: promise)
                    let id = ObjectIdentifier(session)
                    session.onFinish = { [weak self] in self?.sessions[id] = nil }
                    self.sessions[id] = session
                    session.present(from: presenter, multiple: multiple)
                }
            }
        }
    }

    /// Top-most view controller of the key window.
    private static func presenter() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let ordered = scenes.filter { $0.activationState == .foregroundActive } + scenes
        let window = ordered.lazy.compactMap { $0.windows.first(where: \.isKeyWindow) ?? $0.windows.first }.first
        guard var top = window?.rootViewController else { return nil }
        while let presented = top.presentedViewController, !presented.isBeingDismissed {
            top = presented
        }
        return top
    }
}

/// One pick: presents the picker, then moves the chosen files off the main thread.
private final class PickSession: NSObject, UIDocumentPickerDelegate, UIAdaptivePresentationControllerDelegate {
    private static let worker = DispatchQueue(label: "masamune-whisker-file-picker")

    private let maxBytes: Int64
    private let promise: WhiskerPromise
    /// Cancelling can be reported by both delegates; the promise settles once. Main thread only.
    private var settled = false
    var onFinish: (() -> Void)?

    init(maxBytes: Int64, promise: WhiskerPromise) {
        self.maxBytes = maxBytes
        self.promise = promise
    }

    func present(from presenter: UIViewController, multiple: Bool) {
        // `.data` leaves out folders and packages. `asCopy` needs no security-scoped access.
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true)
        picker.allowsMultipleSelection = multiple
        picker.delegate = self
        presenter.present(picker, animated: true)
        picker.presentationController?.delegate = self
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard begin() else { return }
        Self.worker.async { [self] in
            var moved: [URL] = []
            do {
                let directory = try Self.directory()
                var files: [[String: Any?]] = []
                var tooLarge: [String] = []
                for url in urls {
                    let values = try url.resourceValues(forKeys: [.fileSizeKey, .contentTypeKey])
                    let size = Int64(values.fileSize ?? 0)
                    if size > maxBytes {
                        try? FileManager.default.removeItem(at: url)
                        tooLarge.append(url.lastPathComponent)
                        continue
                    }
                    let target = directory.appendingPathComponent(UUID().uuidString)
                    try FileManager.default.moveItem(at: url, to: target)
                    moved.append(target)
                    files.append([
                        "path": target.path,
                        "name": url.lastPathComponent,
                        "mime": values.contentType?.preferredMIMEType,
                        "size": size,
                    ])
                }
                Bridge.resolve(promise, ["files": files, "too_large": tooLarge] as [String: Any])
            } catch {
                moved.forEach { try? FileManager.default.removeItem(at: $0) }
                Bridge.reject(promise, error)
            }
            finish()
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        cancel()
    }

    /// The sheet was swiped away.
    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        cancel()
    }

    private func cancel() {
        guard begin() else { return }
        Bridge.resolve(promise, [String: Any]())
        finish()
    }

    private func begin() -> Bool {
        defer { settled = true }
        return !settled
    }

    private func finish() {
        Bridge.onMain { [self] in
            onFinish?()
            onFinish = nil
        }
    }

    private static func directory() throws -> URL {
        let caches = try FileManager.default.url(for: .cachesDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        let directory = caches.appendingPathComponent("masamune_whisker_file_picker", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory
    }
}
