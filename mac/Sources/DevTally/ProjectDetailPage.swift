import Charts
import Engine
import SwiftUI

struct ProjectDetailPage: View {
    let path: String
    @Environment(AppModel.self) private var app
    @State private var days: UInt32? = 90
    @State private var detail: ProjectDetail?
    @State private var error: String?
    @State private var loading = true

    /// Everything the figures depend on; a change starts the analysis again.
    private struct Request: Equatable {
        let days: UInt32?
        let preferences: Preferences
    }

    var body: some View {
        ScrollView {
            if let detail {
                Report(detail: detail)
                    .padding(20)
                    .opacity(loading ? 0.5 : 1)
            }
        }
        .overlay {
            if let error {
                ContentUnavailableView("無法分析", systemImage: "exclamationmark.triangle", description: Text(error))
            } else if detail == nil {
                ProgressView("正在分析提交記錄…")
            }
        }
        .navigationTitle(URL(filePath: path).lastPathComponent)
        .navigationSubtitle(shortPath(path))
        .toolbar {
            ToolbarItem {
                Picker("期間", selection: $days) {
                    Text("30 天").tag(UInt32?.some(30))
                    Text("90 天").tag(UInt32?.some(90))
                    Text("1 年").tag(UInt32?.some(365))
                    Text("全部").tag(UInt32?.none)
                }
                .pickerStyle(.segmented)
            }
            ToolbarItem {
                Button("在 Finder 開啟", systemImage: "folder") { NSWorkspace.shared.open(URL(filePath: path)) }
                    .help("在 Finder 開啟")
            }
        }
        .task(id: Request(days: days, preferences: app.preferences)) {
            loading = true
            let (path, days, preferences) = (path, days, app.preferences)
            do {
                let new = try await offMain { try projectDetail(path: path, preferences: preferences, days: days) }
                if Task.isCancelled { return }
                (detail, error) = (new, nil)
            } catch {
                if Task.isCancelled { return }
                (detail, self.error) = (nil, error.message)
            }
            loading = false
        }
    }
}

private struct Report: View {
    let detail: ProjectDetail

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12)], spacing: 12) {
                Figure("我的投入時間（估計）", workTime(detail.myMinutes))
                Figure("我的提交", detail.myCommits.grouped, note: "全部 \(detail.commits.grouped)")
                Figure("我新增的行數", detail.myAdded.grouped)
                Figure("我刪除的行數", detail.myDeleted.grouped)
            }
            if detail.commits > 0 && detail.myCommits == 0 {
                Label("這段期間沒有認出你的提交。如果你用過其他信箱，請在「貢獻者」按「這是我」。", systemImage: "info.circle")
                    .foregroundStyle(.secondary)
            }
            if detail.commits == 0 {
                ContentUnavailableView("這段期間沒有提交", systemImage: "calendar")
            } else {
                ActivityChart(weeks: detail.weeks)
            }
            HStack(alignment: .top, spacing: 16) {
                Card("程式語言") { LanguageShare(languages: detail.languages) }
                Card("貢獻者") { People(people: detail.people) }
            }
            if !detail.files.isEmpty { Files(detail: detail) }
        }
    }
}

struct Figure: View {
    let title: String
    let value: String
    var note: String?

    init(_ title: String, _ value: String, note: String? = nil) {
        (self.title, self.value, self.note) = (title, value, note)
    }

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.callout).foregroundStyle(.secondary)
                Text(value).font(.title2.weight(.semibold))
                Text(note ?? " ").font(.caption).foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
        .accessibilityElement(children: .combine)
    }
}

/// A titled box that fills the width it is given.
struct Card<Content: View, Accessory: View>: View {
    let title: String
    @ViewBuilder let content: Content
    @ViewBuilder let accessory: Accessory

    init(
        _ title: String,
        @ViewBuilder content: () -> Content,
        @ViewBuilder accessory: () -> Accessory = { EmptyView() }
    ) {
        (self.title, self.content, self.accessory) = (title, content(), accessory())
    }

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .firstTextBaseline) {
                    Text(title).font(.headline)
                    Spacer()
                    accessory.font(.callout).foregroundStyle(.secondary)
                }
                content
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(8)
        }
    }
}

private struct ActivityChart: View {
    let weeks: [Week]
    @State private var hovered: Date?

    var body: some View {
        let (unit, all) = periods(of: weeks)
        let withOthers = all.contains { $0.others > 0 }
        Card(unit == .month ? "每月提交數" : unit == .year ? "每年提交數" : "每週提交數") {
            Chart {
                ForEach(all) { period in
                    BarMark(x: .value("期間", period.start, unit: unit), y: .value("提交", period.mine))
                        .foregroundStyle(by: .value("作者", "我"))
                    if period.others > 0 {
                        BarMark(x: .value("期間", period.start, unit: unit), y: .value("提交", period.others))
                            .foregroundStyle(by: .value("作者", "其他人"))
                    }
                }
                if let hovered, let period = all.last(where: { $0.start <= hovered }) {
                    RuleMark(x: .value("期間", period.start, unit: unit))
                        .foregroundStyle(.secondary.opacity(0.4))
                        .annotation(position: .top, overflowResolution: .init(x: .fit(to: .chart), y: .disabled)) {
                            tip(period, unit: unit, withOthers: withOthers)
                        }
                }
            }
            .chartForegroundStyleScale(["我": Color.accentColor, "其他人": Color.gray.opacity(0.55)])
            .chartLegend(withOthers ? .visible : .hidden)
            .chartXSelection(value: $hovered)
            .frame(height: 190)
        }
    }

