import SwiftUI

private struct ShipyardVisibilityKey: EnvironmentKey {
    static let defaultValue: (UUID, Bool, Bool) -> Void = { _, _, _ in }
}

extension EnvironmentValues {
    var shipyardVisibility: (UUID, Bool, Bool) -> Void {
        get { self[ShipyardVisibilityKey.self] }
        set { self[ShipyardVisibilityKey.self] = newValue }
    }
}

private struct ShipyardChrome: ViewModifier {
    @Environment(\.shipyardVisibility) private var visibility
    @State private var identifier = UUID()
    let appearance: Bool
    func body(content: Content) -> some View {
        content.toolbar(.hidden, for: .navigationBar)
            .onAppear { visibility(identifier, true, appearance) }
            .onDisappear { visibility(identifier, false, appearance) }
    }
}

extension View {
    func shipyardChrome(appearance: Bool = false) -> some View { modifier(ShipyardChrome(appearance: appearance)) }
}
