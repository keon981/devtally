import Charts
import Engine
import SwiftUI

struct StatusPage: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        let model = app.status
        ScrollView {
            if let now = model.now {
                // Glass shapes drawn together cost less than one by one.
                GlassEffectContainer(spacing: 0) {
                    VStack(spacing: 16) {
                        Processor(now: now, history: model.cpu)
                        LazyVGrid(
                            columns: [GridItem(.adaptive(minimum: 290), spacing: 16, alignment: .top)], spacing: 16
                        ) {
                            Memory(now: now)
                            Disk(now: now)
                            Network(now: now)
                            BatteryCard(battery: now.battery)
                            Addresses()
                            ProjectShare(diskTotal: now.diskTotal)
                        }
                    }
                }
                .padding(20)
                .labeledContentStyle(SpreadLabeledContentStyle())
            }
        }
        .overlay {
            if let error = model.error {
                ContentUnavailableView("無法讀取系統資訊", systemImage: "exclamationmark.triangle", description: Text(error))
            } else if model.now == nil {
                ProgressView("正在讀取…")
            }
        }
        .navigationTitle("系統狀態")
        .navigationSubtitle(subtitle)
        .onAppear { model.onScreen = true }
        .onDisappear { model.onScreen = false }
    }

    private var subtitle: String {
        guard let machine = app.status.machine else { return "" }
        let up = app.status.now?.uptimeSeconds.map { "已開機 \(uptime($0))" }
        return [machine.os, "\(machine.cpu)（\(machine.cores) 核心）", up].compactMap(\.self).joined(separator: " · ")
    }
}

private struct Processor: View {
    let now: Snapshot
    let history: [Double]
    @Environment(\.finish) private var finish
    @Environment(\.colorScheme) private var scheme

    private struct Sample: Identifiable {
        let id: Int
        let cpu: Double
    }

    var body: some View {
        let color = LineColor.on(finish, scheme)
        // Numbered so that the newest is always at 0, on the right.
        let samples = history.enumerated().map { Sample(id: $0 - history.count + 1, cpu: $1) }
        Card("處理器") {
            HStack(spacing: 20) {
                Text(Double(now.cpu).wholePercent)
                    .font(.system(size: 46, weight: .semibold))
                    .contentTransition(.numericText())
                    .frame(minWidth: 116, alignment: .leading)
                Chart(samples) { sample in
                    AreaMark(x: .value("時間", sample.id), y: .value("使用率", sample.cpu))
                        .foregroundStyle(color.opacity(0.15))
                    LineMark(x: .value("時間", sample.id), y: .value("使用率", sample.cpu))
                        .foregroundStyle(color)
                }
                .chartXScale(domain: (1 - StatusModel.history) ... 0)
                .chartYScale(domain: 0 ... 100)
                .chartXAxis(.hidden)
                .chartYAxis { AxisMarks(values: [0, 50, 100]) }
                .frame(height: 100)
                .accessibilityLabel("最近 2 分鐘的處理器使用率")
            }
            Text("各核心").font(.caption).foregroundStyle(.secondary)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 90), spacing: 12)], spacing: 8) {
                ForEach(Array(now.cores.enumerated()), id: \.offset) { index, use in
                    ProgressView(value: Double(min(max(use, 0), 100)), total: 100)
                        .help("核心 \(index + 1)：\(Double(use).wholePercent)")
                        .accessibilityLabel("核心 \(index + 1)")
                }
            }
        } accessory: {
            if let heat = now.cpuTemperature { Text("最高 \(Int(heat.rounded()))°C") }
        }
    }
}

/// Name on the left, value on the right: outside a form, the default puts them side by side.
private struct SpreadLabeledContentStyle: LabeledContentStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(alignment: .firstTextBaseline) {
            configuration.label.foregroundStyle(.secondary)
            Spacer()
            configuration.content.multilineTextAlignment(.trailing)
        }
    }
}

/// A share of something limited: coloured, and labelled, once it runs short.
private struct Meter: View {
    let used: UInt64
    let total: UInt64

    static func percent(_ used: UInt64, _ total: UInt64) -> Double {
        Double(used) * 100 / Double(max(total, 1))
    }

    static func color(_ percent: Double) -> Color {
        percent >= 95 ? .red : percent >= 85 ? .orange : .accentColor
    }

    var body: some View {
        let percent = Self.percent(used, total)
        ProgressView(value: min(percent, 100), total: 100).tint(Self.color(percent))
    }
}

private struct Shortage: View {
    let percent: Double
    let text: String

    var body: some View {
        if percent >= 85 {
            Label(text, systemImage: "exclamationmark.triangle.fill").foregroundStyle(Meter.color(percent))
        }
    }
}

private struct Memory: View {
    let now: Snapshot

