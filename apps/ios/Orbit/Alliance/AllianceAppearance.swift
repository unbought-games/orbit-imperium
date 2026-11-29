import SwiftUI
import UIKit

private func allianceColor(_ hex: String, fallback: Color, mixWhite: Double = 0) -> Color {
    guard hex.hasPrefix("#"), hex.count == 7, let rgb = UInt32(hex.dropFirst(), radix: 16) else { return fallback }
    func component(_ v: UInt32) -> Double { Double(v) / 255 * (1 - mixWhite) + mixWhite }
    return Color(red: component(rgb >> 16), green: component((rgb >> 8) & 255), blue: component(rgb & 255))
}

private struct CrestOutline: Shape {
    let name: String
    func path(in rect: CGRect) -> Path {
        switch name {
        case "circle": return Circle().path(in: rect)
        case "rounded_square": return RoundedRectangle(cornerRadius: rect.width * 0.18).path(in: rect)
        default:
            let points: [(Double, Double)]
            switch name {
            case "diamond": points = [(0.5,0),(1,0.5),(0.5,1),(0,0.5)]
            case "hexagon": points = [(0.25,0),(0.75,0),(1,0.5),(0.75,1),(0.25,1),(0,0.5)]
            default: points = [(0.05,0.04),(0.95,0.04),(0.90,0.62),(0.73,0.84),(0.50,1),(0.27,0.84),(0.10,0.62)]
            }
            return Path { path in
                for (i, point) in points.enumerated() {
                    let p = CGPoint(x: rect.minX + rect.width * point.0, y: rect.minY + rect.height * point.1)
                    if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
                }
                path.closeSubpath()
            }
        }
    }
}

private struct AllianceRemoteImage<Fallback: View>: View {
    let path: String
    let query: [URLQueryItem]
    var tint: Color? = nil
    var animate = false
    @ViewBuilder let fallback: () -> Fallback
    @EnvironmentObject private var game: GameStore
    @State private var decoded: UIImage?
    var body: some View {
        Group {
            if let decoded {
                Image(uiImage: decoded).renderingMode(tint == nil ? .original : .template).resizable().foregroundStyle(tint ?? .white)
            } else { fallback() }
        }.task(id: path + query.description) {
            decoded = nil
            guard path.hasPrefix("/v1/"), !path.hasPrefix("//") else { return }
            if let bytes = try? await game.requestBytes(path, query: query), !Task.isCancelled {
                await AllianceMedia.display(bytes, animate: animate, maxPixels: 256) { decoded = $0 }
            }
        }
    }
}

struct AllianceCrest: View {
    let summary: JSONValue
    let size: CGFloat
    var animated = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private var crest: JSONValue { summary["visual_identity"]["crest"] }
    private var universe: String { summary.allianceText("universe") }
    private func symbol(_ id: String, url: String?, color: Color) -> some View {
        let compass = Image("AllianceCompass").renderingMode(.template).resizable().foregroundStyle(color)
        return Group {
            if id == "compass" || id.isEmpty { compass }
            else {
                AllianceRemoteImage(path: url ?? "/v1/alliance-presentation/symbols/\(id)", query: [], tint: color) { compass }
            }
        }
    }

    var body: some View {
        let appearance = crest["appearance"], recipe = crest["recipe"]
        let shape = CrestOutline(name: recipe.allianceText("shape"))
        let foreground = allianceColor(appearance["rendering"].allianceText("foreground", fallback: recipe.allianceText("foreground")), fallback: OrbitPalette.gold)
        ZStack {
            if crest["kind"] == "upload" {
                AllianceRemoteImage(path: "/v1/universes/\(universe)/alliance-media/\(crest.allianceText("media_id"))", query: animated && !reduceMotion ? [] : [.init(name: "still", value: "true"), .init(name: "size", value: "256")], animate: animated && !reduceMotion) {
                    Image("AllianceCompass").resizable()
                }.scaledToFit()
            } else {
                shape.fill(allianceColor(appearance["rendering"].allianceText("background", fallback: recipe.allianceText("background")), fallback: OrbitPalette.panel))
                let layers = appearance["layers"] == .null ? recipe["layers"] : appearance["layers"]
                if layers == .null {
                    symbol(recipe.allianceText("symbol"), url: appearance["asset_url"].stringValue, color: foreground).padding(size * 0.12)
                } else {
                    ForEach(Array(layers.arrayValue.enumerated()), id: \.offset) { _, layer in
                        symbol(layer.allianceText("symbol"), url: layer["asset_url"].stringValue,
                               color: allianceColor(layer.allianceText("color"), fallback: foreground)).padding(size * 0.12)
                    }
                }
                ForEach(["finish", "effect"], id: \.self) { key in
                    AllianceTreatment(value: appearance["rendering"][key], animated: animated).clipShape(shape)
                }
                shape.stroke(foreground.opacity(0.7), lineWidth: 1)
            }
        }.frame(width: size, height: size).accessibilityHidden(true)
    }
}

