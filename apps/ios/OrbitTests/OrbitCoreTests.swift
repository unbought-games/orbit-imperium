import XCTest
@testable import Orbit

final class OrbitCoreTests: XCTestCase {
    private let binding: JSONValue = [
        "account": "10000000-0000-4000-8000-000000000001", "player": "10000000-0000-4000-8000-000000000002",
        "universe": "10000000-0000-4000-8000-000000000003", "epoch": "10000000-0000-4000-8000-000000000004",
        "new_server_field": ["enabled": true]
    ]

    func testOriginalCommandSurvivesProcessRestartWithoutLosingQuantityOrIdentity() throws {
        let player = try PlayerBinding(binding)
        let when = Date(timeIntervalSince1970: 1_800_000_000)
        let action: JSONValue = ["type": "Manufacture", "quantity": "100000000000000000001"]
        let order = SavedOrder(command: action, origin: "home", binding: player, now: when)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        try OrderJournal(binding: player, directory: folder).save(order)
        let nextLaunch = try OrderJournal(binding: player, directory: folder)
        let restored = try XCTUnwrap(nextLaunch.load())
        XCTAssertEqual(restored, order)
        XCTAssertEqual(restored.payload["gameplay"]["command"]["quantity"], "100000000000000000001")
        XCTAssertEqual(restored.payload["presence"]["command"]["action"]["paired_command_id"], .string(order.id))
        XCTAssertNotEqual(restored.payload["presence"]["command_id"].stringValue, order.id)
        let encodedMillis = String(order.id.prefix(8)) + String(order.id.dropFirst(9).prefix(4))
        XCTAssertEqual(encodedMillis, "01a3185c5000")
        XCTAssertEqual(Array(order.id)[14], "7")
        XCTAssertNil(restored.binding.objectValue["new_server_field"])
        XCTAssertTrue(restored.mayReplay(serverMilliseconds: 1_800_000_899_999))
        XCTAssertFalse(restored.mayReplay(serverMilliseconds: 1_800_000_900_000))
        XCTAssertFalse(restored.mayReplay(serverMilliseconds: 1_799_999_969_999))
        try nextLaunch.clear()
        XCTAssertNil(try nextLaunch.load())
    }

    func testUnknownResponseFieldsAndResourceStrings() throws {
        let json = Data(#"{"metal":"18446744073709551616000000","new_field":{"data":[null,true,1.5]}}"#.utf8)
        let value = try JSONDecoder().decode(JSONValue.self, from: json)
        XCTAssertEqual(value["metal"].stringValue, "18446744073709551616000000")
        XCTAssertEqual(value["new_field"]["data"].arrayValue.count, 3)
        XCTAssertEqual(ColonyLabel.balance(.string("999999")), "0")
        XCTAssertEqual(ColonyLabel.balance(.string("1000000")), "1")
        XCTAssertEqual(ColonyLabel.balance(.string("10490000000")), "10.4K")
    }

    func testSignInCallbackMustMatchSingleStateAndFixedRedirect() throws {
        let signIn = try NativeSignInAttempt()
        XCTAssertNotEqual(signIn.state, signIn.verifier)
        XCTAssertEqual(signIn.verifier.count, 43)
        let url = "orbitimperium://auth/callback?state=\(signIn.state)&code=one"
        XCTAssertEqual(try signIn.code(from: XCTUnwrap(URL(string: url))), "one")
        for bad in [url + "&code=two", url + "&state=\(signIn.state)", url.replacingOccurrences(of: "://auth/", with: "://elsewhere/"),
                    url.replacingOccurrences(of: signIn.state, with: "old"), url.replacingOccurrences(of: "callback?", with: "different?")] {
            XCTAssertThrowsError(try signIn.code(from: XCTUnwrap(URL(string: bad))))
        }
    }
}
