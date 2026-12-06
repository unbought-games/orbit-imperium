import SwiftUI

private struct OrderInspection: Equatable {
    let binding: JSONValue
    let request: JSONValue?
    let revision: String
    let retry: Int
}

struct DevelopmentOrder: View {
    @EnvironmentObject private var game: GameStore
    @FocusState private var editingQuantity: Bool
    @State private var quantity = "1"
    @State private var quote: DevelopmentQuote?
    @State private var inspected: OrderInspection?
    @State private var failed = false
    @State private var retry = 0
    @State private var submitting = false
    @State private var confirmation: DevelopmentConfirmation?
    let area: DevelopmentArea
    let itemID: String
    var shipyardEmbedded = false
    var shipyardBack: (() -> Void)?

    private var snapshot: DevelopmentSnapshot { .init(view: game.overview, body: game.selectedBody) }
    private var item: DevelopmentItem? { snapshot.catalog(area).first { $0.id == itemID } }
    private var inspection: OrderInspection {
        let available = item.map {
            $0.entry["enabled"] == true && $0.supports(game.selectedBody) && !snapshot.isLevelInProgress($0)
        } ?? false
        return OrderInspection(binding: game.binding,
                               request: available ? item?.request(body: game.selectedBodyID, quantity: quantity) : nil,
                               revision: game.revision, retry: retry)
    }
    private var currentQuote: DevelopmentQuote? {
        guard inspected == inspection else { return nil }
        return quote
    }

    var body: some View {
        Group {
            if area == .shipyard {
                ShipyardOrderContent(
                    item: item, snapshot: snapshot, quote: currentQuote, quantity: $quantity,
                    submitting: submitting, failed: failed, confirmation: confirmation,
                    embedded: shipyardEmbedded, backToCatalog: shipyardBack, retry: { retry += 1 }
                ) { orderItem in
                    guard !submitting, !game.isSubmitting, !game.pendingCommand,
                          let command = currentQuote?.command(for: inspection.request, binding: game.binding) else { return }
                    submitting = true
                    Task { await submit(command, item: orderItem) }
                }
            } else {
                standardOrder
            }
        }
        .task(id: inspection) { await inspect(inspection) }
        .onChange(of: quantity) { _, _ in confirmation = nil }
    }

