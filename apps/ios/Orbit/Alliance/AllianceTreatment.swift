import SwiftUI

/// Paint the installed catalog treatment using its pattern, scale, angle, strength and period.
struct AllianceTreatment: View {
    let value: JSONValue
    let animated: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var pressed = false

    private var params: JSONValue { value["parameters"] }
    private var renderer: String { value.allianceText("renderer") }
    private var pattern: String { params.allianceText("pattern") }
    private func number(_ key: String, _ fallback: Double, _ limits: ClosedRange<Double>) -> Double {
        let numeric: Double?
        switch params[key] {
        case .int(let value): numeric = Double(value)
        case .decimal(let value): numeric = (value as NSDecimalNumber).doubleValue
        case .string(let value): numeric = Double(value)
        default: numeric = nil
        }
        return min(limits.upperBound, max(limits.lowerBound, numeric ?? fallback))
    }

    var body: some View {
        if value != .null && !pattern.isEmpty && pattern != "plain" {
            let moving = animated && !reduceMotion && (renderer == "light" || renderer == "interaction" && pressed)
            TimelineView(.animation(minimumInterval: 1/15, paused: !moving)) { time in
                let phase = moving ? sin(time.date.timeIntervalSinceReferenceDate * 2 * .pi / (number("duration_ms", 3000, 150...20000) / 1000)) : 0
                Canvas { context, size in paint(context, size: size, phase: phase) }
            }
            .opacity(number("strength", 0.4, 0...1))
            .blendMode(renderer == "surface" && !["gilded", "patina"].contains(pattern) ? .softLight : renderer == "light" ? .screen : .normal)
            .onLongPressGesture(minimumDuration: .infinity, pressing: { pressed = $0 }, perform: {})
            .allowsHitTesting(animated && !reduceMotion && renderer == "interaction").accessibilityHidden(true)
        }
    }

    private func paint(_ context: GraphicsContext, size: CGSize, phase: Double) {
        let rect = CGRect(origin: .zero, size: size)
        let diameter = max(size.width, size.height)
        guard diameter > 0 else { return }
        let center = CGPoint(x: size.width * (0.5 + phase * 0.12), y: size.height * 0.45)
        let angle = number("angle", 45, 0...360) * .pi / 180
        let step = number("scale", 8, 1...32)
        switch pattern {
        case "glitter", "hammered", "carbon", "stipple", "mosaic", "stardust", "confetti", "starfield", "constellation":
            let grid = max(3, step * 1.2)
            for x in stride(from: 0.0, to: size.width + grid, by: grid) {
                for y in stride(from: 0.0, to: size.height + grid, by: grid) {
                    let index = Int(x/grid) + Int(y/grid)
                    let spot = CGRect(x: x + (index.isMultiple(of: 2) ? 0 : grid*0.4), y: y + phase,
                                      width: pattern == "hammered" ? grid*0.55 : grid*0.22, height: pattern == "hammered" ? grid*0.55 : grid*0.22)
                    let tile = ["carbon","mosaic","confetti"].contains(pattern)
                    context.fill(tile ? Path(spot) : Path(ellipseIn: spot), with: .color(index.isMultiple(of: 2) ? .white : .black.opacity(0.6)))
                }
            }
        case "brushed", "etched", "crosshatch", "linen", "lenticular", "scan":
            func lines(_ rotation: Double) {
                var strokes = context
                strokes.translateBy(x: center.x, y: center.y)
                strokes.rotate(by: .radians(rotation))
                let pitch = pattern == "brushed" ? 3.0 : max(3, step)
                for y in stride(from: -diameter, through: diameter, by: pitch) {
                    var path = Path(); path.move(to: .init(x: -diameter, y: y)); path.addLine(to: .init(x: diameter, y: y))
                    strokes.stroke(path, with: .color(pattern == "scan" ? .cyan : .white.opacity(0.8)), lineWidth: 1)
                }
            }
            lines(angle)
            if pattern == "linen" || pattern == "crosshatch" { lines(angle + .pi/2) }
        case "relief", "contour", "oil", "ripple", "caustic", "portal":
            for radius in stride(from: max(1, step/2 + phase * 2), through: diameter*1.5, by: max(3, step)) {
                let ring = CGRect(x: center.x-radius, y: center.y-radius, width: radius*2, height: radius*2)
                let color: Color = pattern == "oil" ? .purple : pattern == "caustic" ? .cyan : .white
                context.stroke(Path(ellipseIn: ring), with: .color(color.opacity(0.85)), lineWidth: 1.3)
            }
        case "frost", "crystalline", "facets", "rays", "lightning", "corona", "orbit", "iris", "starburst", "obsidian":
            let color: Color = ["corona","orbit"].contains(pattern) ? .yellow : pattern == "facets" ? .purple : .white
            let colors: [Color] = [.clear, color, .clear, .black.opacity(0.3), .clear]
            context.fill(Path(rect), with: .conicGradient(Gradient(colors: Array(repeating: colors, count: 5).flatMap { $0 }),
                                                          center: center, angle: .radians(angle+phase)))
        case "pearl", "smoke", "pulse", "spotlight", "magnetic", "supernova", "parallax", "depth", "eclipse", "ceramic":
            let colors: [Color] = pattern == "supernova" ? [.white,.yellow,.purple,.clear] : pattern == "depth" ? [.clear,.black] : [.white,.clear,.black.opacity(0.3)]
            context.fill(Path(rect), with: .radialGradient(Gradient(colors: colors), center: center, startRadius: 0, endRadius: diameter*0.75))
        default:
            let colors: [Color]
            switch pattern {
            case "gilded", "comet": colors = [.yellow,.clear,.white,.yellow.opacity(0.5)]
            case "prism", "rainbow", "aurora": colors = [.pink,.yellow,.mint,.cyan,.purple]
            case "patina": colors = [.green,.clear,.brown]
            case "foil", "focus-trace", "bevel": colors = [.white,.black.opacity(0.5),.white,.clear]
            default: colors = [.clear,.white.opacity(0.9),.clear,.black.opacity(0.3)]
            }
            let delta = CGPoint(x: cos(angle)*diameter/2,y: sin(angle)*diameter/2)
            context.fill(Path(rect), with: .linearGradient(Gradient(colors: colors),
                startPoint: .init(x: center.x-delta.x,y: center.y-delta.y), endPoint: .init(x: center.x+delta.x,y: center.y+delta.y)))
        }
    }
}
