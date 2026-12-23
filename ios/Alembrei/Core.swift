import Foundation

/// Access to the Rust core, which holds the reminders and decides what fires when.
enum Core {
    static let engine: Engine = {
        do {
            let directory = try FileManager.default.url(
                for: .applicationSupportDirectory, in: .userDomainMask,
                appropriateFor: nil, create: true)
            // Alerts can be answered while the phone is locked, so the file must open then too.
            try FileManager.default.setAttributes(
                [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication],
                ofItemAtPath: directory.path)
            return try Engine.open(
                directory: directory.path, timeZone: TimeZone.current.identifier)
        } catch {
            fatalError("Could not open the reminders: \(error)")
        }
    }()

    static var texts: Texts {
        AlembreiTexts.current
    }
}

/// The shared texts, in the language iOS picked for the app.
private enum AlembreiTexts {
    static let current = texts(languageTag: Bundle.main.preferredLocalizations.first ?? "en")
}

extension Date {
    var milliseconds: Int64 { Int64((timeIntervalSince1970 * 1000).rounded()) }

    init(milliseconds: Int64) {
        self.init(timeIntervalSince1970: Double(milliseconds) / 1000)
    }
}
