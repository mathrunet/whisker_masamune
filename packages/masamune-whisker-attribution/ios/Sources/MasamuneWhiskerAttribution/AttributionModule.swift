// Install attribution on iOS (Apple Ads through AdServices).
//
// The attribution token is exchanged for the attribution record at Apple's Attribution API. Apple
// may not have the record yet right after the install (HTTP 404), so the request is retried up to
// three times, five seconds apart.

import Foundation
import WhiskerModule
#if canImport(AdServices)
import AdServices
#endif

@WhiskerModule
public final class AttributionModule: Module {
    public override func definition() -> ModuleDefinition {
        ModuleDefinition {
            Name("Attribution")

            AsyncFunction("installReferrer") { _, promise in
                Bridge.resolve(promise, nil)
            }

            // appleAdsAttribution() -> the attribution record (JSON string), or null without AdServices
            AsyncFunction("appleAdsAttribution") { _, promise in
                Task.detached {
                    do {
                        Bridge.resolve(promise, try await Self.appleAdsRecord())
                    } catch {
                        Bridge.reject(promise, error)
                    }
                }
            }
        }
    }

    private static let endpoint = URL(string: "https://api-adservices.apple.com/api/v1/")!
    private static let attempts = 3
    private static let retryDelay: UInt64 = 5_000_000_000

    private static func appleAdsRecord() async throws -> String? {
        #if canImport(AdServices)
        guard #available(iOS 14.3, macOS 11.1, *) else { return nil }
        let token: String
        do {
            token = try AAAttribution.attributionToken()
        } catch let error as AAAttributionError where error.code == .platformNotSupported {
            return nil
        }
        var request = URLRequest(url: endpoint)
        request.httpMethod = "POST"
        request.setValue("text/plain", forHTTPHeaderField: "Content-Type")
        request.httpBody = token.data(using: .utf8)
        request.timeoutInterval = 30
        for attempt in 1...attempts {
            let (data, response) = try await URLSession.shared.data(for: request)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            switch status {
            case 200:
                return String(data: data, encoding: .utf8)
            case 404 where attempt < attempts:
                try await Task.sleep(nanoseconds: retryDelay)
            default:
                throw AttributionError.http(status)
            }
        }
        throw AttributionError.http(404)
        #else
        return nil
        #endif
    }
}

private enum AttributionError: LocalizedError {
    case http(Int)

    var errorDescription: String? {
        switch self {
        case .http(let status): return "Apple Ads attribution request failed: HTTP \(status)"
        }
    }
}
