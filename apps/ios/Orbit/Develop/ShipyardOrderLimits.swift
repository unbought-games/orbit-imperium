import Foundation

enum ShipyardOrderLimits {
    /// The same inventory, resource and wire-time limits as the web Shipyard.
    /// An exact server quote for the resulting quantity is still required to order.
    static func maximum(quote: DevelopmentQuote?, snapshot: DevelopmentSnapshot) -> Int64 {
        guard let quote, quote.terms["type"] == "Manufacture", quote.terms["body"] == snapshot.body["id"],
              quote.terms["item"]["kind"] == "Ship",
              quote.blockers.allSatisfy({ $0["code"] == "InsufficientResources" }),
              let duration = quote.terms["unit_duration_ms"].intValue, duration > 0,
              let sampled = snapshot.view["sampled_at"].intValue else { return 0 }
        let terms = quote.terms
        let inventory = snapshot.body["inventories"].arrayValue.first { $0["item"] == terms["item"] }
        var existing = Int64(inventory?["count"].stringValue ?? "0") ?? Int64.max
        var start = sampled
        for batch in snapshot.view["progression"]["manufacturing"].arrayValue where batch["body"] == snapshot.body["id"] {
            start = max(start, batch["final_due_at"].intValue ?? sampled)
            if batch["item"] == terms["item"] {
                guard let remaining = batch["remaining"].stringValue.flatMap(Int64.init), remaining >= 0,
                      existing >= 0, existing <= Int64.max - remaining else { return 0 }
                existing += remaining
            }
        }
        let lastTimestamp = 9_007_199_254_740_991
        guard start >= 0, start <= lastTimestamp, existing >= 0 else { return 0 }
        var limit = min(Int64.max - existing, Int64((lastTimestamp - start) / duration))
        for resource in DevelopFormat.resources {
            guard let cost = terms["unit_cost"][resource].stringValue.flatMap(Int64.init), cost >= 0,
                  let funds = ColonyResourceReading.number(snapshot.body["amounts"][resource]), funds >= 0 else { return 0 }
            if cost > 0 {
                let spendable = NSDecimalNumber(decimal: min(funds, Decimal(Int64.max))).int64Value
                limit = min(limit, spendable / cost)
            }
        }
        return limit
    }
}
