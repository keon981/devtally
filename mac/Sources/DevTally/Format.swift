import Engine
import SwiftUI

extension Locale {
    /// The app is written in Traditional Chinese, whatever the system's language.
    static let app = Locale(identifier: "zh_Hant_TW")
}

extension UInt64 {
    var asBytes: String {
        // The system would write out "0 byte".
        self < 1000 ? "\(self) B" : Int64(clamping: self).formatted(.byteCount(style: .file).locale(.app))
    }
    /// Memory is counted in powers of two, as Activity Monitor does: a 16 GB Mac has 16 GB.
    var asMemory: String { Int64(clamping: self).formatted(.byteCount(style: .memory).locale(.app)) }
    var grouped: String { formatted(.number.locale(.app)) }
}

extension Double {
    /// For values that already run from 0 to 100.
    var wholePercent: String { "\(Int(rounded()))%" }
    var asSpeed: String { UInt64(max(0, self)).asBytes + "/秒" }
}

extension Date {
    func ago(from now: Date = .now) -> String {
        if now.timeIntervalSince(self) < 60 { return "剛剛" }
        return RelativeDateTimeFormatter.app.localizedString(for: self, relativeTo: now)
    }
}

extension RelativeDateTimeFormatter {
    static let app = {
        let formatter = RelativeDateTimeFormatter()
        formatter.locale = .app
        return formatter
    }()
}

/// Estimates do not deserve minute precision once they pass a few hours.
func workTime(_ minutes: Int64) -> String {
    switch minutes {
    case ..<1: "—"
    case ..<60: "\(minutes) 分鐘"
    case ..<600: (Double(minutes) / 60).formatted(.number.precision(.fractionLength(1)).locale(.app)) + " 小時"
    default: UInt64((minutes + 30) / 60).grouped + " 小時"
    }
}

func uptime(_ seconds: UInt64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60)
    return switch (days, hours) {
    case (0, 0): "\(minutes) 分鐘"
    case (0, _): "\(hours) 小時 \(minutes) 分"
    default: "\(days) 天 \(hours) 小時"
    }
}

/// How alive a project is, by the age of its last commit.
func activity(_ lastCommit: Date, now: Date = .now) -> String {
    switch now.timeIntervalSince(lastCommit) / 86_400 {
    case ..<14: "活躍"
    case ..<90: "趨緩"
    default: "休眠"
    }
}

/// Shortens the home folder to `~`.
func shortPath(_ path: String) -> String {
    (path as NSString).abbreviatingWithTildeInPath
}

/// Commits per week, month or year: whichever still gives columns wide enough to point at.
struct Period: Identifiable, Equatable {
    let start: Date
    var mine: UInt64
    var others: UInt64
    var id: Date { start }
}

func periods(of weeks: [Week], calendar: Calendar = .current) -> (unit: Calendar.Component, all: [Period]) {
    let most = 60
    var result: (unit: Calendar.Component, all: [Period]) = (.weekOfYear, [])
    for unit in [Calendar.Component.weekOfYear, .month, .year] {
        var all: [Period] = []
        for week in weeks {
            let start = unit == .weekOfYear
                ? week.monday : calendar.dateInterval(of: unit, for: week.monday)?.start ?? week.monday
            if all.last?.start == start {
                all[all.count - 1].mine += week.mine
                all[all.count - 1].others += week.others
            } else {
                all.append(Period(start: start, mine: week.mine, others: week.others))
            }
        }
        result = (unit, all)
        if all.count <= most { break }
    }
    return result
}

/// The largest few, with the rest added up as 其他.
func topLanguages(_ languages: [Language], _ count: Int = 5) -> [Language] {
    var totals: [String: UInt64] = [:]
    for language in languages { totals[language.name, default: 0] += language.code }
    let sorted = totals.map { Language(name: $0.key, code: $0.value) }
        .sorted { ($1.code, $0.name) < ($0.code, $1.name) }
    let rest = sorted.dropFirst(count).reduce(0) { $0 + $1.code }
    return sorted.prefix(count) + (rest > 0 ? [Language(name: "其他", code: rest)] : [])
}
