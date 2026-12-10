import SwiftUI

struct ShipyardDetailScreen: View {
    let itemID: String
    var embedded = false
    var backToCatalog: (() -> Void)?

    var body: some View {
        DevelopmentOrder(area: .shipyard, itemID: itemID, shipyardEmbedded: embedded, shipyardBack: backToCatalog)
    }
}

struct ShipyardOrderContent: View {
    @EnvironmentObject private var game: GameStore
    @EnvironmentObject private var appearances: ShipAppearanceStore
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var customizing = false
    @State private var failureDetails: OrbitFailure?

    let item: DevelopmentItem?
    let snapshot: DevelopmentSnapshot
    let quote: DevelopmentQuote?
    @Binding var quantity: String
    let submitting: Bool
    let failed: Bool
    let confirmation: DevelopmentConfirmation?
    let embedded: Bool
    let backTitle: String
    let backToCatalog: (() -> Void)?
    let retry: () -> Void
    let submit: (DevelopmentItem) -> Void

    var body: some View {
        GeometryReader { frame in
            let inspectBesideControls = embedded && frame.size.width >= 700 && !typeSize.isAccessibilitySize
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let item {
                        header(item)
                        if inspectBesideControls {
                            HStack(alignment: .top, spacing: 18) {
                                stage(item).frame(height: max(260, min(360, frame.size.height * 0.52)))
                                    .frame(maxWidth: .infinity)
                                order(item).frame(width: min(365, frame.size.width * 0.43))
                            }
                            .padding(.horizontal, 16)
                        } else {
                            stage(item, compact: !embedded).frame(height: embedded ? min(280, frame.size.width * 0.45) : min(255, frame.size.width * 0.62))
                            order(item).padding(.horizontal, 16).padding(.top, 12)
                        }
                        ShipyardDossier(item: item, snapshot: snapshot)
                            .padding(.horizontal, 16).padding(.top, 14)
                        EmpirePressTipLink(source: "Shipyard").modifier(EmpirePressSource()).padding(.horizontal, 16)
                    } else {
                        ShipyardBackButton(title: backTitle, action: returnToCatalog).padding(.horizontal, 16)
                        Text("This ship is unavailable on the selected body.")
                            .foregroundStyle(OrbitPalette.muted).padding()
                    }
                }
                .padding(.bottom, 22).frame(maxWidth: 1200, alignment: .leading)
                .frame(maxWidth: .infinity)
            }
        }
        .scrollDismissesKeyboard(.interactively)
        .background(OrbitPalette.background)
        .refreshable { await game.refresh() }
        .toolbar(.hidden, for: .navigationBar)
        .sheet(item: $failureDetails) { OrbitFailureDetails(issue: $0) }
        .navigationDestination(isPresented: $customizing) {
            if let item {
                ShipAppearanceEditor(target: item.id, onClose: { customizing = false })
            }
        }
    }

    private func order(_ item: DevelopmentItem) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            appearanceState(item.id)
            ShipyardManufacturingPanel(
                item: item, snapshot: snapshot, quote: quote, quantity: $quantity,
                submitting: submitting, failed: failed, showQueue: !embedded,
                confirmation: confirmation, retry: retry
            ) { submit(item) }
        }
    }

    private func returnToCatalog() {
        if let backToCatalog { backToCatalog() } else { dismiss() }
    }

    private func header(_ item: DevelopmentItem) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .center, spacing: 12) {
                    title(item).fixedSize(horizontal: true, vertical: false)
                    Spacer(minLength: 0)
                    if !embedded { ShipyardBackButton(title: backTitle, action: returnToCatalog).fixedSize() }
                }
                VStack(alignment: .leading, spacing: 3) {
                    if !embedded { ShipyardBackButton(title: backTitle, action: returnToCatalog) }
                    title(item)
                }
            }
            let inventory = ShipyardInventory(item: item, snapshot: snapshot)
            let measures = ["\(inventory.stationed) stationed", inventory.inFlight.map { "\($0) in flight from here" },
                            "\(inventory.onOrder) on order"].compactMap { $0 }
            Text(measures.joined(separator: "   ·   "))
                .font(.subheadline.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityLabel(measures.joined(separator: ", "))
        }
        .padding(.horizontal, 16).padding(.vertical, 6)
    }

    private func title(_ item: DevelopmentItem) -> some View {
        Text(item.name).font(.system(.largeTitle, design: .serif, weight: .semibold))
            .foregroundStyle(.white).accessibilityAddTraits(.isHeader)
    }

    @ViewBuilder private func appearanceState(_ id: String) -> some View {
        let render = appearances.equipment(id)["render"]
        if appearances.issue?.site == "ios.shipyard.appearance.load", let issue = appearances.issue {
            VStack(alignment: .leading, spacing: 3) {
                Text(issue.message).font(.subheadline)
                HStack {
                    Button("Retry appearances") { Task { await appearances.perform(["type": "Load"]) } }
                        .buttonStyle(ShipyardButtonStyle()).disabled(appearances.loading || appearances.busy)
                    detailsButton(issue)
                }
            }
        } else if render["stage"] == "failed" {
            let issue = OrbitFailure(site: "ios.shipyard.appearance.render",
                                     message: "Your paint could not be rendered. Open Customize to retry.",
                                     detail: "Display equipped artwork for \(id)\nServer render stage: failed\nRequest: \(render["id"].stringValue ?? "unknown")")
            ViewThatFits(in: .horizontal) {
                HStack { Text(issue.message); detailsButton(issue) }
                VStack(alignment: .leading) { Text(issue.message); detailsButton(issue) }
            }.font(.subheadline).foregroundStyle(OrbitPalette.muted)
        } else if ["queued", "preparing", "rendering"].contains(render["stage"].stringValue ?? "") {
            Text("Your new appearance is rendering.").font(.footnote.weight(.medium))
                .foregroundStyle(OrbitPalette.ice)
        }
    }

    private func detailsButton(_ issue: OrbitFailure) -> some View {
        Button("Details") { failureDetails = issue }
            .buttonStyle(ShipyardButtonStyle()).accessibilityLabel("Appearance error details")
    }

    private func stage(_ item: DevelopmentItem, compact: Bool = false) -> some View {
        let art = appearances.artworkPath(for: item.id, width: 800)
            .flatMap { URL(string: $0, relativeTo: game.baseURL)?.absoluteURL }
        return ShipyardStage {
            ShipyardHull(itemID: item.id, artworkURL: art)
                .scaleEffect(compact ? 1.15 : 1)
                .padding(.horizontal, compact ? 4 : 18).padding(.top, 4)
                .padding(.bottom, appearances.canCustomize(item.id) ? (compact ? 16 : 27) : 8)
        }
        .allowsHitTesting(false)
        .overlay(alignment: .bottomTrailing) {
            if appearances.canCustomize(item.id) {
                Button { customizing = true } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "paintpalette")
                        Text("Customize")
                    }
                }
                .buttonStyle(ShipyardButtonStyle())
                .padding(.trailing, 12).padding(.bottom, 6)
                .accessibilityIdentifier("shipyard-open-appearance")
            }
        }
    }
}
