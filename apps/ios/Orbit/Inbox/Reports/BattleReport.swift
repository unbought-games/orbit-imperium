import Foundation

/// Report quantities can contain 78 decimal digits, including in combined round damage.
enum ReportInteger {
    static func combine(_ a: String?, _ b: String?, subtract: Bool = false) -> String? {
        guard let a, let b, !a.isEmpty, !b.isEmpty,
              a.utf8.allSatisfy({ (48...57).contains($0) }), b.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        let left = Array(a.utf8.reversed()), right = Array(b.utf8.reversed())
        var carry = 0, digits: [UInt8] = []
        for i in 0..<max(left.count, right.count) {
            let lhs = i < left.count ? Int(left[i]) - 48 : 0
            let rhs = i < right.count ? Int(right[i]) - 48 : 0
            let n = lhs + (subtract ? -rhs : rhs) + carry
            digits.append(UInt8((n + 10) % 10 + 48))
            carry = n < 0 ? -1 : n / 10
        }
        if carry < 0 { return nil }
        if carry > 0 { digits.append(UInt8(carry + 48)) }
        while digits.count > 1 && digits.last == 48 { digits.removeLast() }
        return String(decoding: digits.reversed(), as: UTF8.self)
    }
    static func total(_ values: [String?]) -> String? {
        values.reduce(Optional("0")) { combine($0, $1) }
    }
}

struct CombatReportLead {
    let outcome: String
    let perspective: String
    let target: String
    let address: FleetAddress?
    let kind: FleetTarget.Kind
    let explanation: String?
    let returnNote: String?
}

struct ReportUnitResult {
    let unit: JSONValue
    let start, finish, destroyed, recovered, permanent: String?
}

