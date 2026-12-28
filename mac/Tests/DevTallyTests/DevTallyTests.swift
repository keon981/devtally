import Engine
import Foundation
import Testing

@testable import DevTally

private func day(_ year: Int, _ month: Int, _ day: Int, mine: UInt64 = 1, others: UInt64 = 0) -> Day {
    Day(date: date(year, month, day), mine: mine, others: others)
}

private func date(_ year: Int, _ month: Int, _ day: Int) -> Date {
    Calendar.current.date(from: DateComponents(year: year, month: month, day: day))!
}

@Test func theCalendarPutsEveryDayInItsPlace() {
    // 27 December 2026 is a Sunday, so the last column holds only today.
    let today = date(2026, 12, 27).addingTimeInterval(15 * 3600)
    let grid = ActivityGrid([day(2026, 12, 21, mine: 3, others: 2), day(2026, 12, 27)], today: today)
    #expect(grid.weeks == 53)
    #expect(grid.length == 52 * 7 + 1)
    #expect(Calendar.current.component(.weekday, from: grid.start) == 1)
    // Monday of the column before the last.
    #expect(grid[51 * 7 + 1] == (3, 2))
    #expect(grid.date(51 * 7 + 1) == date(2026, 12, 21))
    #expect(grid[52 * 7] == (1, 0))
    #expect(grid[0] == (0, 0))
    #expect(grid.months.map(\.name).suffix(2) == ["11月", "12月"])
    #expect(grid.months.contains { $0.name == "2026年" })
}

@Test func oldAndWronglyDatedCommitsStayVisible() {
    let today = date(2026, 12, 27)
    let old = ActivityGrid([day(2020, 2, 29), day(2027, 1, 5)], today: today)
    #expect(old.weeks > 300)
    #expect((0 ..< old.length).filter { old[$0].mine > 0 }.map(old.date) == [date(2020, 2, 29), date(2027, 1, 5)])
    #expect(ActivityGrid([], minimumWeeks: 80, today: today).weeks == 80)
}

@Test func coloursFollowTheUsualDays() {
    #expect([0, 1, 2, 3, 4, 9].map { ActivityGrid.level($0, top: 4) } == [0, 1, 2, 3, 4, 4])
    #expect([1, 5, 6, 20].map { ActivityGrid.level($0, top: 20) } == [1, 1, 2, 4])
    let days = (1 ... 28).map { day(2026, 11, $0, mine: $0 == 28 ? 500 : 8) }
    let grid = ActivityGrid(days, today: date(2026, 12, 27))
    #expect(grid.top { grid[$0].mine } == 8, "one extreme day does not set the scale")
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
        preferences: Preferences(roots: [], emails: [], sessionGapMinutes: 120, menuBar: true, appearance: .system, finish: .system),
        path: "/x")
    #expect(preferences.roots == ["/x"])
    let error = #expect(throws: EngineError.self) {
        try projectDetail(path: "/nowhere", preferences: preferences, days: nil)
    }
    #expect(error?.message.contains("無法開啟 Git 倉庫") == true)
}
