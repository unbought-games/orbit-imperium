import SwiftUI
import simd

/// Sample the two short curves when the label geometry changes. The shader
/// receives each segment's physical length so the pulse travels through the
/// junction continuously, even when one branch is longer than the other.
private struct WealthRoute {
    typealias Point = SIMD2<Float>
    let origin: Point
    let worldsEnd: Point
    let flightEnd: Point
    let radius: Float
    var segments: [Float] = []
    var length: Float = 0

    init(icon: CGRect, worlds: CGRect, flight: CGRect) {
        origin = Point(Float(icon.midX), Float(icon.midY))
        radius = Float(icon.width) / 2
        worldsEnd = Point(Float(worlds.minX) - 5, Float(worlds.midY))
        flightEnd = Point(Float(flight.minX) - 5, Float(flight.midY))
        let stacked = worlds.minY >= icon.maxY
        let direction: Point = stacked ? [0, 1] : [1, 0]
        let start = origin + direction * radius * 0.70
        let fork = stacked
            ? Point(start.x, min(worldsEnd.y - 7, start.y + 15))
            : Point(start.x + max(3, (worldsEnd.x - start.x) * 0.49), start.y)
        let trunk = append(start, fork, distance: 0)
        for end in [worldsEnd, flightEnd] {
            let bend = max(3, (end.x - fork.x) * 0.52)
            let c1 = fork + direction * (stacked ? max(2, (end.y - fork.y) * 0.85) : bend)
            let c2 = end - Point(bend, 0)
            var previous = fork
            var distance = trunk
            for step in 1...8 {
                let t = Float(step) / 8, u = 1 - t
                let next = u * u * u * fork + 3 * u * u * t * c1 + 3 * u * t * t * c2 + t * t * t * end
                distance = append(previous, next, distance: distance)
                previous = next
            }
            length = max(length, distance)
        }
    }

    private mutating func append(_ start: Point, _ end: Point, distance: Float) -> Float {
        let delta = end - start
        let len = simd_length(delta)
        guard len > 0.001 else { return distance }
        segments.append(contentsOf: [start.x, start.y, delta.x, delta.y, 1 / (len * len), distance, len])
        return distance + len
    }
}

struct WealthFlow: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase
    @State private var visible = false
    let resource: String
    let icon: CGRect
    let worlds: CGRect
    let flight: CGRect

    private var material: (color: Color, offset: Double) {
        switch resource {
        case "metal": (OrbitPalette.gold, 0)
        case "crystal": (OrbitPalette.ice, 0.34)
        default: (Color(red: 0.514, green: 0.769, blue: 0.690), 0.68)
        }
    }

    var body: some View {
        let route = WealthRoute(icon: icon, worlds: worlds, flight: flight)
        let material = material
        let animated = visible && !reduceMotion && scenePhase == .active
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !animated)) { timeline in
            let cycle = timeline.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 4.8) / 4.8
            Rectangle().fill(.white)
                .colorEffect(ShaderLibrary.wealthPulse(
                    .floatArray(route.segments), .float2(route.origin.x, route.origin.y), .float(route.radius),
                    .float2(route.worldsEnd.x, route.worldsEnd.y), .float2(route.flightEnd.x, route.flightEnd.y), .float(route.length),
                    .color(material.color), .float(animated ? Float((cycle + material.offset).truncatingRemainder(dividingBy: 1)) : -1)
                ))
        }
        .onGeometryChange(for: Bool.self) { geometry in
            geometry.bounds(of: .scrollView)?.intersects(CGRect(origin: .zero, size: geometry.size)) ?? true
        } action: { visible = $0 }
        .onDisappear { visible = false }
    }
}