extension ReportObservation {
    static func sameForce(_ a: JSONValue, _ b: JSONValue) -> Bool {
        a["owner"] == b["owner"] && a["side"] == b["side"] && a["origin"] == b["origin"]
    }
    static func forceRows(_ initial: JSONValue, end: JSONValue, recovery: JSONValue) -> [ReportUnitResult] {
        let survivors = end.arrayValue.first { sameForce(initial, $0) }
        let restored = recovery.arrayValue.first { sameForce(initial, $0) }
        func count(_ set: JSONValue?, _ key: JSONValue) -> String? {
            guard let set, case .array(let units) = set["units"] else { return nil }
            guard let item = units.first(where: { $0["item"] == key }) else { return "0" }
            return item["count"].stringValue
        }
        return initial["units"].arrayValue.map { stack in
            let key = stack["item"], start = stack["count"].stringValue
            let finish = count(survivors, key)
            let recovered = restored == nil && recovery != .null ? "0" : count(restored, key)
            let destroyed = ReportInteger.combine(start, finish, subtract: true)
            return .init(unit: key, start: start, finish: finish, destroyed: destroyed, recovered: recovered,
                         permanent: ReportInteger.combine(destroyed, recovered, subtract: true))
        }
    }
    var combatOutcome: String {
        let own = Set(payload["participants"].arrayValue.filter { $0["owner"].stringValue == viewer }.compactMap { $0["side"].stringValue })
        switch payload["outcome"] {
        case "AttackerVictory", "DefenderVictory":
            let winner = payload["outcome"] == "AttackerVictory" ? "Attacker" : "Defender"
            if own.count == 1 { return own.contains(winner) ? "Victory" : "Defeat" }
            return "\(winner) victory"
        case "Draw": return "Draw"
        case "MutualDestruction": return "Mutual destruction"
        default: return "Outcome unavailable"
        }
    }
    var combatSections: [ReportSection] {
        let p = payload
        let rounds = p["rounds"].arrayValue, forces = p["participants"].arrayValue
        let own = Set(forces.filter { $0["owner"].stringValue == viewer }.compactMap { $0["side"].stringValue })
        let outcomeReason = ["Draw":"Both sides still had units when combat ended.", "MutualDestruction":"Neither side had units left.",
                             "AttackerVictory":"The defending force was destroyed.", "DefenderVictory":"The attacking fleet was destroyed."]
        let role = own.count == 1 ? own.first : (own.count > 1 ? "Both sides" : nil)
        let perspective = [role, "\(rounds.count) \(rounds.count == 1 ? "round" : "rounds")"].compactMap { $0 }.joined(separator: " · ")
        let returnNote: String?
        if p["return_at"].intValue != nil { returnNote = "Survivors return \(Self.date(p["return_at"]))." }
        else if p.objectValue["return_at"] == .null || p["own_returns"] == [] { returnNote = "No surviving return fleet." }
        else { returnNote = nil }
        let lead = CombatReportLead(outcome: combatOutcome, perspective: perspective, target: p["target_name"].stringValue ?? Self.name(p["target_kind"], fallback: "Target"),
                                    address: FleetAddress(p["target"]), kind: p["target_kind"] == "Moon" ? .moon : .planet,
                                    explanation: outcomeReason[p["outcome"].stringValue ?? ""], returnNote: returnNote)
        var summary: [ReportFact] = [.combatLead(lead)]
        if p["mission"] == "Espionage" { summary.append(.note("Detection during espionage triggered combat. No loot is taken.")) }
        var sections = [ReportSection(combatOutcome, summary)]
        for fleet in p["own_returns"].arrayValue {
            let facts = Self.location("Returning to", fleet["origin"]) + [.value("Arrival", Self.date(fleet["return_at"]))] + Self.resources(fleet["loot"])
            sections.append(.init("Returning fleet and loot", facts))
        }
        if p["mission"] == "DestroyMoon" || p["moon_destruction"] != .null {
            let m = p["moon_destruction"]
            let facts: [ReportFact] = m == .null ? [.note("A victory and a surviving Dreadnought were needed to attempt destruction.")] :
                [.value("Moon diameter", Self.count(m["diameter_km"]) + " km"), .value("Surviving Dreadnoughts", Self.count(m["surviving_dreadnoughts"])),
                 .value("Destruction chance", Self.percent(m["moon_chance_ppm"])), .value("Fleet loss chance", Self.percent(m["fleet_loss_ppm"])),
                 .note(m["fleet_lost"] == true ? "The attacking fleet was lost with its escorts, cargo and loot." : "The survivors escaped with their cargo and loot.")]
            sections.append(.init(m["moon_destroyed"] == true ? "Moon destroyed" : "Moon survived", facts))
        }
        let moon = p["moon_creation"]
        if moon["chance_percent"] != .null {
            let result = moon["diameter_km"] == .null ? "No moon formed." : "A \(Self.count(moon["diameter_km"])) km moon formed. The debris remains available to recycle."
            sections.append(.init("Moon creation", [.value("Chance", "\(Self.count(moon["chance_percent"]))%"), .note(result)]))
        }
        if p["outcome"] == "AttackerVictory" && Self.positive(p["loot"]) { sections.append(.init("Loot", Self.resources(p["loot"]))) }
        if p["debris"] != .null { sections.append(.init("Debris created", Self.resources(p["debris"], debris: true))) }
        if Self.positive(p["own_cargo_loss"]) { sections.append(.init("Your cargo lost", Self.resources(p["own_cargo_loss"]))) }
        let note = p["mission"] == "DestroyMoon" ? "Counts reflect combat before the destruction attempt." : "Permanent losses exclude recovered defenses."
        var detail: [ReportFact] = [.note(note)]
        for force in forces {
            let results = Self.forceRows(force, end: p["survivors"], recovery: p["recovered"])
            let info = [identity("Empire", force["owner"])] + locationAndTech(force) + unitResults(results, settled: true, defender: force["side"] == "Defender")
            detail.append(.disclosure(forceTitle(force), info))
        }
        sections.append(.init("Forces and losses", detail))
        let history = rounds.map { round -> ReportFact in
            var facts: [ReportFact] = []
            if round["fire"] == .null {
                facts = [.note("This older report recorded fire for both sides combined.")] + fireFacts(round)
            }
            for force in round["start"].arrayValue {
                facts.append(.heading(forceTitle(force)))
                if let fire = round["fire"].arrayValue.first(where: { Self.sameForce(force, $0) }) { facts += fireFacts(fire) }
                else if round["fire"] != .null { facts.append(.note("Damage was not recorded for this participant.")) }
                facts += unitResults(Self.forceRows(force, end: round["end"], recovery: .null), settled: false, defender: force["side"] == "Defender")
            }
            return .disclosure("Round \(Self.count(round["number"]))", facts)
        }
        sections.append(.init("Combat rounds", history.isEmpty ? [.note("No combat rounds recorded.")] : history))
        sections.append(.init("", [.disclosure("How to read this battle", [
            .note("Every unit present at the start of a round gets to fire. Targets are random and rapid fire can add shots."),
            .note("Shields recharge each round. Hull damage carries over. Very weak hits can bounce off shields."),
            .note("A surviving unit at 70% hull or less can explode after a hit. Its explosion chance equals the percentage of hull already lost. Hull damage excludes the hull left when it explodes."),
            .note("Destroyed defenses can be restored after combat. Ships do not recover.")])]))
        return sections
    }
    private func forceTitle(_ force: JSONValue) -> String { "\(Self.name(force["side"])) · \(player(force["owner"]))" }
    private func locationAndTech(_ f: JSONValue) -> [ReportFact] {
        let place = f["location"], defending = f["side"] == "Defender"
        let fallback = place == .null && defending
        let name = fallback ? payload["target_name"] : place["name"]
        let coords = fallback ? payload["target"] : place["coordinates"]
        let kind = fallback ? payload["target_kind"] : place["kind"]
        let title = name.stringValue ?? (defending ? "Location" : "Origin")
        var rows = Self.location(title, coords, kind)
        if rows.isEmpty { rows.append(.value(defending ? "Location" : "Origin", name.stringValue ?? "Not recorded")) }
        let tech = f["technology"].arrayValue
        if tech.count == 3 { rows.append(.value("Technology", "Weapons \(Self.count(tech[0])) · Shields \(Self.count(tech[1])) · Armour \(Self.count(tech[2]))")) }
        else { rows.append(.note("Technology levels were not recorded.")) }
        return rows
    }
    private func unitResults(_ units: [ReportUnitResult], settled: Bool, defender: Bool) -> [ReportFact] {
        guard !units.isEmpty else { return [.note("No units.")] }
        func display(_ s: String?) -> String { Self.count(s.map(JSONValue.string) ?? .null) }
        let totals = settled ? units.map(\.permanent) : units.map(\.destroyed)
        var facts: [ReportFact] = [.value("Start → survived", "\(display(ReportInteger.total(units.map(\.start)))) → \(display(ReportInteger.total(units.map(\.finish))))"),
                                   .value(settled ? "Permanently lost" : "Destroyed", display(ReportInteger.total(totals)))]
        let groups = defender ? ["Ship","Defense","Other"] : ["All"]
        for group in groups {
            let rows = units.filter { row in
                let kind = row.unit["kind"].stringValue
                return group == "All" || group == kind || (group == "Other" && kind != "Ship" && kind != "Defense")
            }
            if defender && !rows.isEmpty { facts.append(.heading(["Ship":"Ships","Defense":"Defenses","Other":"Other units"][group]!)) }
            for row in rows {
                var outcome = "Start \(display(row.start)) · Survived \(display(row.finish))"
                if settled && row.unit["kind"] == "Defense" { outcome += " · Recovered \(display(row.recovered))" }
                outcome += settled ? " · Lost \(display(row.permanent))" : " · Destroyed \(display(row.destroyed))"
                facts.append(.value(Self.name(row.unit["id"]), outcome))
            }
        }
        return facts
    }
    private func fireFacts(_ fire: JSONValue) -> [ReportFact] {
        [("Shots fired","shots",0),("Attack power","raw_attack_ticks",5),("Shield damage","shield_removed_ticks",5),
         ("Hull damage","hull_removed_ticks",5),("Explosions caused","explosions",0)].map { .value($0.0, Self.count(fire[$0.1], scale: $0.2)) }
    }
}
