import SwiftUI

/// Each player keeps their last explicit choice, including the numbered allied fleet's ship sections.
struct SimulatorDisclosure<Contents: View, Heading: View>: View {
    @AppStorage private var expanded: Bool
    @ViewBuilder var contents: () -> Contents
    @ViewBuilder var heading: () -> Heading

    init(player: String, section: String, initial: Bool = true,
         @ViewBuilder contents: @escaping () -> Contents, @ViewBuilder heading: @escaping () -> Heading) {
        _expanded = AppStorage(wrappedValue: initial, "orbit.simulator.\(player).\(section)")
        self.contents = contents
        self.heading = heading
    }

    var body: some View {
        DisclosureGroup(isExpanded: $expanded, content: contents, label: heading)
    }
}