    private var standardOrder: some View {
        DevelopPage(title: DevelopFormat.label(itemID)) {
            if let item {
                HStack(spacing: 16) {
                    DevelopmentArt(id: item.id, large: true)
                    VStack(alignment: .leading, spacing: 5) {
                        Text(item.status(in: snapshot)).font(.system(.title2, design: .serif).weight(.semibold))
                        Text(ColonyLabel.name(game.selectedBody)).font(.subheadline).foregroundStyle(OrbitPalette.muted)
                    }
                }
                if !snapshot.isLevelInProgress(item), let message = confirmation?.message(for: item, snapshot: snapshot) {
                    Label(message, systemImage: "checkmark.circle.fill").foregroundStyle(OrbitPalette.ice)
                        .accessibilityIdentifier("development-confirmation")
                }
                DevelopmentQueue(scope: area, itemID: item.id)
                if !snapshot.isLevelInProgress(item) { orderControls(item) }
            } else { Text("This item is unavailable on the selected body.") }
        }
        .scrollDismissesKeyboard(.interactively)
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                Button("Done") { editingQuantity = false }
            }
        }
    }

    @ViewBuilder private func orderControls(_ item: DevelopmentItem) -> some View {
        if item.isManufactured { quantityControl }
        if let quote = currentQuote, quote.terms != .null {
            DevelopmentTerms(quote: quote)
        }
        requirements(item)
        if !item.supports(game.selectedBody) || item.entry["enabled"] != true {
            Text("This item is unavailable on this body.").foregroundStyle(OrbitPalette.muted)
        } else if let quote = currentQuote {
            if !quote.blockers.isEmpty {
                DevelopSection(title: "Before you can start") {
                    ForEach(Array(quote.blockers.enumerated()), id: \.offset) { _, blocker in
                        DevelopmentBlocker(blocker: blocker, item: item, snapshot: snapshot)
                    }
                    Button("Check again") { retry += 1 }
                        .frame(minHeight: 44).foregroundStyle(OrbitPalette.ice)
                }
            } else if let command = quote.command(for: inspection.request, binding: game.binding) {
                OrbitPrimaryButton(title: actionTitle(item, quote), busy: submitting) {
                    editingQuantity = false
                    guard !submitting else { return }
                    submitting = true
                    Task { await submit(command, item: item) }
                }
                .disabled(submitting || game.isSubmitting || game.pendingCommand)
                .accessibilityIdentifier("development-submit")
            } else {
                Text("This order is unavailable.").foregroundStyle(OrbitPalette.muted)
            }
        } else if inspection.request != nil {
            if failed {
                Button("Retry estimate") { retry += 1 }.frame(minHeight: 44)
            } else {
                ProgressView("Checking cost and availability…")
            }
        }
    }

    private var quantityControl: some View {
        DevelopSection(title: "Quantity") {
            HStack(spacing: 16) {
                TextField("Quantity", text: $quantity)
                    .keyboardType(.numberPad).focused($editingQuantity)
                    .textFieldStyle(.roundedBorder).monospacedDigit()
                    .accessibilityIdentifier("development-quantity")
                    .onChange(of: quantity) { _, value in
                        if value.contains(",") { quantity = value.replacingOccurrences(of: ",", with: "") }
                    }
                Stepper("Quantity", value: Binding(get: { Int(quantity) ?? 1 }, set: { quantity = String($0) }),
                        in: 1...Int.max).labelsHidden().fixedSize()
            }
            if DevelopFormat.quantity(quantity) == nil {
                Text("Enter a whole quantity from 1 to \(Int64.max.formatted()).")
                    .font(.footnote).foregroundStyle(OrbitPalette.muted)
            }
        }
    }

    @ViewBuilder private func requirements(_ item: DevelopmentItem) -> some View {
        let rows = item.entry["requirements"].arrayValue.compactMap(snapshot.requirement)
        if !rows.isEmpty {
            DevelopSection(title: "Requirements") {
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(rows, id: \.name) { row in
                        Label(row.current >= row.required ? "\(row.name) · Level \(row.required)" : "\(row.name) · Level \(row.current) of \(row.required)", systemImage: row.current >= row.required ? "checkmark.circle" : "lock")
                            .foregroundStyle(row.current >= row.required ? OrbitPalette.muted : Color.primary)
                            .accessibilityLabel("\(row.name), level \(row.required) required, current level \(row.current)")
                    }
                }.developPanel()
            }
        }
    }

    private func actionTitle(_ item: DevelopmentItem, _ quote: DevelopmentQuote) -> String {
        if item.isManufactured { return "Build \(quantity) " + (quantity == "1" ? "unit" : "units") }
        let verb = item.kind == "Research" ? "Research" : "Upgrade to"
        if let level = quote.terms["target_level"].intValue { return "\(verb) level \(level)" }
        return item.kind == "Research" ? "Start research" : "Start upgrade"
    }

    @MainActor private func inspect(_ key: OrderInspection) async {
        failed = false
        guard let request = key.request else { inspected = nil; quote = nil; return }
        do {
            if item?.isManufactured == true { try await Task.sleep(for: .milliseconds(180)) }
            let reply = try await game.query("progression-options", fields: ["request": request])
            guard !Task.isCancelled, inspection == key else { return }
            guard let option = DevelopmentQuote(reply: reply, request: request, binding: key.binding) else {
                throw OrbitFailure.invalid("ios.develop.quote.binding", "Requested binding, progression request or blockers did not match the response")
            }
            quote = option
            inspected = key
        } catch {
            guard !Task.isCancelled, inspection == key, !(error is CancellationError) else { return }
            failed = true
            game.report(error, operation: "Check \(DevelopFormat.label(itemID)) order")
        }
    }

    @MainActor private func submit(_ command: JSONValue, item: DevelopmentItem) async {
        defer { submitting = false }
        guard currentQuote?.command(for: inspection.request, binding: game.binding) == command else { return }
        let origin = game.selectedBodyID
        let targetLevel = currentQuote?.terms["target_level"].intValue
        do {
            let receipt = try await game.submit(command: command)
            guard origin == game.selectedBodyID else { return }
            confirmation = .init(operationIDs: Set(receipt["result_ids"].arrayValue.compactMap(\.stringValue)),
                                 targetLevel: targetLevel)
        } catch {
            if !(error is CancellationError) { game.report(error, operation: "Start \(item.name)") }
        }
        retry += 1
    }
}

private struct DevelopmentTerms: View {
    let quote: DevelopmentQuote

