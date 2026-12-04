import SwiftUI

struct FleetTargetMark: View {
    static let diameter: CGFloat = 36
    let target: FleetTarget
    let base: URL
    let appearance: Int?

    private var art: String? {
        switch target.kind {
        case .planet:
            let slot = appearance ?? target.address.position
            return BodyThumbnail.planet(slot)
        case .moon:
            guard let id = target.identity.stringValue else { return nil }
            return BodyThumbnail.moon(id)
        case .site: return "objects/alliance-depot"
        case .empty: return target.title == "Abandoned planet" ? "planet-abandoned" : nil
        case .debris: return nil
        }
    }

    var body: some View {
        Group {
            if let art {
                AsyncImage(url: base.appendingPathComponent("art/atlas/\(art)-96.webp")) { phase in
                    if let image = phase.image { image.resizable().scaledToFit() }
                    else { placeholder }
                }
            } else { placeholder }
        }
        .frame(width: Self.diameter, height: Self.diameter)
        .accessibilityHidden(true)
    }

    private var placeholder: some View {
        ZStack {
            Circle().strokeBorder(OrbitPalette.muted.opacity(0.45), style: StrokeStyle(lineWidth: 1, dash: target.kind == .empty ? [2, 3] : []))
            if target.kind == .empty { Text("\(target.address.position)").font(.caption.monospacedDigit()) }
            else { Image(systemName: target.kind.symbol).font(.body) }
        }
        .foregroundStyle(target.kind == .empty ? OrbitPalette.muted : OrbitPalette.ice)
    }
}

enum BodyThumbnail {
    static func planet(_ slot: Int) -> String {
        String(format: "planet-%02d", (1...15).contains(slot) ? slot : 4)
    }

    static func moon(_ id: String) -> String {
        let hash = id.lowercased().utf8.reduce(UInt32(2_166_136_261)) { ($0 ^ UInt32($1)) &* 16_777_619 }
        return "moon-0\(hash % 3 + 1)"
    }
}
