import Engine
import SwiftUI

/// Commits per day laid out like GitHub's: a column per week, Sunday at the top, today at the end.
struct ActivityGrid {
    let start: Date
    let weeks: Int
    /// How many days, counted from `start`, are over or under way.
    let length: Int
    private let days: [Int: Day]
    private let calendar: Calendar

    /// Covers all of `days`, and at least `minimumWeeks`.
    init(_ days: [Day], minimumWeeks: Int = 53, today: Date = .now, calendar: Calendar = .current) {
        var calendar = calendar
        calendar.firstWeekday = 1
        func week(_ date: Date) -> Date { calendar.dateInterval(of: .weekOfYear, for: date)?.start ?? date }
        func count(_ from: Date, _ to: Date) -> Int { calendar.dateComponents([.day], from: from, to: to).day ?? 0 }

        // A commit dated in the future (a wrong clock) still gets its place.
        let end = calendar.startOfDay(for: max(today, days.last?.date ?? today))
        let least = calendar.date(byAdding: .day, value: -7 * (minimumWeeks - 1), to: week(end)) ?? end
        let start = min(least, week(days.first?.date ?? end))
        self.start = start
        self.calendar = calendar
        length = count(start, end) + 1
        weeks = (length + 6) / 7
        self.days = Dictionary(
            days.map { (count(start, calendar.startOfDay(for: $0.date)), $0) }, uniquingKeysWith: { $1 })
    }

    subscript(index: Int) -> (mine: UInt64, others: UInt64) {
        days[index].map { ($0.mine, $0.others) } ?? (0, 0)
    }

    func date(_ index: Int) -> Date {
        calendar.date(byAdding: .day, value: index, to: start) ?? start
    }

    /// Where each month's name goes: the first column that starts in it. January names the year.
    var months: [(week: Int, name: String)] {
        var found: [(week: Int, name: String)] = []
        var previous: Int?
        for week in 0 ..< weeks {
            let parts = calendar.dateComponents([.year, .month], from: date(week * 7))
            guard let year = parts.year, let month = parts.month, month != previous else { continue }
            previous = month
            // The first column is often the tail of a month, too close to the next name.
            if let last = found.last, week - last.week < 3 { found.removeLast() }
            found.append((week, month == 1 ? "\(year)年" : "\(month)月"))
        }
        return found
    }

    /// The count that gets the strongest colour. One unusual day should not make all others pale,
    /// and a project with a commit a day should not look like a frantic one.
    func top(_ value: (Int) -> UInt64) -> UInt64 {
        let counts = days.keys.map(value).filter { $0 > 0 }.sorted()
        return max(4, counts.isEmpty ? 0 : counts[(counts.count - 1) * 95 / 100])
    }

    /// 0 for nothing, then 1 to 4.
    static func level(_ count: UInt64, top: UInt64) -> Int {
        count == 0 ? 0 : min(4, Int((4 * count + top - 1) / top))
    }
}

struct ActivityCalendar: View {
    let days: [Day]
    @Environment(\.colorScheme) private var scheme
    @State private var everyone = false
    @State private var hovered: Int?
    @State private var width: CGFloat = 0
    @State private var position = ScrollPosition(edge: .trailing)

    private static let cell: CGFloat = 11
    private static let step: CGFloat = 14
    private static let header: CGFloat = 18

    /// GitHub's greens, light and dark.
    private var greens: [Color] {
        let codes: [UInt32] = scheme == .dark
            ? [0x0E4429, 0x006D32, 0x26A641, 0x39D353] : [0x9BE9A8, 0x40C463, 0x30A14E, 0x216E39]
        return [Color.primary.opacity(0.07)] + codes.map {
            Color(red: Double($0 >> 16) / 255, green: Double($0 >> 8 & 255) / 255, blue: Double($0 & 255) / 255)
        }
    }

