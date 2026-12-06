import SwiftUI

/// Simplified bridge markings. Drawn on a 24-unit grid to hold their shape at tab size.
struct ShipyardDockMark: View {
    let destination: String

    var body: some View {
        Canvas { context, size in
            var c = context
            c.scaleBy(x: size.width / 24, y: size.height / 24)
            let ink = GraphicsContext.Shading.foreground
            let pen = StrokeStyle(lineWidth: 1.35, lineCap: .round, lineJoin: .round)
            func line(_ points: [CGPoint], closed: Bool = false) {
                var path = Path()
                path.addLines(points)
                if closed { path.closeSubpath() }
                c.stroke(path, with: ink, style: pen)
            }
            func ring(_ x: CGFloat, _ y: CGFloat, _ radius: CGFloat) {
                c.stroke(Path(ellipseIn: CGRect(x: x-radius, y: y-radius, width: radius*2, height: radius*2)),
                         with: ink, style: pen)
            }
            func points(_ coords: [(CGFloat, CGFloat)]) -> [CGPoint] { coords.map { CGPoint(x: $0.0,y: $0.1) } }
            switch destination {
            case "Empire":
                ring(12, 12, 6.2)
                c.translateBy(x: 12, y: 12); c.rotate(by: .degrees(-29))
                c.stroke(Path(ellipseIn: CGRect(x: -11, y: -3.8, width: 22, height: 7.6)), with: ink, style: pen)
            case "Develop":
                line(points([(2,20),(22,20),(19,17),(19,7),(5,7),(5,17),(2,20)]))
                line(points([(3,6),(7,3),(20,3),(21,7)]))
                line(points([(8,16),(11,13),(16,13),(14,16),(8,16)]))
                line(points([(14,7),(14,10),(12,11)]))
            case "Galaxy":
                ring(12, 12, 8.5); ring(12, 12, 4.5)
                line(points([(2,18),(22,6)]))
                c.fill(Path(ellipseIn: CGRect(x: 16, y: 4, width: 4, height: 4)), with: ink)
            case "Fleets":
                line(points([(3,15),(17,4),(13,13),(3,15)]))
                line(points([(7,19),(21,8),(17,17),(7,19)]))
                line(points([(5,17),(2,19)]))
            case "Inbox":
                line(points([(2,6),(22,6),(22,17),(19,20),(2,20)]), closed: true)
                line(points([(3,7),(12,14),(21,7)])); line(points([(9,4),(18,4)]))
            default:
                for y in [6,12,18] {
                    let h = CGFloat(y)
                    line(points([(3,h),(6,h)])); line(points([(9,h),(21,h)]))
                }
            }
        }.frame(width: 22, height: 22).accessibilityHidden(true)
    }
}
