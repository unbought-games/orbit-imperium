import SwiftUI

struct ColonyPicker: View {
    var shipyard = false
    @EnvironmentObject private var game: GameStore
    @State private var showing = false
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        Button { showing = true } label: {
            HStack(spacing: 8) {
                bodyLabel(game.selectedBody, diameter: 28)
                Spacer(minLength: 4)
                Image(systemName: "chevron.down").font(.system(size: 12, weight: .medium)).foregroundStyle(OrbitPalette.muted)
            }
            .padding(.horizontal, 10).frame(minHeight: 46)
            .background {
                if shipyard { ShipyardPlate(cut: 5).fill(OrbitPalette.panel) }
                else { RoundedRectangle(cornerRadius: 6).fill(Color(red: 0.15, green: 0.22, blue: 0.29)) }
            }
            .overlay {
                if shipyard { ShipyardPlate(cut: 5).stroke(OrbitPalette.gold.opacity(0.42), lineWidth: 1) }
                else { RoundedRectangle(cornerRadius: 6).strokeBorder(OrbitPalette.muted.opacity(0.2)) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Choose colony, \(ColonyLabel.name(game.selectedBody)), \(ColonyLabel.coordinates(game.selectedBody))")
        .popover(isPresented: $showing, attachmentAnchor: .rect(.bounds), arrowEdge: .top) {
            ViewThatFits(in: .vertical) {
                options.fixedSize(horizontal: false, vertical: true)
                ScrollView { options }
            }
            .frame(idealWidth: 276, maxWidth: 300, maxHeight: 384)
            .presentationBackground(OrbitPalette.panel)
            .presentationCompactAdaptation(.popover)
        }
    }

    private var options: some View {
        VStack(spacing: 1) {
            ForEach(ColonyOption.ordered(game.bodies)) { option in
                let selected = option.id == game.selectedBodyID
                Button {
                    game.selectBody(option.id)
                    showing = false
                } label: {
                    HStack(spacing: 10) {
                        bodyLabel(option.body, diameter: 34)
                            .padding(.leading, option.nested ? 20 : 0)
                        Spacer(minLength: 8)
                        if selected { Image(systemName: "checkmark").foregroundStyle(OrbitPalette.gold) }
                    }
                    .padding(.horizontal, 10).padding(.vertical, 6).frame(minHeight: 54)
                    .background(selected ? OrbitPalette.ice.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 4))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("\(ColonyLabel.name(option.body)), \(ColonyLabel.coordinates(option.body)), \(option.body["kind"].stringValue ?? "")")
                .accessibilityAddTraits(selected ? .isSelected : [])
            }
        }.padding(6)
    }

    private func bodyLabel(_ body: JSONValue, diameter: CGFloat) -> some View {
        let moon = body["kind"] == "Moon"
        let bodyID = body["id"].stringValue ?? ""
        let slot = game.overview["body_appearances"][bodyID].intValue ?? body["coordinates"]["position"].intValue ?? 4
        let art = moon ? BodyThumbnail.moon(bodyID) : BodyThumbnail.planet(slot)
        return HStack(spacing: 8) {
            AsyncImage(url: game.baseURL.appendingPathComponent("art/atlas/\(art)-96.webp")) { phase in
                if let image = phase.image { image.resizable().scaledToFit() }
                else { Image(systemName: moon ? "moon.fill" : "globe").foregroundStyle(OrbitPalette.gold) }
            }
            .frame(width: diameter, height: diameter).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(ColonyLabel.name(body)).font(.subheadline.weight(.semibold)).lineLimit(typeSize.isAccessibilitySize ? nil : 1)
                Text(verbatim: "[\(ColonyLabel.coordinates(body))]")
                    .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted).lineLimit(typeSize.isAccessibilitySize ? nil : 1)
            }
        }
    }
}

struct ColonyOption: Identifiable {
    let id: String
    let body: JSONValue
    let nested: Bool

    static func ordered(_ bodies: [JSONValue]) -> [Self] {
        let planets = bodies.filter { $0["kind"] == "Planet" }
        var roots: [Self] = [], moons: [String: [Self]] = [:]
        for body in bodies {
            guard let id = body["id"].stringValue else { continue }
            let parent = body["moon"]["parent"].stringValue
            if body["kind"] == "Moon", let planet = planets.first(where: {
                if let parent { return $0["id"].stringValue == parent }
                return body["coordinates"] != .null && $0["coordinates"] == body["coordinates"]
            }), let parentID = planet["id"].stringValue {
                moons[parentID, default: []].append(Self(id: id, body: body, nested: true))
            } else {
                roots.append(Self(id: id, body: body, nested: false))
            }
        }
        return roots.flatMap { [$0] + (moons[$0.id] ?? []) }
    }
}
