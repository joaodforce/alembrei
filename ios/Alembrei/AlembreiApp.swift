import BackgroundTasks
import SwiftUI
import UserNotifications

@main
struct AlembreiApp: App {
    private static let refreshTask = "dev.joaodforce.alembrei.refresh"

    @UIApplicationDelegateAdaptor private var delegate: AppDelegate
    @Environment(\.scenePhase) private var scenePhase
    @StateObject private var model = MainModel()

    var body: some Scene {
        WindowGroup {
            MainView(model: model)
        }
        .onChange(of: scenePhase) { _, phase in
            switch phase {
            case .active: Task { await model.refresh() }
            case .background: Self.requestRefresh()
            default: break
            }
        }
        // iOS chooses when this runs, if at all. It only tops up the alerts already set.
        .backgroundTask(.appRefresh(Self.refreshTask)) {
            await Self.requestRefresh()
            try? await AlertScheduler.shared.sync()
        }
    }

    private static func requestRefresh() {
        let request = BGAppRefreshTaskRequest(identifier: refreshTask)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 6 * 60 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }
}

final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        AlertScheduler.shared.registerButtons()
        return true
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        [.banner, .list, .sound]
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse
    ) async {
        let notification = response.notification
        let id = notification.request.identifier
        // The answered notification is already gone from the list that sync reads.
        try? Core.engine.delivered(alertId: id, atMs: notification.date.milliseconds)
        switch response.actionIdentifier {
        case AlertScheduler.done:
            try? await AlertScheduler.shared.answer(alertID: id, snooze: false)
        case AlertScheduler.snooze:
            try? await AlertScheduler.shared.answer(alertID: id, snooze: true)
        default:
            break
        }
    }
}
