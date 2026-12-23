import Foundation
import UserNotifications

/// Makes the system's alerts match the plan that Rust returns.
actor AlertScheduler {
    static let shared = AlertScheduler()

    static let category = "alert"
    static let done = "done"
    static let snooze = "snooze"
    static let snoozeMinutes: UInt32 = 10

    /// iOS keeps 64 pending notifications per app. A few are left spare.
    private static let limit: UInt32 = 60

    private let center = UNUserNotificationCenter.current()

    /// Records what arrived, then replaces everything still to come.
    func sync() async throws {
        try Core.engine.setTimeZone(timeZone: TimeZone.current.identifier)
        for notification in await center.deliveredNotifications() {
            try Core.engine.delivered(
                alertId: notification.request.identifier, atMs: notification.date.milliseconds)
        }

        let plan = try Core.engine.plan(nowMs: Date().milliseconds, limit: Self.limit)
        let wanted = Set(plan.map(\.id))
        let stale = await center.pendingNotificationRequests()
            .map(\.identifier)
            .filter { !wanted.contains($0) }
        center.removePendingNotificationRequests(withIdentifiers: stale)
        for alert in plan {
            try await center.add(request(for: alert))
        }
        if #available(iOS 26, *) {
            try await CriticalAlarms.sync(plan)
        }
    }

    /// Records an answer from a notification or an alarm, and quiets the repeats.
    func answer(alertID: String, snooze: Bool) async throws {
        if snooze {
            try Core.engine.snooze(
                alertId: alertID, minutes: Self.snoozeMinutes, nowMs: Date().milliseconds)
        } else {
            try Core.engine.done(alertId: alertID)
        }
        try await sync()
        let reminder = Self.thread(of: alertID)
        let answered = await center.deliveredNotifications()
            .map(\.request)
            .filter { $0.content.threadIdentifier == reminder }
            .map(\.identifier)
        center.removeDeliveredNotifications(withIdentifiers: answered)
    }

    func requestPermission() async throws {
        _ = try await center.requestAuthorization(options: [.alert, .sound])
        if #available(iOS 26, *) {
            try await CriticalAlarms.requestPermission()
        }
    }

    func isAllowed() async -> Bool {
        guard await center.notificationSettings().authorizationStatus == .authorized else {
            return false
        }
        if #available(iOS 26, *) {
            return CriticalAlarms.isAllowed
        }
        return true
    }

    nonisolated func registerButtons() {
        let texts = Core.texts
        let actions = [
            UNNotificationAction(identifier: Self.done, title: texts.done),
            UNNotificationAction(identifier: Self.snooze, title: texts.snooze),
        ]
        UNUserNotificationCenter.current().setNotificationCategories([
            UNNotificationCategory(
                identifier: Self.category, actions: actions, intentIdentifiers: [])
        ])
    }

    private func request(for alert: PlannedAlert) -> UNNotificationRequest {
        let content = UNMutableNotificationContent()
        content.title = alert.title
        content.sound = .default
        content.categoryIdentifier = Self.category
        content.threadIdentifier = Self.thread(of: alert.id)

        // Clock parts without a time zone: after travel, the alert keeps its local time
        // even if the app hasn't been opened.
        let parts = Calendar(identifier: .gregorian).dateComponents(
            [.year, .month, .day, .hour, .minute, .second],
            from: Date(milliseconds: alert.fireAtMs))
        let trigger = UNCalendarNotificationTrigger(dateMatching: parts, repeats: false)
        return UNNotificationRequest(identifier: alert.id, content: content, trigger: trigger)
    }

    /// The reminder an alert belongs to, which groups its repeats.
    private static func thread(of alertID: String) -> String {
        String(alertID.prefix { $0 != ":" })
    }
}
