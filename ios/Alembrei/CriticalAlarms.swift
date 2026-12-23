import AlarmKit
import AppIntents
import CryptoKit
import Foundation
import SwiftUI

/// Rings critical reminders through the system's own alarms.
///
/// Each one also has an ordinary notification, in case the alarm doesn't ring.
@available(iOS 26, *)
enum CriticalAlarms {
    struct Metadata: AlarmMetadata {}

    static var isAllowed: Bool {
        AlarmManager.shared.authorizationState == .authorized
    }

    static func requestPermission() async throws {
        _ = try await AlarmManager.shared.requestAuthorization()
    }

    static func sync(_ plan: [PlannedAlert]) async throws {
        guard isAllowed else { return }
        let manager = AlarmManager.shared
        // Repeats stay ordinary notifications, because iOS drops alarms set close together.
        let wanted = plan.filter { $0.strength == .critical && !$0.isRepeat }
        let ids = Set(wanted.map { identifier(for: $0.id) })
        let existing = try manager.alarms

        // An alarm that is ringing right now isn't in the plan any more. Leave it alone.
        for alarm in existing where alarm.state == .scheduled && !ids.contains(alarm.id) {
            try manager.cancel(id: alarm.id)
        }
        let scheduled = Set(existing.map(\.id))
        for alert in wanted where !scheduled.contains(identifier(for: alert.id)) {
            _ = try await manager.schedule(
                id: identifier(for: alert.id), configuration: configuration(for: alert))
        }
    }

    private static func configuration(
        for alert: PlannedAlert
    ) -> AlarmManager.AlarmConfiguration<Metadata> {
        let texts = Core.texts
        let presentation = AlarmPresentation.Alert(
            title: LocalizedStringResource(stringLiteral: alert.title),
            stopButton: AlarmButton(
                text: LocalizedStringResource(stringLiteral: texts.done),
                textColor: .white, systemImageName: "checkmark"),
            secondaryButton: AlarmButton(
                text: LocalizedStringResource(stringLiteral: texts.snooze),
                textColor: .white, systemImageName: "zzz"),
            secondaryButtonBehavior: .custom)
        return AlarmManager.AlarmConfiguration(
            schedule: .fixed(Date(milliseconds: alert.fireAtMs)),
            attributes: AlarmAttributes(
                presentation: AlarmPresentation(alert: presentation),
                metadata: Metadata(),
                tintColor: .blue),
            stopIntent: AnswerAlarmIntent(alertID: alert.id, snooze: false),
            secondaryIntent: AnswerAlarmIntent(alertID: alert.id, snooze: true))
    }

    /// AlarmKit needs a UUID. Deriving it from the alert id gives the same one every time.
    static func identifier(for alertID: String) -> UUID {
        let hash = Array(SHA256.hash(data: Data(alertID.utf8)).prefix(16))
        return hash.withUnsafeBytes { UUID(uuid: $0.loadUnaligned(as: uuid_t.self)) }
    }
}

/// Runs when the person taps Done or Snooze on a ringing alarm.
@available(iOS 26, *)
struct AnswerAlarmIntent: LiveActivityIntent {
    static let title: LocalizedStringResource = "Alembrei"
    static let isDiscoverable = false

    @Parameter(title: "Alert") var alertID: String
    @Parameter(title: "Snooze") var snooze: Bool

    init() {}

    init(alertID: String, snooze: Bool) {
        self.alertID = alertID
        self.snooze = snooze
    }

    func perform() async throws -> some IntentResult {
        try? AlarmManager.shared.stop(id: CriticalAlarms.identifier(for: alertID))
        try await AlertScheduler.shared.answer(alertID: alertID, snooze: snooze)
        return .result()
    }
}
