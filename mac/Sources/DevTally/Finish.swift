import Engine
import SwiftUI

extension EnvironmentValues {
    /// How the glass of the main window looks.
    @Entry var finish: Finish = .system
}

extension View {
    /// Gives the main window the chosen glass and hands the choice down to everything inside.
    func windowFinish(_ finish: Finish) -> some View { modifier(WindowFinish(chosen: finish)) }

    /// The surface of a card.
    func panel() -> some View { modifier(Panel()) }

    /// Lets the window's own background show behind a list or table.
    func onWindowBackground() -> some View { modifier(OnWindowBackground()) }
}

private struct WindowFinish: ViewModifier {
    let chosen: Finish
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    private var material: Material {
        switch chosen {
        case .clear: .ultraThinMaterial
        case .tinted: .thickMaterial
        case .system, .solid: .regularMaterial
        }
    }

    func body(content: Content) -> some View {
        let finish = reduceTransparency ? .solid : chosen
        Group {
            if finish == .solid {
                content
            } else {
                content
                    .containerBackground(material, for: .window)
                    .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
            }
        }
        .environment(\.finish, finish)
    }
}

private struct Panel: ViewModifier {
    @Environment(\.finish) private var finish
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: 16)
        let base: Color = scheme == .dark ? .black : .white
        switch finish {
        case .solid:
            GroupBox { content }
        case .system:
            // Untouched, the system's glass follows whatever is chosen in System Settings.
            content.padding(4).glassEffect(.regular, in: shape)
        case .clear:
            // Clear glass needs something beneath it to keep text legible.
            content.padding(4).glassEffect(.clear, in: shape).background(base.opacity(0.25), in: shape)
        case .tinted:
            content.padding(4).glassEffect(.regular.tint(base.opacity(0.5)), in: shape)
        }
    }
}

private struct OnWindowBackground: ViewModifier {
    @Environment(\.finish) private var finish

    func body(content: Content) -> some View {
        content.scrollContentBackground(finish == .solid ? .automatic : .hidden)
    }
}

/// A button that reads as a link. On glass the desktop may be as blue as a link, so there an
/// underline marks it instead.
struct TextLinkStyle: ButtonStyle {
    @Environment(\.finish) private var finish

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .underline(finish != .solid)
            .foregroundStyle(finish == .solid ? Color.accentColor : .primary)
            .opacity(configuration.isPressed ? 0.6 : 1)
            .contentShape(.rect)
    }
}

/// The accent colour for thin lines, lightened where dark glass would swallow it.
struct LineColor {
    static func on(_ finish: Finish, _ scheme: ColorScheme) -> Color {
        finish != .solid && scheme == .dark ? .accentColor.mix(with: .white, by: 0.5) : .accentColor
    }
}
