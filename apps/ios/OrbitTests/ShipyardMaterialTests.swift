import XCTest
import simd
@testable import Orbit

final class ShipyardMaterialTests: XCTestCase {
    func testDecalProjectionAnchorsFourCornersOnAnObliqueHull() throws {
        let quad: [[Float]] = [[903,529],[997,491],[997,576],[903,614]]
        let matrix = try ShipyardMaterialSpec.projection(quad)
        for (point, expected) in zip(quad, [SIMD2<Float>(0,0), SIMD2(1,0), SIMD2(1,1), SIMD2(0,1)]) {
            let v = matrix * SIMD3<Float>(point[0], point[1], 1)
            XCTAssertEqual(v.x / v.z, expected.x, accuracy: 0.00001)
            XCTAssertEqual(v.y / v.z, expected.y, accuracy: 0.00001)
        }
        XCTAssertThrowsError(try ShipyardMaterialSpec.projection([[0,0],[1,1],[2,2],[3,3]]))
    }

    func testNeutralMidtoneIsConvertedFromSRGBToLinearLight() throws {
        let color = try ShipyardMaterialSpec.linearColor("#808080")
        XCTAssertEqual(color.x, 0.21586, accuracy: 0.00001)
        XCTAssertEqual(color.x, color.y)
        XCTAssertThrowsError(try ShipyardMaterialSpec.linearColor("steel"))
    }
}
