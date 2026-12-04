import SwiftUI

extension EnvironmentValues {
    @Entry var pageColonyPicker: Binding<Bool>? = nil
}

// On iPad the navigation stack lays out the page below the shared tab and
// toolbar row. Put colony controls inside that region, including on a push.
extension View {
    func gamePageHeader() -> some View {
        modifier(GamePageHeader())
    }
}

private struct GamePageHeader: ViewModifier {
    @Environment(\.pageColonyPicker) private var picker

    func body(content: Content) -> some View {
        content.safeAreaInset(edge: .top, spacing: 0) {
            if let picker {
                ColonyHeader(chooseColony: { picker.wrappedValue = true }, inline: true) { EmptyView() }
            }
        }
    }
}

struct ColonyHeader<Trailing: View>: View {
    @EnvironmentObject private var game: GameStore
    let chooseColony: () -> Void
    var inline = false
    @ViewBuilder let trailing: Trailing

    var body: some View {
        VStack(spacing: 0) {
            if inline {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 24) {
                        colonyButton
                        HStack(spacing: 16) { resourceAmounts }.font(.subheadline)
                    }.fixedSize(horizontal: true, vertical: false)
                    stackedBar
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
            } else {
                stackedBar.padding(.horizontal, 16)
            }
            Divider()
            if game.pendingCommand {
                HStack {
                    ProgressView().controlSize(.small)
                    Text(game.pendingStatus).font(.footnote)
                    Spacer()
                    Button("Check now") { Task { await game.reconcile() } }
                        .font(.footnote).frame(minHeight: 44).disabled(game.isSubmitting)
                }.padding(.horizontal, 16).background(OrbitPalette.panel)
            }
        }
        .background(OrbitPalette.background)
        .accessibilityElement(children: .contain)
    }

    private var stackedBar: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                colonyButton
                Spacer(minLength: 8)
                trailing
            }
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 16) { resourceAmounts }
                ScrollView(.horizontal) { HStack(spacing: 12) { resourceAmounts } }.scrollIndicators(.hidden)
            }.font(.subheadline).padding(.bottom, 6)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var colonyButton: some View {
        Button(action: chooseColony) {
            HStack(spacing: 8) {
                Image(systemName: game.selectedBody["kind"] == "Moon" ? "moon" : "globe")
                    .foregroundStyle(OrbitPalette.gold)
                VStack(alignment: .leading, spacing: 2) {
                    Text(ColonyLabel.name(game.selectedBody)).font(.headline).lineLimit(2)
                    Text(verbatim: ColonyLabel.coordinates(game.selectedBody))
                        .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
                }
                Image(systemName: "chevron.down").font(.caption)
            }.frame(minHeight: 44)
        }
        .buttonStyle(.plain).accessibilityLabel("Choose colony, \(ColonyLabel.name(game.selectedBody)), \(ColonyLabel.coordinates(game.selectedBody))")
    }

    @ViewBuilder private var resourceAmounts: some View {
        ForEach(["metal", "crystal", "deuterium"], id: \.self) { key in
            ResourceAmount(resource: key, amount: ColonyLabel.balance(game.selectedBody["amounts"][key]))
        }
    }
}
