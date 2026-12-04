import Foundation

enum FleetQuote {
    /// The server may sort stacks and compute only the cargo left to fill at departure.
    static func matches(_ quote: JSONValue, intent: JSONValue, profile: JSONValue) -> Bool {
        let confirmed = quote["intent"]
        guard profile != .null, quote["profile_hash"] == profile,
              let hash = quote["terms_hash"].stringValue, hash.count == 64,
              hash.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
              let duration = quote["duration_ms"].intValue, (0...9_007_199_254_740_991).contains(duration),
              quote["maximum_payload"].stringValue != nil, quote["fuel"].stringValue != nil else { return false }
        var expected = intent.objectValue
        var actual = confirmed.objectValue
        func sorted(_ manifest: JSONValue) -> JSONValue {
            .array(manifest.arrayValue.sorted { ($0["ship_type"].stringValue ?? "") < ($1["ship_type"].stringValue ?? "") })
        }
        expected["ships"] = sorted(intent["ships"])
        actual["ships"] = sorted(confirmed["ships"])
        if intent["cargo_fill"] != .null {
            let flexible = Set(intent["cargo_fill"]["groups"].arrayValue.flatMap { $0.arrayValue.compactMap(\.stringValue) })
            for key in FleetOrders.resources {
                guard let raw = confirmed["cargo"][key].stringValue, let result = Int64(raw), result >= 0, result % 1_000_000 == 0,
                      let minimumRaw = intent["cargo"][key].stringValue, let minimum = Int64(minimumRaw) else { return false }
                if flexible.contains(key.capitalized) ? result < minimum : result != minimum { return false }
            }
            expected["cargo"] = confirmed["cargo"]
        }
        return expected == actual
    }
}
