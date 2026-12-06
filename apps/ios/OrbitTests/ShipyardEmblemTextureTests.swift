import XCTest
import CoreGraphics
@testable import Orbit

@MainActor
final class ShipyardEmblemTextureTests: XCTestCase {
    private let mark = "/v1/media/insignias/test-mark/fixture.svg"
    private let decal = Data(#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="40" y="40" width="20" height="20" fill="white"/></svg>"#.utf8)

    func testProjectedSymbolAndNamedColorsAreComposedWithOptionalBacking() async throws {
        let emblem: JSONValue = ["recipe": ["shape": "circle", "foreground": "dye:ink", "background": "dye:plate"],
                                 "rendering": ["foreground": "#ff0000", "background": "#0000ff"],
                                 "asset_url": .string(mark)]
        let full = try await ShipyardEmblemTexture.make(emblem, treatment: "full") { path in
            XCTAssertEqual(path, self.mark)
            return self.decal
        }
        XCTAssertEqual(full.width, 512)
        XCTAssertEqual(full.height, 576)
        XCTAssertEqual(pixel(full, x: 256, y: 288), [255, 0, 0, 255])
        XCTAssertEqual(pixel(full, x: 128, y: 288), [0, 0, 255, 255])
        XCTAssertEqual(pixel(full, x: 0, y: 0)[3], 0)
        let layers = try await ShipyardEmblemTexture.make(emblem, treatment: "layers") { _ in self.decal }
        XCTAssertEqual(pixel(layers, x: 128, y: 288)[3], 0)
        XCTAssertEqual(pixel(layers, x: 256, y: 288), [255, 0, 0, 255])
    }

    func testMissingProjectedLayerFailsWithRecoverableSite() async {
        let emblem: JSONValue = ["recipe": ["background": "#102030", "shape": "diamond"],
                                 "layers": [["asset_url": .string(mark), "color": "#123456"]]]
        do {
            _ = try await ShipyardEmblemTexture.make(emblem, treatment: "full") { _ in Data() }
            XCTFail("An undecodable symbol must not silently substitute a different emblem.")
        } catch {
            XCTAssertEqual((error as? OrbitFailure)?.site, "ios.shipyard.preview.emblem.asset-format")
        }
    }

    private func pixel(_ image: CGImage, x: Int, y: Int) -> [UInt8] {
        var bytes = [UInt8](repeating: 0, count: 4)
        bytes.withUnsafeMutableBytes { buffer in
            guard let context = CGContext(data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                          space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue),
                  let sample = image.cropping(to: CGRect(x: x, y: y, width: 1, height: 1)) else { return }
            context.draw(sample, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        }
        return bytes
    }
}
