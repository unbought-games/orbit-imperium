import Foundation

extension ReportObservation {
    func detection(_ risk: JSONValue) -> [ReportFact] {
        let result: String
        switch risk["detected"].boolValue {
        case true: result = "Detected · combat resolved"
        case false: result = "Undetected"
        case nil: result = "Unknown"
        }
        var chance = Self.percent(risk["probability_ppm"])
        if let ppm = risk["probability_ppm"].intValue { chance += " (\(ppm.formatted()) ppm)" }
        return [.value("Detection chance", chance), .value("Outcome", result)]
    }

    var espionageSections: [ReportSection] {
        let p = payload, target = p["target"]
        var identity = [self.identity("Player", target["owner"])]
        identity += Self.location([target["name"].stringValue, target["kind"].stringValue].compactMap { $0 }.joined(separator: " · "), target["coordinates"], target["kind"])
        var sections = [ReportSection("Target", identity)]
        for (key, title) in [("resources","Resources"),("fleet","Stationed ships"),("defenses","Defenses"),("buildings","Buildings"),("research","Research")] {
            let obs = p[key], value = obs["value"]
            let facts: [ReportFact]
            if obs["visibility"] != "Known" {
                facts = [.note("Unknown · this observation did not reveal this section.")]
            } else {
                switch key {
                case "resources": facts = Self.resources(value)
                case "buildings", "research": facts = levels(value, research: key == "research", planet: target["kind"] == "Planet")
                default: facts = Self.units(value, empty: "No \(title.lowercased())")
                }
            }
            sections.append(.init(title, facts))
        }
        let activity = p["activity"]
        let activityLabel = activity["type"] == "Minutes" ? "\(Self.count(activity["minutes"])) minutes" : Self.name(activity["type"])
        sections.append(.init("Contact", [.value("Activity before contact", activityLabel)] + detection(p["counterespionage"])))
        return sections
    }

    private func levels(_ value: JSONValue, research: Bool, planet: Bool) -> [ReportFact] {
        let groups = research ? [
            ("Combat and espionage", ["WeaponsTechnology","ShieldingTechnology","ArmourTechnology","EspionageTechnology"]),
            ("Drive research", ["CombustionDrive","ImpulseDrive","HyperspaceDrive"]),
            ("Basic research", ["EnergyTechnology","LaserTechnology","IonTechnology","HyperspaceTechnology","PlasmaTechnology"]),
            ("Advanced research", ["ComputerTechnology","Astrophysics","IntergalacticResearchNetwork","GravitonTechnology"])
        ] : [
            ("Mines", ["MetalMine","CrystalMine","DeuteriumSynthesizer"]), ("Power", ["SolarPlant","FusionReactor"]),
            ("Storage", ["MetalStorage","CrystalStorage","DeuteriumTank"]), ("Production", ["RoboticsFactory","NaniteFactory"]),
            ("Infrastructure", ["Shipyard","ResearchLab"]), ("Facilities", ["Terraformer","MissileSilo","AllianceDepot","LunarBase","SensorPhalanx","JumpGate"])
        ]
        var remaining = value.objectValue
        if planet && !research { for key in ["LunarBase","SensorPhalanx","JumpGate"] { remaining.removeValue(forKey: key) } }
        var result: [ReportFact] = []
        for (title, keys) in groups + [(research ? "Other research" : "Other buildings", remaining.keys.sorted())] {
            let rows: [ReportFact] = keys.compactMap { key in
                guard let n = remaining.removeValue(forKey: key) else { return nil }
                return .value(DevelopFormat.label(key), "Level \(Self.count(n))")
            }
            if !rows.isEmpty { result.append(.disclosure(title, rows)) }
        }
        return result.isEmpty ? [.note(research ? "No research" : "No buildings")] : result
    }

    var phalanxSections: [ReportSection] {
        let r = payload["observation"]["report"]
        func endpoint(_ name: String, _ e: JSONValue) -> [ReportFact] {
            Self.location(name + " · " + Self.name(e["kind"]), e["coordinates"], e["kind"])
        }
        let info = endpoint("Source", r["source"]) + endpoint("Target", r["target"]) +
            [.value("Observed", Self.date(r["at"])),
             .note("Deadlines and ship counts reflect this saved scan. A new observation requires a paid scan in Galaxy.")]
        let movements = r["rows"].arrayValue.map { row -> ReportFact in
            let fleet = row["kind"] == "Fleet", route = row["endpoints"], deadline = row["deadline"]
            let title = fleet ? "\(Self.name(row["mission"])) · \(Self.name(row["phase"])) · \(row["owner"]["name"].stringValue ?? "Unknown player")" :
                "Missiles · \(row["attacker"]["name"].stringValue ?? "Unknown player")"
            var facts: [ReportFact] = fleet ? endpoint("From", route["effective_origin"]) + endpoint("To", route["effective_destination"]) +
                endpoint("Original origin", route["original_origin"]) + endpoint("Original destination", route["original_destination"]) :
                Self.location("From", row["source"]) + endpoint("To", row["target"])
            facts.append(.value(deadline["kind"] == "HoldEnd" ? "Hold ends" : Self.name(deadline["kind"]), Self.date(deadline["at"])))
            facts += fleet ? Self.units(row["ships"]) : [.value("Interplanetary missiles", Self.count(row["count"]))]
            return .disclosure(title, facts)
        }
        return [.init("Historical observation", info), .init("Scan cost", [.resource("deuterium", Self.count(r["cost"], scale: 6))]), .init("Visible movements", movements.isEmpty ? [.note("No visible movements were observed.")] : movements)]
    }

