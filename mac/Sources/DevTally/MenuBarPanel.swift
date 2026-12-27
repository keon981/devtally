import Engine
import SwiftUI

/// What opens below the figure in the menu bar.
struct MenuBarPanel: View {
    @Environment(AppModel.self) private var app
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let now = app.status.now {
                let memory = Double(now.memoryUsed) * 100 / Double(max(now.memoryTotal, 1))
                let used = now.diskTotal - min(now.diskFree, now.diskTotal)
                row("處理器", Double(now.cpu), Double(now.cpu).wholePercent
                    + (now.cpuTemperature.map { "，\(Int($0.rounded()))°C" } ?? ""))
                row("記憶體", memory, memory.wholePercent)
                row("磁碟", Double(used) * 100 / Double(max(now.diskTotal, 1)), "\(now.diskFree.asBytes) 可用")
                HStack {
                    Label(now.download.asSpeed, systemImage: "arrow.down")
                    Spacer()
                    Label(now.upload.asSpeed, systemImage: "arrow.up")
                }
                .monospacedDigit()
            } else {
                ProgressView().frame(maxWidth: .infinity)
            }
            Divider()
            HStack {
                Button("開啟 DevTally") {
                    dismiss()
                    openWindow(id: "main")
                    NSApp.activate()
                }
                Spacer()
                Button("結束") { NSApp.terminate(nil) }
            }
        }
        .padding(16)
        .frame(width: 280)
    }

    private func row(_ title: String, _ percent: Double, _ value: String) -> some View {
        VStack(spacing: 4) {
            HStack {
                Text(title)
                Spacer()
                Text(value).foregroundStyle(.secondary).monospacedDigit()
            }
            ProgressView(value: min(max(percent, 0), 100), total: 100)
        }
    }
}
