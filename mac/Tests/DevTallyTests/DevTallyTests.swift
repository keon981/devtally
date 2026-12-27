import Engine
import Foundation
import Testing

@testable import DevTally

private let monday = Calendar.current.date(from: DateComponents(year: 2015, month: 1, day: 5))!

private func weeks(_ count: Int) -> [Week] {
    (0 ..< count).map {
        Week(monday: Calendar.current.date(byAdding: .day, value: 7 * $0, to: monday)!, mine: 1, others: 2)
    }
}

@Test(arguments: [
    (53, Calendar.Component.weekOfYear), (60, .weekOfYear), (61, .month), (270, .year),
])
func longHistoriesAreGroupedWithoutLosingCommits(count: Int, unit: Calendar.Component) {
    let (chosen, all) = periods(of: weeks(count))
    #expect(chosen == unit)
    #expect(all.count <= 60)
    #expect(all.reduce(0) { $0 + $1.mine } == UInt64(count))
    #expect(all.reduce(0) { $0 + $1.others } == UInt64(2 * count))
}

@Test func numbersReadNaturally() {
    #expect(workTime(0) == "—")
    #expect(workTime(59) == "59 分鐘")
    #expect(workTime(90) == "1.5 小時")
    #expect(workTime(74_100) == "1,235 小時")
    #expect(uptime(300) == "5 分鐘")
    #expect(uptime(90_000) == "1 天 1 小時")
    #expect(1234.5.wholePercent == "1235%")
    #expect(UInt64(0).asBytes == "0 B")
    #expect(UInt64(1_500_000).asBytes == "1.5 MB")
    #expect((UInt64(16) << 30).asMemory == "16 GB")
    let now = Date.now
    #expect(now.addingTimeInterval(-30).ago(from: now) == "剛剛")
    #expect(now.addingTimeInterval(500).ago(from: now) == "剛剛")
    #expect(now.addingTimeInterval(-3 * 86_400).ago(from: now).contains("3"))
    #expect(activity(now.addingTimeInterval(-100 * 86_400), now: now) == "休眠")
}

@Test func smallLanguagesAreAddedUp() {
    let all = zip("abcdefg", [10, 70, 60, 50, 40, 30, 20]).map { Language(name: String($0), code: $1) }
    let top = topLanguages(all + [Language(name: "a", code: 90)])
    #expect(top.map(\.name) == ["a", "b", "c", "d", "e", "其他"])
    #expect(top.last?.code == 50)
    #expect(topLanguages([]).isEmpty)
}

@MainActor @Test func aNewScanReplacesWhatIsGoneAndKeepsWhatIsKnown() {
    let model = ProjectsModel()
    let summary = ProjectSummary(
        path: "/a", name: "a", branch: "main", lastCommit: .now, commits: 3, myCommits: 2, myMinutes: 60)
    model.apply(.found(paths: ["/a", "/b"]))
    model.apply(.read(summary: summary))
    model.apply(.failed(path: "/b", message: "broken"))
    model.apply(.measured(path: "/a", bytes: 5, languages: [Language(name: "Rust", code: 1)]))
    #expect(model.all.map(\.path) == ["/a", "/b"])
    #expect(model.all[1].error == "broken")

    model.apply(.found(paths: ["/a"]))
    model.apply(.read(summary: summary))
    #expect(model.all.map(\.path) == ["/a"])
    #expect(model.all[0].bytes == 5, "the size stays until it is measured again")
}

@Test func theEngineAnswers() throws {
    let preferences = addingRoot(
        preferences: Preferences(roots: [], emails: [], sessionGapMinutes: 120, menuBar: true, appearance: .system),
        path: "/x")
    #expect(preferences.roots == ["/x"])
    let error = #expect(throws: EngineError.self) {
        try projectDetail(path: "/nowhere", preferences: preferences, days: nil)
    }
    #expect(error?.message.contains("無法開啟 Git 倉庫") == true)
}