    var body: some View {
        let terms = quote.terms
        DevelopSection(title: terms["type"] == "Research" ? "Research cost" : terms["type"] == "Manufacture" ? "Order cost" : "Upgrade cost") {
            VStack(spacing: 10) {
                ForEach(DevelopFormat.resources, id: \.self) { key in
                    if let raw = terms["paid"][key].stringValue, raw != "0" {
                        LabeledContent(key.capitalized) {
                            ResourceAmount(resource: key, amount: DevelopFormat.amount(raw, exact: true))
                        }
                    }
                }
                if let duration = (terms["duration_ms"].intValue ?? terms["unit_duration_ms"].intValue) {
                    Divider()
                    LabeledContent(terms["type"] == "Manufacture" ? "Time per unit" : "Duration",
                                   value: DevelopFormat.duration(duration))
                }
                if terms["type"] == "Manufacture", let finish = quote.reply["estimates"]["final_due_at"].intValue {
                    LabeledContent("Order finishes") { Text(Date(timeIntervalSince1970: Double(finish) / 1_000), format: .dateTime.month(.abbreviated).day().hour().minute()) }
                }
                if let benefit = quote.reply["building_benefit"]["kind"].stringValue {
                    let field = benefit == "FieldCapacity"
                    let label = benefit.hasSuffix("PerHour") ? "Mine potential per hour" : DevelopFormat.label(benefit)
                    let resource = DevelopFormat.resources.first { benefit.lowercased().hasPrefix($0) } ?? (benefit == "Energy" ? "energy" : nil)
                    let values = ["current", "target"].map { DevelopFormat.amount(quote.reply["building_benefit"][$0].stringValue, micro: !field) }
                    LabeledContent(label) {
                        if let resource { ResourceAmount(resource: resource, amount: values.joined(separator: " → ")) }
                        else { Text(values.joined(separator: " → ")) }
                    }
                }
            }.developPanel()
        }
    }
}

struct DevelopmentBlocker: View {
    let blocker: JSONValue
    let item: DevelopmentItem
    let snapshot: DevelopmentSnapshot
    var body: some View {
        if let resource = blocker["resource"].stringValue?.lowercased(),
           let need = blocker["required"].stringValue, let have = blocker["actual"].stringValue,
           blocker["code"] == "InsufficientResources" {
            ViewThatFits(in: .horizontal) {
                HStack { shortfall(resource, have, need) }
                VStack(alignment: .leading) { shortfall(resource, have, need) }
            }
        } else if blocker["code"] == "EnergyRequired",
                  let need = blocker["required"].stringValue, let have = blocker["actual"].stringValue {
            ViewThatFits(in: .horizontal) {
                HStack { shortfall("energy", have, need) }
                VStack(alignment: .leading) { shortfall("energy", have, need) }
            }
        } else {
            Label(reason, systemImage: "lock").font(.subheadline)
        }
    }
    @ViewBuilder private func shortfall(_ resource: String, _ have: String, _ need: String) -> some View {
        Text("\(resource.capitalized) available")
        ResourceAmount(resource: resource, amount: "\(DevelopFormat.amount(have)) / \(DevelopFormat.amount(need, exact: true))")
    }
    private var reason: String {
        switch blocker["code"] {
        case "PrerequisiteMissing":
            if let r = snapshot.requirement(blocker["requirement"]) { return "\(r.name) needs level \(r.required). Current level \(r.current)." }
            return "Complete the required facilities and research."
        case "ActiveConstruction": return "Wait for construction on this body to finish."
        case "ResearchActive": return "Finish or cancel the current research project."
        case "LabLocked": return "The research lab is busy."
        case "YardLocked": return "The shipyard is busy."
        case "NoFreeField": return "This body needs a free building field."
        case "QueueCapacity": return "The manufacturing queue is full. Wait for an order to finish."
        case "CapacityReserved":
            if item.kind == "Missile" { return "This order exceeds the available silo space. Reduce the quantity or expand the Missile Silo." }
            if ["SmallShieldDome", "LargeShieldDome"].contains(item.id) {
                return "This body can have one \(item.name), including any already built or queued."
            }
            return "This order exceeds the available capacity."
        case "SiloBusy": return "Wait for work on the Missile Silo to finish."
        case "EnergyRequired": return "More energy is required. Increase energy production."
        case "BodyKindNotAllowed", "UnavailableContent": return "This item is unavailable on this body."
        case "NumericRange", "InvalidInput": return "Reduce the quantity and check again."
        default: return "This order is currently unavailable. Check again after your empire updates."
        }
    }
}