    private func tip(_ period: Period, unit: Calendar.Component, withOthers: Bool) -> some View {
        let format: Date.FormatStyle = switch unit {
        case .month: .dateTime.year().month().locale(.app)
        case .year: .dateTime.year().locale(.app)
        default: .dateTime.year().month().day().locale(.app)
        }
        return VStack(alignment: .leading) {
            Text(period.start.formatted(format) + (unit == .weekOfYear ? " 起一週" : "")).fontWeight(.semibold)
            Text("我 \(period.mine.grouped)" + (withOthers ? "　其他人 \(period.others.grouped)" : ""))
        }
        .font(.caption)
        .padding(6)
        .background(.regularMaterial, in: .rect(cornerRadius: 8))
    }
}

struct LanguageShare: View {
    let languages: [Language]
    private static let colors: [Color] = [.blue, .orange, .teal, .yellow, .pink, .gray]

    var body: some View {
        let top = topLanguages(languages)
        let total = Double(top.reduce(0) { $0 + $1.code })
        if top.isEmpty {
            Text("沒有可辨識的程式碼。").foregroundStyle(.secondary)
        } else {
            Chart(top, id: \.name) { language in
                BarMark(x: .value("行數", language.code), y: .value("全部", ""), height: 10)
                    .foregroundStyle(by: .value("語言", language.name))
            }
            .chartForegroundStyleScale(domain: top.map(\.name), range: color(top))
            .chartLegend(.hidden)
            .chartXAxis(.hidden)
            .chartYAxis(.hidden)
            .chartXScale(domain: 0 ... total)
            .chartPlotStyle { $0.clipShape(.capsule) }
            .frame(height: 10)
            .accessibilityHidden(true)
            VStack(spacing: 6) {
                ForEach(Array(zip(top, color(top))), id: \.0.name) { language, color in
                    HStack {
                        Circle().fill(color).frame(width: 9, height: 9)
                        Text(language.name)
                        Spacer()
                        Text((Double(language.code) / total).formatted(.percent.precision(.fractionLength(1))))
                        Text("\(language.code.grouped) 行").foregroundStyle(.secondary)
                    }
                }
            }
            .monospacedDigit()
        }
    }

    /// 其他 is always gray, however many come before it.
    private func color(_ top: [Language]) -> [Color] {
        top.enumerated().map { $1.name == "其他" ? .gray : Self.colors[$0] }
    }
}

private struct People: View {
    let people: [Person]
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(spacing: 6) {
            if people.isEmpty { Text("沒有資料。").foregroundStyle(.secondary) }
            ForEach(people.prefix(8), id: \.email) { person in
                HStack {
                    Text(person.name).lineLimit(1).help(person.email)
                    if person.me {
                        Text("我")
                            .font(.caption)
                            .padding(.horizontal, 6)
                            .background(.quaternary, in: .capsule)
                    }
                    Spacer()
                    if !person.me && person.email.contains("@") {
                        Button("這是我") { app.addEmail(person.email) }
                            .buttonStyle(.link)
                            .accessibilityLabel("\(person.name) 是我")
                    }
                    Text(person.commits.grouped).monospacedDigit()
                }
            }
            if people.count > 8 {
                Text("還有 \(people.count - 8) 位").font(.caption).foregroundStyle(.secondary)
            }
        }
    }
}

private struct Files: View {
    let detail: ProjectDetail
    @State private var all = false

    var body: some View {
        let shown = all ? detail.files[...] : detail.files.prefix(15)
        Card("變動最多的檔案") {
            Grid(alignment: .trailing, horizontalSpacing: 16, verticalSpacing: 6) {
                GridRow {
                    Text("檔案").gridColumnAlignment(.leading)
                    Text("提交")
                    Text("新增")
                    Text("刪除")
                }
                .font(.caption)
                .foregroundStyle(.secondary)
                ForEach(shown, id: \.path) { file in
                    Divider()
                    GridRow {
                        Text(file.path + (file.exists ? "" : "（已刪除）"))
                            .foregroundStyle(file.exists ? .primary : .secondary)
                            .lineLimit(1)
                            .truncationMode(.middle)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .help(file.path)
                        Text(file.commits.grouped)
                        Text("+\(file.added.grouped)")
                        Text("−\(file.deleted.grouped)")
                    }
                }
            }
            .monospacedDigit()
            if shown.count < detail.files.count {
                Button("顯示其餘 \(detail.files.count - shown.count) 個") { all = true }
                    .buttonStyle(.link)
            }
        } accessory: {
            Text("不含鎖定檔與二進位檔" + (detail.diffedOnly.map { "；提交太多，只計算最近 \($0.grouped) 次" } ?? ""))
        }
    }
}
