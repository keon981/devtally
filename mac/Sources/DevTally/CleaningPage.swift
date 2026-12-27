import Engine
import SwiftUI

struct CleaningPage: View {
    @Environment(AppModel.self) private var app
    @State private var confirming = false

    private static let groups: [(group: CleanGroup, title: String, note: String)] = [
        (.projects, "專案", "相依套件與建置產物，需要時可以重新產生。"),
        (.xcode, "Xcode", "建置資料、裝置支援、封存與模擬器。"),
        (.sdks, "SDK 舊版本", "由 nvm 和 rustup 安裝的版本。使用中的版本不能選。"),
        (.caches, "套件與建置快取", "各種工具的下載與建置快取。"),
    ]

    var body: some View {
        let model = app.cleaning
        List {
            if let outcome = model.outcome {
                OutcomeRow(outcome: outcome) { model.outcome = nil }
            }
            ForEach(Self.groups, id: \.title) { group in
                let items = model.items.filter { $0.group == group.group }
                if !items.isEmpty {
                    GroupSection(title: group.title, note: group.note, items: items)
                }
            }
        }
        .listStyle(.inset)
        .modifier(EdgeTrial())
        .overlay {
            if model.scanned && !model.scanning && model.items.isEmpty && model.outcome == nil {
                ContentUnavailableView("沒有找到可以清理的東西", systemImage: "sparkles")
            }
        }
        .navigationTitle("清理")
        .navigationSubtitle(subtitle)
        .toolbar {
            ToolbarItem {
                Button("選取建議項目") { model.pickSuggested() }
                    .disabled(model.busy || !model.items.contains { $0.suggested })
                    .help("30 天以上沒有變動、而且可以重新產生的項目，加上工具快取")
            }
            ToolbarSpacer(.fixed)
            ToolbarItem {
                Button("重新掃描", systemImage: "arrow.clockwise") { model.scan(app.preferences) }
                    .disabled(model.busy)
                    .help("重新掃描")
            }
        }
        .safeAreaInset(edge: .bottom) {
            if !model.picked.isEmpty { actionBar }
        }
        .task { if !model.scanned && !model.scanning { model.scan(app.preferences) } }
        .sheet(isPresented: $confirming) {
            Confirmation(items: model.pickedItems) { model.removePicked(app) }
        }
    }

    private var subtitle: String {
        let model = app.cleaning
        let bytes = model.items.filter { $0.blocked == nil }.reduce(0) { $0 + $1.bytes }.asBytes
        if let progress = model.progress { return "正在清理 \(progress.done + 1) / \(progress.total)…" }
        return model.scanning ? "正在掃描，已找到 \(bytes)…" : "可清理 \(bytes)。掃描不會刪除任何東西。"
    }

    private var actionBar: some View {
        let picked = app.cleaning.pickedItems
        return HStack {
            Text("已選 \(picked.count) 項").fontWeight(.semibold)
            Text(picked.reduce(0) { $0 + $1.bytes }.asBytes).foregroundStyle(.secondary)
            Spacer()
            Button("取消選取") { app.cleaning.picked = [] }
                .buttonStyle(.glass)
            Button("清理…") { confirming = true }
                .buttonStyle(.glassProminent)
        }
        .controlSize(.large)
        .disabled(app.cleaning.busy)
        .padding(.leading, 18)
        .padding([.vertical, .trailing], 8)
        .glassEffect(in: .capsule)
        .padding()
    }
}

private struct GroupSection: View {
    let title: String
    let note: String
    let items: [CleanItem]
    @Environment(AppModel.self) private var app
    @State private var expanded = false

    var body: some View {
        let open = items.filter { $0.blocked == nil }
        let shown = expanded ? items[...] : items.prefix(8)
        Section {
            ForEach(shown) { ItemRow(item: $0) }
            if shown.count < items.count {
                Button("顯示其餘 \(items.count - shown.count) 項") { expanded = true }
                    .buttonStyle(.link)
            }
        } header: {
            HStack(alignment: .firstTextBaseline) {
                Toggle(isOn: Binding {
                    !open.isEmpty && open.allSatisfy { app.cleaning.picked.contains($0.path) }
                } set: {
                    app.cleaning.pick(open, $0)
                }) {
                    VStack(alignment: .leading) {
                        Text(title).font(.headline).foregroundStyle(.primary)
                        Text(note).font(.caption).fontWeight(.regular).foregroundStyle(.secondary)
                    }
                }
                .toggleStyle(.checkbox)
                .disabled(open.isEmpty || app.cleaning.busy)
                Spacer()
                Text(open.reduce(0) { $0 + $1.bytes }.asBytes).monospacedDigit()
            }
            .padding(.vertical, 4)
        }
    }
}

private struct ItemRow: View {
    let item: CleanItem
    @Environment(AppModel.self) private var app

