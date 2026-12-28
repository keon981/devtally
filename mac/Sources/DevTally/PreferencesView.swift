import Engine
import SwiftUI

struct PreferencesView: View {
    var body: some View {
        TabView {
            Tab("一般", systemImage: "gearshape") { General() }
            Tab("專案", systemImage: "folder") { ProjectPreferences() }
        }
        .frame(width: 520, height: 460)
    }
}

private struct General: View {
    @Environment(AppModel.self) private var app
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    var body: some View {
        @Bindable var app = app
        Form {
            Picker("外觀", selection: $app.preferences.appearance) {
                Text("跟隨系統").tag(Appearance.system)
                Text("淺色").tag(Appearance.light)
                Text("深色").tag(Appearance.dark)
            }
            .pickerStyle(.segmented)
            Section {
                Picker("玻璃效果", selection: $app.preferences.finish) {
                    Text("跟隨系統").tag(Finish.system)
                    Text("透明").tag(Finish.clear)
                    Text("染色").tag(Finish.tinted)
                    Text("不透明").tag(Finish.solid)
                }
                .pickerStyle(.segmented)
                .disabled(reduceTransparency)
            } footer: {
                Text(reduceTransparency
                    ? "系統的「減少透明度」已開啟，因此使用不透明。"
                    : "「跟隨系統」會照「系統設定 → 外觀」裡 Liquid Glass 的選擇顯示。")
                    .foregroundStyle(.secondary)
            }
            Section {
                Toggle("在選單列顯示系統狀態", isOn: $app.preferences.menuBar)
            } footer: {
                Text("開啟時，關閉視窗後 DevTally 會繼續在選單列執行；關閉時，關閉視窗就會結束。")
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }
}

private struct ProjectPreferences: View {
    @Environment(AppModel.self) private var app
    @State private var choosing = false
    @State private var email = ""
    @State private var fromGit: [String] = []

    var body: some View {
        @Bindable var app = app
        Form {
            Section {
                ForEach(app.preferences.roots, id: \.self) { root in
                    LabeledContent {
                        remove(root) { app.preferences.roots.removeAll { $0 == root } }
                    } label: {
                        Text(shortPath(root)).lineLimit(1).truncationMode(.middle).help(root)
                        if !FileManager.default.fileExists(atPath: root) {
                            Text("找不到這個資料夾").foregroundStyle(.red)
                        }
                    }
                }
                Button("加入資料夾…") { choosing = true }
            } header: {
                Text("專案資料夾")
            } footer: {
                Text("DevTally 會在這些資料夾裡尋找 Git 專案，最深 6 層。").foregroundStyle(.secondary)
            }
            Section {
                ForEach(fromGit, id: \.self) { LabeledContent($0, value: "來自 Git 設定") }
                ForEach(app.preferences.emails, id: \.self) { email in
                    LabeledContent(email) {
                        remove(email) { app.preferences.emails.removeAll { $0 == email } }
                    }
                }
                HStack {
                    TextField("新增信箱", text: $email, prompt: Text(verbatim: "name@example.com"))
                        .onSubmit(add)
                    Button("加入", action: add).disabled(!email.contains("@"))
                }
            } header: {
                Text("我的提交信箱")
            } footer: {
                Text("用這些信箱提交的紀錄會算成「我的」。").foregroundStyle(.secondary)
            }
            Section {
                Picker("同一段工作的最長間隔", selection: $app.preferences.sessionGapMinutes) {
                    ForEach([1, 2, 3, 4] as [UInt32], id: \.self) { Text("\($0) 小時").tag($0 * 60) }
                }
            } header: {
                Text("投入時間的估計方式")
            } footer: {
                Text("兩次提交相隔不超過這段時間，就視為同一段工作並計入間隔；每段工作另加 30 分鐘，代表第一次提交前的時間。沒有提交的工作不會算到。")
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .folderPicker(isPresented: $choosing)
        .onAppear { fromGit = gitEmails() }
    }

    private func add() {
        guard email.contains("@") else { return }
        app.addEmail(email)
        email = ""
    }

    private func remove(_ name: String, _ action: @escaping () -> Void) -> some View {
        Button("移除", systemImage: "minus.circle", action: action)
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            .help("移除")
            .accessibilityLabel("移除 \(name)")
    }
}
