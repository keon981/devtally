import Engine
import SwiftUI

@main
struct DevTallyApp: App {
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate
    @State private var app = AppModel.shared

    var body: some Scene {
        Window("DevTally", id: "main") {
            MainView()
                .windowFinish(app.preferences.finish)
                .environment(app)
                .environment(\.locale, .app)
        }
        .defaultSize(width: 1080, height: 720)
        .commands {
            CommandGroup(replacing: .newItem) {}
            CommandGroup(after: .toolbar) {
                Button("重新掃描專案") { app.projects.scan(app.preferences) }
                    .keyboardShortcut("r")
            }
        }

        Settings {
            PreferencesView()
                .environment(app)
                .environment(\.locale, .app)
        }

        MenuBarExtra(isInserted: $app.preferences.menuBar) {
            MenuBarPanel()
                .environment(app)
                .environment(\.locale, .app)
        } label: {
            Image(systemName: "chart.bar.fill")
            if let cpu = app.status.now?.cpu {
                Text(Double(cpu).wholePercent)
            }
        }
        .menuBarExtraStyle(.window)
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    /// With something in the menu bar the app keeps running; without it, a closed window is the end.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        !AppModel.shared.preferences.menuBar
    }
}

struct MainView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var app = app
        NavigationSplitView {
            List(selection: $app.page) {
                ForEach(Page.allCases) { page in
                    Label(page.title, systemImage: page.symbol)
                }
            }
            .navigationSplitViewColumnWidth(min: 160, ideal: 190, max: 260)
        } detail: {
            switch app.page {
            case .cleaning: CleaningPage()
            case .status: StatusPage()
            case .projects, nil: ProjectsPage()
            }
        }
        .frame(minWidth: 820, minHeight: 520)
        .alert("DevTally", isPresented: .constant(app.notice != nil), presenting: app.notice) { _ in
            Button("好") { app.notice = nil }
        } message: {
            Text($0)
        }
    }
}

enum Page: String, CaseIterable, Identifiable {
    case projects, cleaning, status

    var id: Self { self }

    var title: String {
        switch self {
        case .projects: "專案"
        case .cleaning: "清理"
        case .status: "系統狀態"
        }
    }

    var symbol: String {
        switch self {
        case .projects: "folder"
        case .cleaning: "sparkles"
        case .status: "gauge.with.dots.needle.50percent"
        }
    }
}
