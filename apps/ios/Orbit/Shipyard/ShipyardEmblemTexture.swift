import ImageIO
import SwiftUI
import WebKit

/// The renderer receives a transparent 512 × 576 emblem, in the same coordinate space as the baked art.
@MainActor
func shipyardEmblemTexture(_ emblem: JSONValue, treatment: String, game: GameStore) async throws -> CGImage? {
    guard emblem != .null, treatment != "none" else { return nil }
    guard let player = game.player else { throw CancellationError() }
    return try await ShipyardEmblemTexture.cached(emblem, treatment: treatment, owner: player) { path in
        guard game.player == player else { throw CancellationError() }
        let bytes = try await game.requestBytes(path)
        guard game.player == player else { throw CancellationError() }
        return bytes
    }
}

@MainActor
enum ShipyardEmblemTexture {
    // Paint edits and visible library badges share completed textures and any load already in flight.
    private struct Entry {
        let owner: PlayerBinding
        let emblem: JSONValue
        let treatment: String
        let image: CGImage
    }
    private static var cache: [Entry] = []

    private struct Pending {
        let owner: PlayerBinding
        let emblem: JSONValue
        let treatment: String
        let work: Task<CGImage, Error>
    }
    private static var pending: [Pending] = []

    static func cached(_ emblem: JSONValue, treatment: String, owner: PlayerBinding,
                       fetch: @escaping (String) async throws -> Data) async throws -> CGImage {
        if let match = cache.first(where: { $0.owner == owner && $0.emblem == emblem && $0.treatment == treatment }) {
            return match.image
        }
        if let match = pending.first(where: { $0.owner == owner && $0.emblem == emblem && $0.treatment == treatment }) {
            return try await match.work.value
        }
        let work = Task { try await make(emblem, treatment: treatment, fetch: fetch) }
        pending.append(Pending(owner: owner, emblem: emblem, treatment: treatment, work: work))
        defer { pending.removeAll { $0.owner == owner && $0.emblem == emblem && $0.treatment == treatment } }
        let image = try await work.value
        cache.removeAll { $0.owner != owner }
        cache.append(Entry(owner: owner, emblem: emblem, treatment: treatment, image: image))
        if cache.count > 8 { cache.removeFirst() }
        return image
    }

    static func make(_ emblem: JSONValue, treatment: String, fetch: (String) async throws -> Data) async throws -> CGImage {
        guard ["full", "layers"].contains(treatment) else { throw failure("treatment", "Unknown emblem treatment") }
        let recipe = emblem["recipe"], rendering = emblem["rendering"]
        let shape = recipe["shape"].stringValue ?? "shield"
        guard ["shield", "rounded_square", "circle", "diamond", "hexagon"].contains(shape) else {
            throw failure("shape", "Unknown projected insignia shape")
        }

        let background = try color(rendering["background"].stringValue ?? recipe["background"].stringValue)
        let layered = emblem["layers"] != .null
        let sources: [JSONValue] = layered ? emblem["layers"].arrayValue : [
            ["asset_url": emblem["asset_url"], "color": rendering["foreground"] == .null ? recipe["foreground"] : rendering["foreground"]]
        ]
        var layers: [ShipyardEmblemLayer] = []
        for source in sources {
            guard let path = source["asset_url"].stringValue,
                  let components = URLComponents(string: path), components.host == nil, components.scheme == nil,
                  components.path == path, path.hasPrefix("/v1/media/insignias/"), !path.contains(".."), !path.contains("%") else {
                throw failure("asset-path", "Expected an origin-relative installed insignia media path")
            }
            let data: Data
            do { data = try await fetch(path) }
            catch is CancellationError { throw CancellationError() }
            catch {
                let cause = OrbitFailure.describe(error, operation: "Read insignia mark")
                throw failure("asset-load", cause.detail)
            }
            try Task.checkCancellation()
            let image = try await svgMask(data)
            layers.append(ShipyardEmblemLayer(mask: image, color: try color(source["color"].stringValue)))
        }
        guard !layers.isEmpty else { throw failure("layers", "Insignia has no projected symbol layers") }
        let mark = ShipyardEmblemShape(shape: shape)
        let height: CGFloat = shape == "shield" ? 576 : 512
        let inset: CGFloat = layered ? (shape == "diamond" ? 0.15 : ["hexagon", "circle"].contains(shape) ? 0.10 : 0) : 0.11
        let composition = ZStack {
            if treatment == "full" { background }
            ForEach(layers.indices, id: \.self) { index in
                let layer = layers[index]
                layer.color.mask {
                    Image(decorative: layer.mask, scale: 1).resizable().scaledToFit()
                }
                .frame(width: 512 * (1 - 2 * inset), height: height * (1 - 2 * inset))
            }
            AllianceTreatment(value: rendering["finish"], animated: false)
            AllianceTreatment(value: rendering["effect"], animated: false)
            if treatment == "full" { mark.stroke(OrbitPalette.gold.opacity(0.34), lineWidth: 2) }
        }.frame(width: 512, height: height).clipShape(mark).frame(width: 512, height: 576)
        let renderer = ImageRenderer(content: composition)
        renderer.scale = 1
        guard let result = renderer.cgImage else { throw failure("compose", "SwiftUI could not render the projected emblem texture") }
        return result
    }