    var body: some View {
        let percent = Meter.percent(now.memoryUsed, now.memoryTotal)
        Card("記憶體") {
            Text(percent.wholePercent).font(.title2.weight(.semibold))
            Meter(used: now.memoryUsed, total: now.memoryTotal)
            Text("已用 \(now.memoryUsed.asMemory) / \(now.memoryTotal.asMemory)"
                + (now.swapUsed > 0 ? " · 置換空間 \(now.swapUsed.asMemory)" : ""))
                .font(.caption).foregroundStyle(.secondary)
        } accessory: {
            Shortage(percent: percent, text: "偏高")
        }
    }
}

private struct Disk: View {
    let now: Snapshot

    var body: some View {
        let used = now.diskTotal - min(now.diskFree, now.diskTotal)
        let percent = Meter.percent(used, now.diskTotal)
        Card("磁碟") {
            Text("\(now.diskFree.asBytes) 可用").font(.title2.weight(.semibold))
            Meter(used: used, total: now.diskTotal)
            Text("已用 \(used.asBytes) / \(now.diskTotal.asBytes)（\(percent.wholePercent)）")
                .font(.caption).foregroundStyle(.secondary)
        } accessory: {
            Shortage(percent: percent, text: "空間不足")
        }
    }
}

private struct Network: View {
    let now: Snapshot

    var body: some View {
        Card("網路") {
            LabeledContent("下載", value: now.download.asSpeed)
            LabeledContent("上傳", value: now.upload.asSpeed)
            LabeledContent("開機後累計", value: "↓ \(now.downloaded.asBytes)　↑ \(now.uploaded.asBytes)")
        }
        .monospacedDigit()
    }
}

private struct BatteryCard: View {
    let battery: Battery?

    var body: some View {
        Card("電池") {
            if let battery {
                let state = battery.charging ? "，充電中" : battery.onBattery ? "，使用電池" : ""
                LabeledContent("電量", value: Double(battery.charge).wholePercent + state)
                LabeledContent("健康度", value: Double(battery.health).wholePercent)
                if let cycles = battery.cycles { LabeledContent("循環次數", value: "\(cycles)") }
            } else {
                Text("這台電腦沒有電池。").foregroundStyle(.secondary)
            }
        }
    }
}

private struct Addresses: View {
    @State private var local: [LocalAddress] = []
    @State private var proxy: String?
    @State private var looking = false
    @State private var answers: [(label: String, text: String)] = []

    var body: some View {
        Card("IP 位址") {
            ForEach(local, id: \.self) { LabeledContent("本機（\($0.interface)）", value: $0.address) }
            if local.isEmpty { LabeledContent("本機", value: "沒有連上網路") }
            LabeledContent("系統代理", value: proxy ?? "未使用")
            ForEach(answers, id: \.label) { LabeledContent($0.label, value: $0.text) }
            HStack {
                Text("查詢公開 IP 會連線到 api.ipify.org。").font(.caption).foregroundStyle(.secondary)
                Spacer()
                Button(looking ? "查詢中…" : "查詢公開 IP") { Task { await lookUp() } }
                    .disabled(looking)
            }
        }
        .textSelection(.enabled)
        .task {
            if let found = try? await offMain({ (localAddresses(), systemProxy()) }) { (local, proxy) = found }
        }
    }

    private func lookUp() async {
        looking = true
        var found = [await ask("公開 IP", through: nil)]
        if let proxy { found.append(await ask("經代理的公開 IP", through: proxy)) }
        (answers, looking) = (found, false)
    }

    private func ask(_ label: String, through proxy: String?) async -> (label: String, text: String) {
        do {
            return (label, try await offMain { try publicIp(proxy: proxy) })
        } catch {
            return (label, "⚠︎ \(error.message)")
        }
    }
}

/// How much of the disk the scanned projects take, and what they are written in.
private struct ProjectShare: View {
    let diskTotal: UInt64
    @Environment(AppModel.self) private var app

    var body: some View {
        let all = app.projects.all
        let measured = all.filter { $0.bytes != nil }
        let bytes = measured.reduce(0) { $0 + $1.size }
        let percent = Meter.percent(bytes, diskTotal)
        Card("專案佔用") {
            if all.isEmpty {
                Text("還沒有掃描到專案。").foregroundStyle(.secondary)
            } else {
                Text(bytes.asBytes).font(.title2.weight(.semibold))
                Text("佔磁碟 " + (percent < 0.1 ? "不到 0.1%" : String(format: "%.1f%%", percent)))
                    .font(.caption).foregroundStyle(.secondary)
                LanguageShare(languages: measured.flatMap(\.languages))
            }
        } accessory: {
            Text("\(measured.count) / \(all.count) 個專案")
        }
    }
}
