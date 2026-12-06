import SwiftUI

struct ShipyardPaintPreview: View {
    let itemID: String
    let skin: JSONValue
    let primary, accent: String
    let emblem: JSONValue
    let treatment, placement: String
    @EnvironmentObject private var game: GameStore
    @State private var renderer = ShipyardMaterialRenderer()
    @State private var painted: CGImage?
    @State private var shownSkin: String?
    @State private var displayed: Inputs?
    @EnvironmentObject private var appearances: ShipAppearanceStore
    @State private var failure: OrbitFailure?
    @State private var details: OrbitFailure?
    @State private var retry = 0
    @State private var inspection = 0
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private struct Inputs: Equatable {
        let id, primary, accent, treatment, placement: String
        let skin, emblem: JSONValue
        let retry: Int
    }

    var body: some View {
        let inputs = Inputs(id: itemID, primary: primary, accent: accent, treatment: treatment,
                            placement: placement, skin: skin, emblem: emblem, retry: retry)
        ZStack(alignment: .bottom) {
            if let painted, shownSkin == skin.allianceText("id") {
                Image(decorative: painted, scale: 1).resizable().scaledToFit()
                    .keyframeAnimator(initialValue: CGFloat(1), trigger: inspection) { hull, progress in
                        hull.visualEffect { layer, geometry in
                            layer.colorEffect(ShaderLibrary.shipyardInspectionLight(.float(Float(geometry.size.width)), .float(Float(progress))),
                                              isEnabled: !reduceMotion && progress < 1)
                        }
                    } keyframes: { _ in
                        MoveKeyframe(CGFloat(0))
                        LinearKeyframe(CGFloat(1), duration: reduceMotion ? 0 : 0.62)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(DevelopFormat.label(itemID)) paint preview")
                    .accessibilityValue(displayed == inputs ? "Ready" : "Updating")
            } else {
                let path = appearances.artworkPath(for: itemID, width: 800)
                ShipyardHull(itemID: itemID, artworkURL: path.flatMap { URL(string: $0, relativeTo: game.baseURL)?.absoluteURL })
                if failure == nil {
                    Text("Preparing paint preview…").font(.caption.weight(.semibold))
                        .padding(.horizontal, 9).padding(.vertical, 5)
                        .background(OrbitPalette.background.opacity(0.92), in: ShipyardPlate(cut: 4))
                }
            }
            if let failure {
                HStack {
                    Text("Paint preview unavailable.").font(.caption)
                    Button("Retry") { retry += 1 }
                    Button("Details") { details = failure }
                }.font(.footnote.weight(.semibold)).padding(7).background(OrbitPalette.background)
            }
        }
        .sheet(item: $details) { OrbitFailureDetails(issue: $0) }
        .task(id: inputs) {
            failure = nil
            do {
                let texture = try await shipyardEmblemTexture(emblem, treatment: treatment, game: game)
                let image = try await renderer.render(game: game, itemID: itemID, skin: skin, primary: primary,
                                                      accent: accent, decal: texture, paired: placement == "paired")
                try Task.checkCancellation()
                if painted != nil && !reduceMotion { inspection += 1 }
                displayed = inputs
                painted = image
                shownSkin = skin.allianceText("id")
            } catch {
                guard !Task.isCancelled else { return }
                failure = OrbitFailure(site: "ios.shipyard.preview", message: "Paint preview unavailable. Try again.",
                                       detail: "Render \(itemID) / \(skin.allianceText("id")): \(error.localizedDescription)")
            }
        }
    }
}
