import AppKit
import Engine
import Observation

/// Runs one of the engine's blocking calls away from the main thread.
func offMain<T>(_ work: @escaping () throws -> T) async throws -> T {
    try await withCheckedThrowingContinuation { continuation in
        DispatchQueue.global(qos: .userInitiated).async {
            continuation.resume(with: Result { try work() })
        }
    }
}

extension Error {
    /// The engine's errors are already written for the user.
    var message: String {
        if let error = self as? EngineError, case let .Failed(message) = error { message } else { localizedDescription }
    }
}

@MainActor @Observable
final class AppModel {
    static let shared = AppModel()

    var page: Page? = .projects
    var notice: String?
    let projects = ProjectsModel()
    let cleaning = CleaningModel()
    let status = StatusModel()

    var preferences: Preferences {
        didSet {
            guard preferences != oldValue else { return }
            do {
                try savePreferences(preferences: preferences)
            } catch {
                notice = "設定無法保存：\(error.message)"
            }
            apply()
            if needsRescan(old: oldValue, new: preferences) {
                projects.scan(preferences)
            }
        }
    }

    private init() {
        let loaded = loadPreferences()
        preferences = loaded.preferences
        notice = loaded.warning
        // NSApp does not exist yet while the app's properties are being set up.
        Task {
            apply()
            projects.scan(preferences)
        }
    }

    private func apply() {
        NSApp.appearance = switch preferences.appearance {
        case .system: nil
        case .light: NSAppearance(named: .aqua)
        case .dark: NSAppearance(named: .darkAqua)
        }
        status.inMenuBar = preferences.menuBar
    }

    func addRoot(_ url: URL) {
        preferences = addingRoot(preferences: preferences, path: url.path(percentEncoded: false))
    }

    func addEmail(_ email: String) {
        preferences = addingEmail(preferences: preferences, email: email)
    }
}

/// Hands the engine's callbacks, which come from its own threads, to an async stream.
private final class ProjectRelay: ProjectListener, @unchecked Sendable {
    let events: AsyncStream<ProjectEvent>
    private let feed: AsyncStream<ProjectEvent>.Continuation

    init() { (events, feed) = AsyncStream.makeStream() }
    func onEvent(event: ProjectEvent) { feed.yield(event) }
    func finish() { feed.finish() }
}

struct Project: Identifiable, Equatable {
    let path: String
    var summary: ProjectSummary?
    var error: String?
    var bytes: UInt64?
    var languages: [Language] = []

    var id: String { path }
    var name: String { summary?.name ?? URL(filePath: path).lastPathComponent }

    // What the table sorts by; projects without a value go last when the largest come first.
    var sortName: String { name.lowercased() }
    var lastCommit: Date { summary?.lastCommit ?? .distantPast }
    var myCommits: UInt64 { summary?.myCommits ?? 0 }
    var myMinutes: Int64 { summary?.myMinutes ?? 0 }
    var size: UInt64 { bytes ?? 0 }
}

@MainActor @Observable
final class ProjectsModel {
    private(set) var all: [Project] = []
    private(set) var scanning = false
    private(set) var total = 0
    private(set) var read = 0
    private var cancel: CancelToken?

    func scan(_ preferences: Preferences) {
        cancel?.cancel()
        let token = CancelToken()
        cancel = token
        (scanning, total, read) = (true, 0, 0)

        let relay = ProjectRelay()
        DispatchQueue.global(qos: .userInitiated).async {
            scanProjects(preferences: preferences, cancel: token, listener: relay)
            relay.finish()
        }
        Task {
            for await event in relay.events where cancel === token {
                apply(event)
            }
            if cancel === token { scanning = false }
        }
    }

    func apply(_ event: ProjectEvent) {
        switch event {
        case let .found(paths):
            total = paths.count
            let current = Set(paths)
            all.removeAll { !current.contains($0.path) }
        case let .read(summary):
            read += 1
            update(summary.path) { ($0.summary, $0.error) = (summary, nil) }
        case let .failed(path, message):
            read += 1
            update(path) { ($0.summary, $0.error) = (nil, message) }
        case let .measured(path, bytes, languages):
            update(path) { ($0.bytes, $0.languages) = (bytes, languages) }
        }
    }

    private func update(_ path: String, _ change: (inout Project) -> Void) {
        if let index = all.firstIndex(where: { $0.path == path }) {
            change(&all[index])
        } else {
            var project = Project(path: path)
            change(&project)
            all.append(project)
        }
    }
}

@MainActor @Observable
final class StatusModel {
    static let history = 60

    private(set) var machine: Machine?
    private(set) var now: Snapshot?
    /// CPU use, oldest first, at most `history` samples.
    private(set) var cpu: [Double] = []
    private(set) var error: String?
    /// The page shows every change; the menu bar can take it slower.
    var onScreen = false { didSet { restart(oldValue != onScreen) } }
    var inMenuBar = false { didSet { restart(oldValue != inMenuBar) } }
    private var sampling: Task<Void, Never>?
    private var monitor: SystemMonitor?

    private func restart(_ changed: Bool) {
        guard changed else { return }
        sampling?.cancel()
        guard onScreen || inMenuBar else { return }
        if onScreen { cpu = [] }
        let interval: Duration = onScreen ? .seconds(2) : .seconds(5)
        sampling = Task {
            do {
                if monitor == nil {
                    let new = try await offMain { try SystemMonitor() }
                    (monitor, machine) = (new, new.machine())
                    // The first figures need two readings a moment apart.
                    try await Task.sleep(for: .milliseconds(400))
                }
                while let monitor, !Task.isCancelled {
                    let snapshot = try await offMain { monitor.sample() }
                    if Task.isCancelled { return }
                    now = snapshot
                    cpu = (cpu + [Double(snapshot.cpu)]).suffix(Self.history)
                    try await Task.sleep(for: interval)
                }
            } catch is CancellationError {
            } catch {
                self.error = error.message
            }
        }
    }
}
