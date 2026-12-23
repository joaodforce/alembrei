import SwiftUI

@MainActor
final class MainModel: ObservableObject {
    @Published private(set) var isReady = true
    @Published private(set) var reminders: [Reminder] = []
    @Published private(set) var upcoming: [PlannedAlert] = []
    @Published private(set) var report = Report(delivered: 0, missing: 0, worstDelayMs: 0)
    @Published var problem: String?

    func refresh() async {
        await run {}
    }

    func allow() async {
        await run { try await AlertScheduler.shared.requestPermission() }
    }

    func add(_ title: String, _ schedule: Repeat, critical: Bool) async {
        await run {
            _ = try Core.engine.add(
                title: title, repeat: schedule, strength: critical ? .critical : .normal,
                nowMs: Date().milliseconds)
        }
    }

    func remove(_ reminder: Reminder) async {
        await run { try Core.engine.remove(reminderId: reminder.id) }
    }

    func startWeekTest() async {
        await run {
            try Core.engine.startWeekTest(
                title: Core.texts.weekTestTitle, nowMs: Date().milliseconds)
        }
    }

    /// Makes a change, updates the system's alerts, then reads everything again.
    private func run(_ change: () async throws -> Void) async {
        do {
            try await change()
            try await AlertScheduler.shared.sync()
            upcoming = try Array(Core.engine.plan(nowMs: Date().milliseconds, limit: 60).prefix(10))
        } catch {
            problem = error.localizedDescription
        }
        reminders = Core.engine.reminders()
        report = Core.engine.report(nowMs: Date().milliseconds)
        isReady = await AlertScheduler.shared.isAllowed()
    }
}

struct MainView: View {
    @ObservedObject var model: MainModel
    @State private var title = ""
    @State private var critical = false

    private let texts = Core.texts

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text(model.isReady ? texts.alertsReady : texts.alertsBlocked)
                    if !model.isReady {
                        Button(texts.allow) { Task { await model.allow() } }
                    }
                }
                newReminder
                if !model.reminders.isEmpty {
                    Section {
                        ForEach(model.reminders, id: \.id) { reminder in
                            Text(reminder.title)
                                .swipeActions {
                                    Button(texts.remove, role: .destructive) {
                                        Task { await model.remove(reminder) }
                                    }
                                }
                        }
                    }
                }
                upcoming
                Section(texts.report) {
                    LabeledContent(texts.delivered, value: "\(model.report.delivered)")
                    LabeledContent(texts.missing, value: "\(model.report.missing)")
                    LabeledContent(
                        texts.worstDelay, value: "\(model.report.worstDelayMs / 1000)")
                }
            }
            .navigationTitle("Alembrei")
            .alert(
                model.problem ?? "",
                isPresented: Binding(
                    get: { model.problem != nil }, set: { if !$0 { model.problem = nil } })
            ) {}
        }
    }

    private var newReminder: some View {
        Section(texts.newReminder) {
            TextField(texts.titleHint, text: $title)
            Toggle(texts.critical, isOn: $critical)
            Button(texts.addOnce) {
                add(.once(atMs: Date(timeIntervalSinceNow: 120).milliseconds))
            }
            Button(texts.addDaily) {
                let now = Calendar.current.dateComponents([.hour, .minute], from: Date())
                add(.daily(hour: UInt8(now.hour ?? 0), minute: UInt8(now.minute ?? 0)))
            }
            Button(texts.startWeekTest) { Task { await model.startWeekTest() } }
        }
    }

    private var upcoming: some View {
        Section(texts.upcoming) {
            if model.upcoming.isEmpty {
                Text(texts.nothingUpcoming).foregroundStyle(.secondary)
            }
            ForEach(model.upcoming, id: \.id) { alert in
                LabeledContent(alert.title) {
                    Text(
                        Date(milliseconds: alert.fireAtMs),
                        format: .dateTime.weekday().hour().minute())
                }
            }
        }
    }

    private func add(_ schedule: Repeat) {
        let name = title.trimmingCharacters(in: .whitespaces)
        let isCritical = critical
        title = ""
        Task {
            await model.add(name.isEmpty ? texts.newReminder : name, schedule, critical: isCritical)
        }
    }
}
