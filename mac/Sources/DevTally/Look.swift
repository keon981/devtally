import SwiftUI

/// TRIAL: which finish the window has, chosen with `-look flat|frost|glass` at launch.
enum Look: String {
    case flat, frost, glass
    static let current = Look(rawValue: UserDefaults.standard.string(forKey: "look") ?? "") ?? .flat
}

extension View {
    func panel() -> some View { modifier(PanelFinish()) }
    func windowFinish() -> some View { modifier(WindowFinish()) }
    func seeThrough() -> some View { scrollContentBackground(Look.current == .flat ? .automatic : .hidden) }
}

private struct PanelFinish: ViewModifier {
    func body(content: Content) -> some View {
        switch Look.current {
        case .flat: GroupBox { content }
        case .frost: content.padding(4).background(.primary.opacity(0.05), in: .rect(cornerRadius: 14))
        case .glass: content.padding(4).glassEffect(.regular, in: .rect(cornerRadius: 16))
        }
    }
}

private struct WindowFinish: ViewModifier {
    func body(content: Content) -> some View {
        if Look.current == .flat {
            content
        } else {
            content
                .containerBackground(.thinMaterial, for: .window)
                .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        }
    }
}
