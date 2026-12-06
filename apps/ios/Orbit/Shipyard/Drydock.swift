import SwiftUI

/// The frame, artwork and painted controls share the same two opposing mitres.
struct ShipyardPlate: Shape {
    var cut: CGFloat = 8

    func path(in rect: CGRect) -> Path {
        let c = min(cut, rect.width / 2, rect.height / 2)
        return Path { path in
            path.move(to: CGPoint(x: rect.minX + c, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - c))
            path.addLine(to: CGPoint(x: rect.maxX - c, y: rect.maxY))
            path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
            path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + c))
            path.closeSubpath()
        }
    }
}

struct ShipyardButtonStyle: ButtonStyle {
    var primary = false
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        let bright = primary && enabled
        configuration.label
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(bright ? Color(red: 0.09, green: 0.075, blue: 0.05) : enabled ? Color.white : OrbitPalette.muted)
            .padding(.horizontal, 13).frame(minHeight: 44)
            .background {
                ShipyardPlate().fill(LinearGradient(colors: bright
                    ? [Color(red: 0.98, green: 0.90, blue: 0.72), OrbitPalette.gold, Color(red: 0.71, green: 0.58, blue: 0.37)]
                    : [OrbitPalette.panel, OrbitPalette.background], startPoint: .topLeading, endPoint: .bottomTrailing))
            }
            .overlay { ShipyardPlate().stroke(bright ? Color.white.opacity(0.7) : OrbitPalette.gold.opacity(enabled ? 0.50 : 0.16), lineWidth: 1) }
            .contentShape(Rectangle()).brightness(configuration.isPressed ? -0.1 : 0)
    }
}

struct ShipyardBackButton: View {
    let title: String
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: "chevron.backward").font(.caption.weight(.semibold))
                Text(title).font(.subheadline.weight(.medium))
            }.foregroundStyle(OrbitPalette.ice).frame(minHeight: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).accessibilityLabel("Back to \(title)")
    }
}

struct ShipyardStage<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.accessibilityReduceMotion) private var reducedMotion
    @State private var docked = false

    var body: some View {
        GeometryReader { geometry in
            ZStack {
                Image("ShipyardDrydock").resizable().scaledToFill().accessibilityHidden(true)
                    .frame(width: geometry.size.width, height: geometry.size.height).clipped()
                LinearGradient(colors: [.clear, Color.black.opacity(0.32)], startPoint: .top, endPoint: .bottom)
                Ellipse().fill(Color.black.opacity(0.8))
                    .frame(width: geometry.size.width * 0.58, height: geometry.size.height * 0.11)
                    .blur(radius: 8).offset(y: geometry.size.height * 0.29)
                content
                    .padding(.horizontal, geometry.size.width * 0.055)
                    .padding(.vertical, geometry.size.height * 0.035)
                    .shadow(color: .black.opacity(0.44), radius: 3, y: 4)
                    .offset(y: docked || reducedMotion ? 0 : -7)
                VStack { Rectangle().fill(OrbitPalette.gold.opacity(0.44)).frame(height: 1); Spacer()
                    Rectangle().fill(OrbitPalette.gold.opacity(0.48)).frame(height: 1) }.allowsHitTesting(false)
            }.frame(width: geometry.size.width,height: geometry.size.height).clipped()
        }
        .onAppear { withAnimation(reducedMotion ? nil : .easeOut(duration: 0.55)) { docked = true } }
    }
}

struct ShipyardHull: View {
    let itemID: String
    var artworkURL: URL? = nil
    @EnvironmentObject private var game: GameStore
    @State private var equipped: UIImage?
    @State private var loadedURL: URL?

    var body: some View {
        Group {
            if let equipped, loadedURL == artworkURL {
                Image(uiImage: equipped).resizable().scaledToFit()
            } else if let bundled = UIImage(named: "Hull" + itemID) {
                Image(uiImage: bundled).resizable().scaledToFit()
            } else {
                let slug = DevelopFormat.label(itemID).lowercased().replacingOccurrences(of: " ", with: "-")
                AsyncImage(url: game.baseURL.appendingPathComponent("art/atlas/objects/\(slug)-640.webp")) { image in
                    image.resizable().scaledToFit()
                } placeholder: { Color.clear }
            }
        }.accessibilityHidden(true)
        .task(id: artworkURL) {
            equipped = nil
            guard let url = artworkURL, url.scheme == game.baseURL.scheme, url.host == game.baseURL.host,
                  url.port == game.baseURL.port, url.path.hasPrefix("/v1/"),
                  let components = URLComponents(url: url, resolvingAgainstBaseURL: false),
                  let data = try? await game.requestBytes(url.path, query: components.queryItems ?? []),
                  !Task.isCancelled else { return }
            equipped = UIImage(data: data)
            loadedURL = url
        }
    }
}
