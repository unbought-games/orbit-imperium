import SwiftUI

/// Marker position comes from paid travel duration and the server deadline. Contacts
/// without a known duration still show their course and confirmed arrival time.
private struct BridgeCourse: View {
    let progress: Double?
    let tint: Color

    var body: some View {
        Canvas { context, size in
            let inset: CGFloat = 6, y = size.height / 2
            let run = max(0, size.width - inset * 2)
            var path = Path()
            path.move(to: CGPoint(x: inset, y: y))
            path.addLine(to: CGPoint(x: inset + run, y: y))
            context.stroke(path, with: .color(tint.opacity(0.42)), style: StrokeStyle(lineWidth: 1, dash: [2, 4]))
            for x in [inset, inset + run] {
                context.stroke(Path(ellipseIn: CGRect(x: x - 3, y: y - 3, width: 6, height: 6)), with: .color(tint), lineWidth: 1)
            }
            guard let progress else { return }
            let x = inset + run * progress
            var flown = Path()
            flown.move(to: CGPoint(x: inset, y: y))
            flown.addLine(to: CGPoint(x: x, y: y))
            context.stroke(flown, with: .linearGradient(Gradient(colors: [tint.opacity(0.25), tint]),
                                                         startPoint: CGPoint(x: inset, y: y), endPoint: CGPoint(x: max(x, inset + 1), y: y)),
                           lineWidth: 2)
            let center = CGPoint(x: x, y: y)
            context.fill(Path(ellipseIn: CGRect(x: x - 11, y: y - 9, width: 22, height: 18)),
                         with: .radialGradient(Gradient(colors: [tint.opacity(0.7), .clear]), center: center, startRadius: 0, endRadius: 9))
            var ship = Path()
            ship.move(to: CGPoint(x: x + 5, y: y))
            ship.addLine(to: CGPoint(x: x - 3, y: y - 3))
            ship.addLine(to: CGPoint(x: x - 2, y: y))
            ship.addLine(to: CGPoint(x: x - 3, y: y + 3))
            ship.closeSubpath()
            context.fill(ship, with: .color(.white))
        }.frame(height: 18).accessibilityHidden(true)
    }
}

struct BridgeFlightRoute: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    let flight: EmpireMovement
    let tint: Color

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                HStack(spacing: 0) {
                    mark(flight.departure)
                    BridgeCourse(progress: flight.progress(at: game.serverNow), tint: tint)
                    mark(flight.destination)
                }
            }.accessibilityHidden(true)
            if typeSize.isAccessibilitySize {
                endpoint(flight.departure, label: "From")
                endpoint(flight.destination, label: "To")
            } else {
                HStack(alignment: .top, spacing: 12) {
                    endpoint(flight.departure, label: "From")
                    Spacer(minLength: 0)
                    endpoint(flight.destination, label: "To", trailing: true)
                }
            }
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let now = game.serverNow
                VStack(alignment: .leading, spacing: 2) {
                    if let due = flight.due {
                        let remaining = due.timeIntervalSince(now)
                        Text(remaining > 0 ? "\(flight.deadlineLabel) in \(FleetOrders.time(Int(ceil(remaining)) * 1_000))" : "Awaiting confirmation")
                            .font(.caption.monospacedDigit()).foregroundStyle(OrbitPalette.muted)
                    }
                }
            }
        }
    }

    private func mark(_ point: EmpireEndpoint) -> some View {
        let slot = point.bodyID.flatMap { game.overview["body_appearances"][$0].intValue }
            ?? point.coordinates["position"].intValue ?? 4
        let asset: String? = switch point.kind {
        case .planet: BodyThumbnail.planet(slot)
        case .moon: point.bodyID.map(BodyThumbnail.moon)
        case .site: "objects/alliance-depot"
        default: nil
        }
        return Group {
            if let asset {
                AsyncImage(url: game.baseURL.appendingPathComponent("art/atlas/\(asset)-96.webp")) { phase in
                    if let image = phase.image { image.resizable().scaledToFit() }
                    else { Image(systemName: point.kind?.symbol ?? "circle.dashed") }
                }
            } else { Image(systemName: point.kind?.symbol ?? "circle.dashed") }
        }.foregroundStyle(tint).frame(width: 28, height: 28)
    }

    @ViewBuilder private func endpoint(_ point: EmpireEndpoint, label: String, trailing: Bool = false) -> some View {
        let address = FleetAddress(point.coordinates)
        let content = VStack(alignment: trailing ? .trailing : .leading, spacing: 2) {
            Text(point.name).font(.subheadline.weight(.medium)).foregroundStyle(.primary)
            if let address { Text(verbatim: address.display).font(.caption.monospacedDigit()) }
        }.multilineTextAlignment(trailing ? .trailing : .leading).frame(minHeight: 44)
            .accessibilityElement(children: .combine)
            .accessibilityLabel("\(label) \(point.name) \(address?.display ?? "")")
        if point.kind != .site && address != nil && EmpireTraffic.enabled("Galaxy", in: game.overview) {
            NavigationLink { GalaxyScreen(coordinates: point.coordinates, kind: point.kind) } label: { content }
                .buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
        } else {
            content.foregroundStyle(OrbitPalette.muted)
        }
    }
}