struct AllianceArtwork: View {
    let universe: String
    let placement: JSONValue
    @Environment(\.horizontalSizeClass) private var sizeClass
    @EnvironmentObject private var game: GameStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var remote: UIImage?
    private var mediaID: String? { placement["media_id"].stringValue }
    private func focus(_ axis: String) -> CGFloat {
        let mobile = sizeClass == .compact ? placement["mobile_" + axis].intValue : nil
        return CGFloat(min(100, max(0, mobile ?? placement[axis].intValue ?? 50))) / 100
    }
    var body: some View {
        GeometryReader { frame in
            if let image = remote ?? UIImage(named: "AllianceCapital") {
                let size = frame.size
                let scale = max(size.width / image.size.width, size.height / image.size.height)
                let width = image.size.width * scale, height = image.size.height * scale
                Image(uiImage: image).resizable().frame(width: width, height: height)
                    .offset(x: (size.width - width) * focus("x"), y: (size.height - height) * focus("y"))
                    .frame(width: size.width, height: size.height, alignment: .topLeading).clipped()
            }
        }.task(id: "\(mediaID ?? "")-\(reduceMotion)") {
            remote = nil
            guard let mediaID, UUID(uuidString: mediaID) != nil else { return }
            let path = "/v1/universes/\(universe)/alliance-media/\(mediaID)"
            let query: [URLQueryItem] = reduceMotion ? [.init(name: "still", value: "true")] : []
            if let bytes = try? await game.requestBytes(path, query: query), !Task.isCancelled {
                await AllianceMedia.display(bytes, animate: !reduceMotion, maxPixels: 1600) { remote = $0 }
            }
        }.accessibilityLabel(placement.allianceText("alt")).accessibilityHidden(placement.allianceText("alt").isEmpty)
    }
}

struct AllianceHero: View {
    let summary: JSONValue
    var placement: JSONValue = .null
    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            Spacer(minLength: 32)
            AllianceCrest(summary: summary, size: 48, animated: true)
            Text("[\(summary.allianceText("tag"))]").font(.caption.bold()).tracking(1).foregroundStyle(allianceColor(summary["visual_identity"].allianceText("secondary"), fallback: OrbitPalette.ice, mixWhite: 0.6))
            Text(summary.allianceText("name")).font(.system(.title, design: .serif, weight: .semibold)).foregroundStyle(.white)
            let motto = summary["visual_identity"].allianceText("motto")
            if !motto.isEmpty { Text(motto).foregroundStyle(.white) }
        }.padding(18).frame(maxWidth: .infinity, minHeight: 180, alignment: .bottomLeading)
            .background {
                AllianceArtwork(universe: summary.allianceText("universe"), placement: placement == .null ? summary["visual_identity"]["banner"] : placement)
                    .overlay(LinearGradient(colors: [.black.opacity(0.12), .black.opacity(0.87)], startPoint: .top, endPoint: .bottom))
            }.overlay(alignment: .bottom) {
                Rectangle().fill(allianceColor(summary["visual_identity"].allianceText("primary"), fallback: OrbitPalette.gold)).frame(height: 2)
            }.clipShape(RoundedRectangle(cornerRadius: 12))
    }
}

struct AllianceHonors: View {
    let allianceID: String
    @EnvironmentObject private var game: GameStore
    @State private var entries: [JSONValue] = []
    var body: some View {
        Group {
            if !entries.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text("Community honors").font(.headline)
                    ForEach(Array(entries.enumerated()), id: \.offset) { _, item in
                        Label(item["mark"].allianceText("name", fallback: "Recorded alliance honor"), systemImage: "medal")
                        if let path = item["emblem_url"].stringValue, path.hasPrefix("/v1/") {
                            AllianceRemoteImage(path: path, query: [], tint: OrbitPalette.gold) { Color.clear }
                                .frame(width: 40, height: 40).accessibilityLabel("Alliance ornament")
                        }
                        if item["treatment"] != .null {
                            AllianceTreatment(value: item["treatment"], animated: false)
                                .frame(width: 48, height: 32).background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 4))
                                .accessibilityLabel(item["treatment"].allianceText("name", fallback: "Alliance treatment"))
                        }
                        if let stamp = item["reached_at"].stringValue, let date = (try? Date.ISO8601FormatStyle(includingFractionalSeconds: true).parse(stamp)) ?? (try? Date.ISO8601FormatStyle().parse(stamp)) {
                            Text(date, style: .date).font(.caption).foregroundStyle(OrbitPalette.muted)
                        }
                    }
                }
            }
        }.task(id: allianceID) {
            entries = []
            guard let value = try? await game.request("/v1/rewards/alliances/\(allianceID)/honors"),
                  value["alliance_id"].stringValue == allianceID, !Task.isCancelled else { return }
            entries = value["honors"].arrayValue
        }
    }
}