    // ImageIO on iOS decodes raster images. WebKit decodes the same installed static SVG bytes
    // as the publication worker, including curves, transforms and fill rules in custom symbols.
    private static let decoder: WKWebView = {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        return WKWebView(frame: CGRect(x: 0, y: 0, width: 1, height: 1), configuration: configuration)
    }()

    private static func svgMask(_ data: Data) async throws -> CGImage {
        guard !data.isEmpty, data.count <= 65_536 else {
            throw failure("asset-format", "Empty or oversized insignia SVG")
        }
        let png: Any?
        do {
            // The SVG is an image source in an isolated content world. It is never a document,
            // script, navigation destination, or HTML fragment. No session credential enters WebKit.
            png = try await decoder.callAsyncJavaScript("""
                const mark = new Image();
                mark.src = 'data:image/svg+xml;base64,' + source;
                await mark.decode();
                const scale = 576 / Math.max(mark.naturalWidth, mark.naturalHeight);
                const canvas = document.createElement('canvas');
                canvas.width = Math.max(1, Math.round(mark.naturalWidth * scale));
                canvas.height = Math.max(1, Math.round(mark.naturalHeight * scale));
                const ctx = canvas.getContext('2d');
                ctx.drawImage(mark, 0, 0, canvas.width, canvas.height);
                return canvas.toDataURL('image/png').split(',')[1];
                """, arguments: ["source": data.base64EncodedString()], in: nil, contentWorld: .defaultClient)
        } catch {
            try Task.checkCancellation()
            throw failure("asset-raster", "WebKit could not rasterize the installed insignia SVG (code \((error as NSError).code)).")
        }
        try Task.checkCancellation()
        guard let encoded = png as? String, let bitmap = Data(base64Encoded: encoded),
              let source = CGImageSourceCreateWithData(bitmap as CFData, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
            throw failure("asset-raster", "Insignia rasterizer returned no PNG image")
        }
        return image
    }

    private static func failure(_ site: String, _ detail: String) -> OrbitFailure {
        OrbitFailure(site: "ios.shipyard.preview.emblem.\(site)",
                     message: "The empire emblem couldn’t be previewed. Try again or turn it off.",
                     detail: "Compose ship preview emblem\n\(detail)")
    }

    private static func color(_ hex: String?) throws -> Color {
        guard let hex, hex.count == 7, hex.first == "#", let rgb = UInt32(hex.dropFirst(), radix: 16) else {
            throw failure("color", "Missing resolved six-digit color for an insignia layer")
        }
        return Color(red: Double((rgb >> 16) & 255) / 255, green: Double((rgb >> 8) & 255) / 255, blue: Double(rgb & 255) / 255)
    }
}

private struct ShipyardEmblemLayer {
    let mask: CGImage
    let color: Color
}

private struct ShipyardEmblemShape: Shape {
    let shape: String
    func path(in rect: CGRect) -> Path {
        switch shape {
        case "circle": return Path(ellipseIn: rect)
        case "rounded_square": return Path(roundedRect: rect, cornerRadius: rect.width * 0.15)
        case "diamond", "hexagon":
            let points: [CGPoint] = shape == "diamond" ? [.init(x: 0.5, y: 0), .init(x: 1, y: 0.5), .init(x: 0.5, y: 1), .init(x: 0, y: 0.5)] :
                [.init(x: 0.25, y: 0), .init(x: 0.75, y: 0), .init(x: 1, y: 0.5), .init(x: 0.75, y: 1), .init(x: 0.25, y: 1), .init(x: 0, y: 0.5)]
            return Path { path in
                path.addLines(points.map { CGPoint(x: rect.minX + $0.x * rect.width, y: rect.minY + $0.y * rect.height) })
                path.closeSubpath()
            }
        default:
            return UnevenRoundedRectangle(topLeadingRadius: rect.width * 0.24, bottomLeadingRadius: rect.width * 0.42,
                                          bottomTrailingRadius: rect.width * 0.42, topTrailingRadius: rect.width * 0.24,
                                          style: .circular).path(in: rect)
        }
    }
}


/// Decorative thumbnail of the same authoritative texture stamped onto a hull.
struct ShipyardEmblemBadge: View {
    let emblem: JSONValue
    let size: CGFloat
    @EnvironmentObject private var game: GameStore
    @State private var image: CGImage?

    var body: some View {
        Group {
            if let image { Image(decorative: image, scale: 1).resizable().scaledToFit() }
            else { Color.clear }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
        .task(id: emblem) {
            image = nil
            do {
                let result = try await shipyardEmblemTexture(emblem, treatment: "full", game: game)
                try Task.checkCancellation()
                image = result
            } catch {
                guard !Task.isCancelled else { return }
                game.report(error, operation: "Display shipyard emblem thumbnail")
            }
        }
    }
}
