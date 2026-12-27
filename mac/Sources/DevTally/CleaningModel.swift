import Engine
import Observation
import Foundation

extension CleanItem: @retroactive Identifiable {
    public var id: String { path }
}

private final class CleanRelay: CleanListener, @unchecked Sendable {
    let items: AsyncStream<CleanItem>
    private let feed: AsyncStream<CleanItem>.Continuation

    init() { (items, feed) = AsyncStream.makeStream() }
    func onItem(item: CleanItem) { feed.yield(item) }
    func finish() { feed.finish() }
}

@MainActor @Observable
final class CleaningModel {
    struct Outcome {
        var trashed = 0
        var trashedBytes: UInt64 = 0
        var deleted = 0
        var deletedBytes: UInt64 = 0
        var failed: [(title: String, reason: String)] = []
    }

    /// Largest first.
    private(set) var items: [CleanItem] = []
    var picked: Set<String> = []
    private(set) var scanning = false
    private(set) var scanned = false
    /// How many of the picked items are done, while removing.
    private(set) var progress: (done: Int, total: Int)?
    var outcome: Outcome?
    private var cancel: CancelToken?

    var busy: Bool { scanning || progress != nil }
    var pickedItems: [CleanItem] { items.filter { picked.contains($0.path) } }

    func scan(_ preferences: Preferences) {
        cancel?.cancel()
        let token = CancelToken()
        cancel = token
        (items, picked, scanning) = ([], [], true)

        let relay = CleanRelay()
        DispatchQueue.global(qos: .userInitiated).async {
            // It fails only without a home folder, and then there is nothing to list either.
            try? scanCleanable(preferences: preferences, cancel: token, listener: relay)
            relay.finish()
        }
        Task {
            for await item in relay.items where cancel === token {
                let index = items.firstIndex { ($0.bytes, item.path) < (item.bytes, $0.path) } ?? items.endIndex
                items.insert(item, at: index)
            }
            if cancel === token { (scanning, scanned) = (false, true) }
        }
    }

    func pickSuggested() {
        picked.formUnion(items.filter(\.suggested).map(\.path))
    }

    func pick(_ items: [CleanItem], _ on: Bool) {
        let paths = items.filter { $0.blocked == nil }.map(\.path)
        if on { picked.formUnion(paths) } else { picked.subtract(paths) }
    }

    /// The engine checks every item again before touching it.
    func removePicked(_ app: AppModel) {
        let targets = pickedItems
        let preferences = app.preferences
        progress = (0, targets.count)
        Task {
            var outcome = Outcome()
            for (done, item) in targets.enumerated() {
                progress = (done, targets.count)
                do {
                    try await offMain { try cleanItem(target: item.target, preferences: preferences) }
                    if item.permanent {
                        outcome.deleted += 1
                        outcome.deletedBytes += item.bytes
                    } else {
                        outcome.trashed += 1
                        outcome.trashedBytes += item.bytes
                    }
                    items.removeAll { $0.path == item.path }
                    picked.remove(item.path)
                } catch {
                    outcome.failed.append((item.title, error.message))
                }
            }
            self.outcome = outcome
            progress = nil
            // Project sizes are out of date now.
            app.projects.scan(preferences)
        }
    }
}
