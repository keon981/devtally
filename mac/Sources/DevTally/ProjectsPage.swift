import Engine
import SwiftUI

struct ProjectsPage: View {
    @Environment(AppModel.self) private var app
    @State private var open: [String] = []
    @State private var selection: String?
    @State private var search = ""
    @State private var onlyMine = false
    @State private var order = [KeyPathComparator(\Project.lastCommit, order: .reverse)]

    private var rows: [Project] {
        app.projects.all
            .filter { search.isEmpty || $0.path.localizedCaseInsensitiveContains(search) }
            .filter { !onlyMine || $0.myCommits > 0 }
            .sorted(using: order + [KeyPathComparator(\.sortName)])
    }

    var body: some View {
        NavigationStack(path: $open) {
            Group {
                if app.preferences.roots.isEmpty {
                    Welcome()
                } else if rows.isEmpty && !app.projects.scanning {
                    empty
                } else {
                    table
                }
            }
            .navigationTitle("專案")
            .navigationSubtitle(subtitle)
            .navigationDestination(for: String.self) { ProjectDetailPage(path: $0) }
            .searchable(text: $search, prompt: "搜尋專案")
            .toolbar {
                ToolbarItemGroup {
                    Toggle("只看我有提交的", systemImage: "person", isOn: $onlyMine)
                        .help("只看我有提交的專案")
                    Button("重新掃描", systemImage: "arrow.clockwise") { app.projects.scan(app.preferences) }
                        .disabled(app.projects.scanning)
                        .help("重新掃描")
                }
            }
        }
    }

    private var subtitle: String {
        let model = app.projects
        if app.preferences.roots.isEmpty { return "" }
        if model.scanning && model.read < max(model.total, 1) {
            return "正在讀取 \(model.read) / \(model.total) 個專案…"
        }
        let minutes = rows.reduce(0) { $0 + $1.myMinutes }
        let size = rows.allSatisfy { $0.bytes != nil }
            ? "共 " + rows.reduce(0) { $0 + $1.size }.asBytes : "正在計算大小…"
        return "\(rows.count) 個專案 · 我投入約 \(workTime(minutes)) · \(size)"
    }

    private var table: some View {
        Table(rows, selection: $selection, sortOrder: $order) {
            TableColumn("名稱", value: \.sortName) { NameCell(project: $0, open: $open) }
                .width(min: 200, ideal: 340)
            TableColumn("最後提交", value: \.lastCommit) { project in
                if let date = project.summary?.lastCommit {
                    VStack(alignment: .leading) {
                        Text(date.ago())
                        Text(activity(date)).font(.caption).foregroundStyle(.secondary)
                    }
                    .help(date.formatted(.dateTime.locale(.app)))
                } else if project.summary != nil {
                    Text("尚無提交").foregroundStyle(.secondary)
                }
            }
            .width(min: 80, ideal: 100)
            TableColumn("我的提交", value: \.myCommits) { project in
                if let summary = project.summary {
                    let all = Text("/ \(summary.commits.grouped)").foregroundStyle(.secondary)
                    Text("\(summary.myCommits.grouped) \(all)")
                }
            }
            .width(min: 80, ideal: 100)
            .alignment(.trailing)
            TableColumn("估計投入", value: \.myMinutes) { Text(workTime($0.myMinutes)) }
                .width(min: 70, ideal: 90)
                .alignment(.trailing)
            TableColumn("大小", value: \.size) { Text($0.bytes?.asBytes ?? "…") }
                .width(min: 70, ideal: 90)
                .alignment(.trailing)
        }
        .monospacedDigit()
        .onWindowBackground()
        .contextMenu(forSelectionType: String.self) { paths in
            if let path = paths.first {
                Button("顯示細節") { show(path) }
                Button("在 Finder 開啟") { NSWorkspace.shared.open(URL(filePath: path)) }
                Button("拷貝路徑") {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(path, forType: .string)
                }
            }
        } primaryAction: { paths in
            if let path = paths.first { show(path) }
        }
    }

    private func show(_ path: String) {
        if app.projects.all.first(where: { $0.path == path })?.summary != nil { open = [path] }
    }

    @ViewBuilder private var empty: some View {
        if app.projects.all.isEmpty {
            ContentUnavailableView {
                Label("沒有找到 Git 專案", systemImage: "folder.badge.questionmark")
            } description: {
                Text("請確認設定裡的專案資料夾。")
            } actions: {
                SettingsLink { Text("打開設定…") }
            }
        } else if search.isEmpty {
            ContentUnavailableView("沒有符合條件的專案", systemImage: "line.3.horizontal.decrease")
        } else {
            ContentUnavailableView.search(text: search)
        }
    }
}

private struct NameCell: View {
    let project: Project
    @Binding var open: [String]

    var body: some View {
        VStack(alignment: .leading) {
            if project.summary != nil {
                Button(project.name) { open = [project.path] }
                    .buttonStyle(.plain)
                    .fontWeight(.semibold)
            } else {
                Text(project.name).fontWeight(.semibold)
            }
            Group {
                if let error = project.error {
                    Label("無法讀取：\(error)", systemImage: "exclamationmark.triangle")
                } else {
                    Text(place)
                }
            }
            .font(.caption)
            .foregroundStyle(.secondary)
            .lineLimit(1)
            .truncationMode(.middle)
        }
        .help(project.error ?? project.path)
        .padding(.vertical, 2)
    }

    private var place: String {
        [shortPath(project.path), project.summary?.branch ?? "未在分支上", project.languages.first?.name]
            .compactMap(\.self).joined(separator: " · ")
    }
}

private struct Welcome: View {
    @Environment(AppModel.self) private var app
    @State private var choosing = false
    private let suggestions = suggestedRoots()

    var body: some View {
        ContentUnavailableView {
            Label("你的專案放在哪裡？", systemImage: "folder")
        } description: {
            Text("DevTally 會在這些資料夾裡尋找 Git 專案。掃描只讀取檔案，不會修改或上傳任何資料。")
        } actions: {
            HStack {
                ForEach(suggestions, id: \.self) { path in
                    Button(shortPath(path)) { app.addRoot(URL(filePath: path)) }
                }
                Button("選擇資料夾…") { choosing = true }
                    .buttonStyle(.glassProminent)
            }
        }
        .folderPicker(isPresented: $choosing)
    }
}

extension View {
    /// Asks for project folders and adds them to the settings.
    func folderPicker(isPresented: Binding<Bool>) -> some View {
        modifier(FolderPicker(isPresented: isPresented))
    }
}

private struct FolderPicker: ViewModifier {
    @Environment(AppModel.self) private var app
    @Binding var isPresented: Bool

    func body(content: Content) -> some View {
        content.fileImporter(
            isPresented: $isPresented, allowedContentTypes: [.folder], allowsMultipleSelection: true
        ) { result in
            switch result {
            case let .success(urls): urls.forEach(app.addRoot)
            case let .failure(error): app.notice = error.message
            }
        }
    }
}