    var body: some View {
        HStack {
            Toggle(isOn: Binding {
                app.cleaning.picked.contains(item.path)
            } set: {
                app.cleaning.pick([item], $0)
            }) {
                VStack(alignment: .leading) {
                    Text(item.title).lineLimit(1)
                    Text(shortPath(item.path))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                }
            }
            .toggleStyle(.checkbox)
            .disabled(item.blocked != nil || app.cleaning.busy)
            Spacer()
            VStack(alignment: .trailing) {
                Text(item.bytes.asBytes).monospacedDigit()
                facts.font(.caption).foregroundStyle(.secondary)
            }
        }
        .help(item.path)
        .contextMenu {
            Button("在 Finder 顯示") {
                NSWorkspace.shared.activateFileViewerSelecting([URL(filePath: item.path)])
            }
        }
    }

    @ViewBuilder private var facts: some View {
        if let reason = item.blocked {
            Text("不可清理：\(reason)")
        } else {
            HStack(spacing: 4) {
                if item.cost == .lost { Image(systemName: "exclamationmark.triangle") }
                Text([item.cost.label, item.permanent ? "直接刪除" : nil, idle].compactMap(\.self).joined(separator: " · "))
            }
        }
    }

    private var idle: String? {
        item.idleDays.map { $0 == 0 ? "今天有變動" : "\($0) 天未變動" }
    }
}

extension CleanCost {
    var label: String {
        switch self {
        case .rebuild: "可重新建置"
        case .download: "需重新下載"
        case .lost: "無法重新產生"
        }
    }
}

private struct Confirmation: View {
    let items: [CleanItem]
    let confirm: () -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let trashed = items.filter { !$0.permanent }
        let permanent = items.filter(\.permanent)
        let lost = trashed.filter { $0.cost == .lost }
        VStack(alignment: .leading, spacing: 14) {
            Text("清理 \(items.count) 項？").font(.title3.bold())
            if !trashed.isEmpty {
                Text("\(trashed.count) 項（\(size(trashed))）會移到垃圾桶，清空垃圾桶前都能拿回來。")
            }
            if !lost.isEmpty {
                warning("其中 \(lost.count) 項清空垃圾桶後無法重新產生：", lost)
            }
            if !permanent.isEmpty {
                warning("\(permanent.count) 項（\(size(permanent))）會由原工具直接刪除，不經過垃圾桶：", permanent)
            }
            HStack {
                Spacer()
                Button("取消", role: .cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button(permanent.isEmpty ? "移到垃圾桶" : "確定清理", role: .destructive) {
                    dismiss()
                    confirm()
                }
                .buttonStyle(.borderedProminent)
                .tint(permanent.isEmpty ? .accentColor : .red)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(20)
        .frame(width: 460)
    }

    private func size(_ items: [CleanItem]) -> String {
        items.reduce(0) { $0 + $1.bytes }.asBytes
    }

    private func warning(_ text: String, _ items: [CleanItem]) -> some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 4) {
                Label(text, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.red)
                ScrollView {
                    VStack(alignment: .leading, spacing: 2) {
                        ForEach(items) { Text($0.title) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 130)
            }
            .padding(4)
        }
    }
}

private struct OutcomeRow: View {
    let outcome: CleaningModel.Outcome
    let close: () -> Void

    var body: some View {
        HStack(alignment: .top) {
            Image(systemName: outcome.failed.isEmpty ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .foregroundStyle(outcome.failed.isEmpty ? .green : .orange)
            VStack(alignment: .leading, spacing: 4) {
                if outcome.trashed > 0 {
                    Text("已把 \(outcome.trashed) 項（\(outcome.trashedBytes.asBytes)）移到垃圾桶。清空垃圾桶後空間才會釋放。")
                }
                if outcome.deleted > 0 {
                    Text("已刪除 \(outcome.deleted) 項，釋放 \(outcome.deletedBytes.asBytes)。")
                }
                if !outcome.failed.isEmpty {
                    Text("\(outcome.failed.count) 項沒有清理：").fontWeight(.semibold)
                    ForEach(outcome.failed, id: \.title) { Text("\($0.title)：\($0.reason)") }
                }
            }
            Spacer()
            Button("關閉", systemImage: "xmark", action: close)
                .labelStyle(.iconOnly)
                .buttonStyle(.plain)
        }
        .padding(.vertical, 6)
    }
}

private struct EdgeTrial: ViewModifier {
    func body(content: Content) -> some View {
        switch UserDefaults.standard.string(forKey: "edge") {
        case "hard": content.scrollEdgeEffectStyle(.hard, for: .top)
        case "soft": content.scrollEdgeEffectStyle(.soft, for: .top)
        case "hidden": content.scrollEdgeEffectHidden(true, for: .top)
        default: content
        }
    }
}