    var siteSections: [ReportSection] {
        let p = payload, battle = p["battle"]
        let outcome = ["AttackerVictory":"Attack successful","DefenderVictory":"Defenders held","MutualDestruction":"All ships destroyed","Draw":"Combat ended in a draw"]
        let siteTitle = site["title"].stringValue ?? "Personal introductory site"
        let retired = site["site"]["retired"] == true ? " · Opportunity ended" : ""
        var rows = [ReportSection(outcome[battle["outcome"].stringValue ?? ""] ?? "Encounter", [
            .note("\(siteTitle) · \(FleetAddress(p["coordinates"])?.display ?? "Unknown position")\(retired)")])]
        for (title, field, npc) in [("Your survivors","survivors",false),("Your losses","gross_losses",false),("NPC losses","gross_losses",true),("NPC survivors","survivors",true)] {
            let stacks = battle[field].arrayValue.filter { npc ? $0["owner"]["Npc"] != .null : $0["owner"]["Player"].stringValue == viewer }.flatMap { $0["units"].arrayValue }
            rows.append(.init(title, Self.units(.array(stacks))))
        }
        rows += [.init("Stockpile loot loaded", Self.resources(p["loot"]) + [.note("Loot reaches the return destination with the surviving ships. Directive rewards are credited separately.")]),
                 .init("Total cargo at contact", Self.resources(p["cargo"])),
                 .init("Debris created", Self.resources(p["debris"]) + [.note(p["debris_policy"] == "RetainedSiteLocal" ? "This debris remains at the site as report history. It cannot be harvested." : "This encounter retains no collectible debris.")])]
        let rounds = battle["rounds"].arrayValue.map { round -> ReportFact in
            let facts = round["end"].arrayValue.flatMap { force in
                [ReportFact.heading(force["owner"]["Npc"] != .null ? "NPC force" : "Attacking fleet")] + Self.units(force["units"])
            }
            return .disclosure("Round \(Self.count(round["number"]))", facts)
        }
        rows.append(.init("Combat record", rounds.isEmpty ? [.note("No rounds recorded.")] : rounds))
        return rows
    }

    var colonyLossSections: [ReportSection] {
        let p = payload
        switch kind {
        case "PlanetAbandoned":
            let event = p["abandonment"]
            let notice: [ReportFact] = [.note("Listed assets were permanently lost without refund. Completed research survives."), .value("Position available again", Self.date(event["release_at"]))]
            return [.init("Abandonment", notice)] + event["losses"].arrayValue.map(loss)
        case "MoonDestroyed":
            return [.init("After combat", [.note("Your \(Self.count(p["diameter_km"])) km moon was destroyed.")]), loss(p["losses"])]
        case "MoonCreated":
            return [.init("New moon", Self.location("Location", p["coordinates"], "Moon") +
                          [.value("Diameter", "\(Self.count(p["diameter_km"])) km"), .value("Fields", "1"),
                           .note("The debris remains available to recycle. You can send ships and resources to the new moon.")])]
        default:
            var facts = Self.location("Destroyed moon", p["coordinates"], "Moon") + [.value("Mission", Self.name(p["mission"]))]
            if p["home_redirected"] == true { facts.append(.note("Your fleet will return to the parent planet.")) }
            if p["destination_redirected"] == true { facts.append(.note("Your fleet will arrive at the parent planet.")) }
            if kind == "MoonTargetLost" { facts.append(.note("The fleet will reach the former moon’s position and return without engaging.")) }
            let deadline = p["leg"] == "Returning" ? "Return" : p["leg"] == "Holding" ? "Hold ends" : "Arrival"
            facts.append(.value(deadline, Self.date(p["due_at"])))
            return [.init("Flight change", facts)]
        }
    }
    private func loss(_ body: JSONValue) -> ReportSection {
        var facts = Self.location(Self.name(body["kind"]), body["coordinates"], body["kind"]) + Self.resources(body["resources"])
        var assets = body["buildings"].objectValue.sorted(by: { $0.key < $1.key }).compactMap { (key, value) -> ReportFact? in
            guard let level = value.intValue, level > 0 else { return nil }
            return .value(DevelopFormat.label(key), "Level \(level)")
        }
        if !body["inventory"].arrayValue.isEmpty { assets += Self.units(body["inventory"]) }
        facts.append(.disclosure("Buildings and stationed units", assets.isEmpty ? [.note("None")] : assets))
        let works = body["construction"].arrayValue + body["manufacturing"].arrayValue
        for work in works {
            facts.append(.disclosure("Unfinished · \(Self.count(work["quantity"])) × \(Self.name(work["item"]))", Self.resources(work["paid"])))
        }
        return .init(body["name"].stringValue ?? Self.name(body["kind"]), facts)
    }
}