    var body: some View {
        // Wide windows show more than a year instead of leaving a gap.
        let grid = ActivityGrid(days, minimumWeeks: max(53, Int(width / Self.step)))
        let withOthers = days.contains { $0.others > 0 }
        Card("提交活動") {
            HStack(alignment: .top, spacing: 6) {
                weekdays
                ScrollView(.horizontal) { squares(grid) }
                    .defaultScrollAnchor(.trailing)
                    .scrollPosition($position)
                    .onGeometryChange(for: CGFloat.self) { $0.size.width } action: {
                        width = $0
                        // The width settles only after the first layout, which would leave today out of sight.
                        position.scrollTo(edge: .trailing)
                    }
            }
            HStack {
                if withOthers {
                    Picker("計算對象", selection: $everyone) {
                        Text("我的").tag(false)
                        Text("所有人").tag(true)
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    .fixedSize()
                }
                Spacer()
                legend
            }
        } accessory: {
            Text(hovered.map { summary(grid, $0, withOthers) } ?? pastYear)
                .monospacedDigit()
        }
    }

    private var weekdays: some View {
        VStack(spacing: 0) {
            ForEach(Array("日一二三四五六".enumerated()), id: \.offset) { row, name in
                Text(row % 2 == 1 ? String(name) : "")
                    .font(.system(size: 9))
                    .foregroundStyle(.secondary)
                    .frame(height: Self.step)
            }
        }
        .padding(.top, Self.header - (Self.step - Self.cell) / 2)
        .accessibilityHidden(true)
    }

    private func squares(_ grid: ActivityGrid) -> some View {
        let top = grid.top { count(grid[$0]) }
        let colors = greens
        return Canvas { context, _ in
            for month in grid.months {
                context.draw(
                    Text(month.name).font(.system(size: 10)).foregroundStyle(.secondary),
                    at: CGPoint(x: CGFloat(month.week) * Self.step, y: 0), anchor: .topLeading)
            }
            for index in 0 ..< grid.length {
                let square = Path(roundedRect: Self.frame(index), cornerRadius: 2.5)
                context.fill(square, with: .color(colors[ActivityGrid.level(count(grid[index]), top: top)]))
                if index == hovered { context.stroke(square, with: .color(.primary), lineWidth: 1) }
            }
        }
        .frame(width: CGFloat(grid.weeks) * Self.step, height: Self.header + 7 * Self.step)
        .onContinuousHover { phase in
            guard case let .active(point) = phase, point.x >= 0, point.y >= Self.header else {
                hovered = nil
                return
            }
            let (week, row) = (Int(point.x / Self.step), Int((point.y - Self.header) / Self.step))
            let index = week * 7 + row
            hovered = row < 7 && index < grid.length ? index : nil
        }
        .accessibilityLabel("提交活動方格圖，\(pastYear)")
    }

    private static func frame(_ index: Int) -> CGRect {
        CGRect(x: CGFloat(index / 7) * step, y: header + CGFloat(index % 7) * step, width: cell, height: cell)
    }

    private var legend: some View {
        HStack(spacing: 3) {
            Text("少")
            ForEach(Array(greens.enumerated()), id: \.offset) { _, color in
                RoundedRectangle(cornerRadius: 2.5).fill(color).frame(width: Self.cell, height: Self.cell)
            }
            Text("多")
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .accessibilityHidden(true)
    }

    private func count(_ day: (mine: UInt64, others: UInt64)) -> UInt64 {
        everyone ? day.mine + day.others : day.mine
    }

    private var pastYear: String {
        let since = Calendar.current.date(byAdding: .year, value: -1, to: .now) ?? .distantPast
        let total = days.filter { $0.date > since }.reduce(0) { $0 + count(($1.mine, $1.others)) }
        return "過去一年 \(total.grouped) 次提交"
    }

    private func summary(_ grid: ActivityGrid, _ index: Int, _ withOthers: Bool) -> String {
        let day = grid[index]
        let date = grid.date(index).formatted(.dateTime.year().month().day().weekday().locale(.app))
        return "\(date)：我 \(day.mine.grouped) 次" + (withOthers ? "，其他人 \(day.others.grouped) 次" : "")
    }
}
