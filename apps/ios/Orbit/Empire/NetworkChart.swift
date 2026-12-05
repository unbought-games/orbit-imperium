import SwiftUI

struct EmpireOrbitalNetwork: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var expanded = false

    var body: some View {
        let bodies = ColonyOption.ordered(game.bodies)
        let flights = EmpireTraffic.movements(in: game.overview)
        let focused = game.selectedBodyID
        let inbound = flights.filter { $0.destination.bodyID == focused }.count
        let outbound = flights.filter { $0.outboundBodyID == focused }.count
        DisclosureGroup(isExpanded: $expanded) {
            VStack(alignment: .leading, spacing: 12) {
                if bodies.count <= 8 && !typeSize.isAccessibilitySize {
                    chart(bodies, flights: flights)
                } else {
                    ForEach(bodies) { node in nodeButton(node, compact: true) }
                }
                Divider()
                VStack(alignment: .leading, spacing: 4) {
                    Text("Command focus").font(.caption).foregroundStyle(OrbitPalette.muted)
                    Text(ColonyLabel.name(game.selectedBody)).font(.headline)
                    Text("\(inbound) inbound · \(outbound) outbound").font(.subheadline.monospacedDigit())
                        .foregroundStyle(OrbitPalette.muted)
                }
                if EmpireTraffic.enabled("Galaxy", in: game.overview) {
                    NavigationLink {
                        GalaxyScreen(coordinates: game.selectedBody["coordinates"],
                                     kind: game.selectedBody["kind"] == "Moon" ? .moon : .planet)
                    } label: {
                        HStack { Text("Explore galaxy"); Spacer(); Image(systemName: "arrow.up.right") }
                            .frame(minHeight: 44).contentShape(Rectangle())
                    }.font(.subheadline.weight(.semibold))
                }
            }
            .padding(.top, 8)
        } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text("Empire orbital network").font(.headline).accessibilityAddTraits(.isHeader)
                Text("\(bodies.count) controlled \(bodies.count == 1 ? "body" : "bodies")")
                    .font(.caption).foregroundStyle(OrbitPalette.muted)
            }.frame(minHeight: 44)
        }
        .tint(OrbitPalette.ice).developPanel()
    }

    private func chart(_ nodes: [ColonyOption], flights: [EmpireMovement]) -> some View {
        VStack(spacing: 8) {
            HStack {
                Image(systemName: "scope")
                Text("Schematic · not to scale")
            }.font(.caption).foregroundStyle(OrbitPalette.muted).frame(maxWidth: .infinity, alignment: .leading)
            VStack(spacing: 16) {
                ForEach(0..<((nodes.count + 1) / 2), id: \.self) { row in
                    HStack(alignment: .top, spacing: 8) {
                        nodeButton(nodes[row * 2], compact: false)
                        if row * 2 + 1 < nodes.count { nodeButton(nodes[row * 2 + 1], compact: false) }
                    }
                }
            }
            .padding(.vertical, 14)
            .backgroundPreferenceValue(NetworkAnchors.self) { anchors in
                GeometryReader { proxy in
                    NetworkOrbits(points: anchors.mapValues { anchor in
                        let rect = proxy[anchor]
                        return CGPoint(x: rect.midX, y: rect.midY)
                    }, flights: flights)
                }
                .allowsHitTesting(false).accessibilityHidden(true)
            }
        }
    }

    private func nodeButton(_ node: ColonyOption, compact: Bool) -> some View {
        let selected = node.id == game.selectedBodyID
        return Button {
            game.selectBody(node.id)
        } label: {
            let layout = compact ? AnyLayout(HStackLayout(spacing: 10)) : AnyLayout(VStackLayout(spacing: 5))
            layout {
                art(node, selected: selected, size: compact ? 32 : 42)
                    .anchorPreference(key: NetworkAnchors.self, value: .bounds) { [node.id: $0] }
                VStack(alignment: compact ? .leading : .center, spacing: 2) {
                    Text(ColonyLabel.name(node.body)).font(.subheadline.weight(.semibold))
                    Text(verbatim: "[\(ColonyLabel.coordinates(node.body))]")
                        .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
                }
                if compact { Spacer(); if selected { Image(systemName: "checkmark").foregroundStyle(OrbitPalette.gold) } }
            }
            .foregroundStyle(selected ? OrbitPalette.gold : Color.primary)
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Focus \(ColonyLabel.name(node.body)), \(node.body["kind"].stringValue ?? "world"), \(ColonyLabel.coordinates(node.body))")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func art(_ node: ColonyOption, selected: Bool, size: CGFloat) -> some View {
        let moon = node.body["kind"] == "Moon"
        let appearance = game.overview["body_appearances"][node.id].intValue ?? node.body["coordinates"]["position"].intValue ?? 4
        let asset = moon ? BodyThumbnail.moon(node.id) : BodyThumbnail.planet(appearance)
        return AsyncImage(url: game.baseURL.appendingPathComponent("art/atlas/\(asset)-96.webp")) { phase in
            if let image = phase.image { image.resizable().scaledToFit() }
            else { Image(systemName: moon ? "moon.fill" : "globe").foregroundStyle(OrbitPalette.gold) }
        }
        .frame(width: size, height: size)
        .padding(4)
        .background(Circle().fill(OrbitPalette.background))
        .overlay { Circle().strokeBorder(selected ? OrbitPalette.gold : OrbitPalette.ice.opacity(0.22), lineWidth: selected ? 1.5 : 1) }
        .accessibilityHidden(true)
    }
}

private struct NetworkAnchors: PreferenceKey {
    static let defaultValue: [String: Anchor<CGRect>] = [:]
    static func reduce(value: inout [String: Anchor<CGRect>], nextValue: () -> [String: Anchor<CGRect>]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}

private struct NetworkOrbits: View {
    let points: [String: CGPoint]
    let flights: [EmpireMovement]

    var body: some View {
        Canvas { context, size in
            let bounds = CGRect(origin: .zero, size: size)
            for inset in [0.08, 0.23] {
                let orbit = bounds.insetBy(dx: size.width * inset, dy: size.height * inset)
                context.stroke(Path(ellipseIn: orbit), with: .color(OrbitPalette.ice.opacity(0.15)),
                               style: StrokeStyle(lineWidth: 0.75, dash: [3, 6]))
            }
            for flight in flights {
                guard let fromID = flight.outboundBodyID, let toID = flight.destination.bodyID,
                      let from = points[fromID], let to = points[toID], fromID != toID else { continue }
                let control = CGPoint(x: (from.x + to.x) / 2, y: min(from.y, to.y) - 26)
                var course = Path()
                course.move(to: from); course.addQuadCurve(to: to, control: control)
                context.drawLayer { bloom in
                    bloom.addFilter(.blur(radius: 3))
                    bloom.stroke(course, with: .color(OrbitPalette.ice.opacity(0.55)), lineWidth: 2)
                }
                context.stroke(course, with: .color(OrbitPalette.ice.opacity(0.85)), lineWidth: 1)
            }
        }
    }
}
