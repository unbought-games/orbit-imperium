import SwiftUI

struct ShipyardManufacturingPanel: View {
    @EnvironmentObject private var game: GameStore
    @Environment(\.dynamicTypeSize) private var typeSize
    @FocusState private var editing: Bool
    let item: DevelopmentItem
    let snapshot: DevelopmentSnapshot
    let quote: DevelopmentQuote?
    @Binding var quantity: String
    let submitting: Bool
    let failed: Bool
    var showQueue = true
    let confirmation: DevelopmentConfirmation?
    let retry: () -> Void
    let submit: () -> Void

    private var available: Bool { item.supports(snapshot.body) && item.entry["enabled"] == true }
    private var disabled: Bool { submitting || game.pendingCommand || game.isSubmitting }
    private var commandReady: Bool {
        guard let quote else { return false }
        return quote.command(for: item.request(body: game.selectedBodyID, quantity: quantity), binding: game.binding) != nil
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if available {
                quantityControl
                if editing {
                    Button("Done editing quantity") { editing = false }
                        .buttonStyle(ShipyardButtonStyle())
                }
                if DevelopFormat.quantity(quantity) == nil {
                    Text("Enter a whole number between 1 and \(Int64.max.formatted()).")
                        .font(.footnote).foregroundStyle(OrbitPalette.ice)
                } else {
                    costAndTime
                    action
                }
            } else {
                Text("Manufacturing is unavailable here. You can still inspect this ship.")
                    .font(.subheadline).foregroundStyle(OrbitPalette.muted)
            }
            if let message = confirmation?.message(for: item, snapshot: snapshot) {
                Label(message, systemImage: "checkmark.circle")
                    .font(.subheadline.weight(.medium)).foregroundStyle(OrbitPalette.ice)
                    .accessibilityIdentifier("development-confirmation")
            }
            if showQueue { ShipyardQueueStrip() }
            if available { ShipyardOrderTerms(quote: quote, snapshot: snapshot) }
        }
    }

    private var quantityControl: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 7) {
                Text("Quantity").font(.headline).fixedSize()
                Spacer(minLength: 0)
                quantityInputs.fixedSize(horizontal: true, vertical: false)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text("Quantity").font(.headline)
                quantityInputs
            }
        }
        .disabled(disabled)
        .padding(.vertical, 3).padding(.leading, 10).padding(.trailing, 3)
        .background(OrbitPalette.panel.opacity(0.65), in: ShipyardPlate())
        .overlay { ShipyardPlate().stroke(OrbitPalette.ice.opacity(0.26), lineWidth: 0.75).allowsHitTesting(false) }
    }

    private var quantityInputs: some View {
        HStack(spacing: 5) {
            step("minus", label: "Decrease quantity", increment: -1)
            TextField("Qty", text: $quantity).keyboardType(.numberPad)
                .focused($editing).textFieldStyle(.plain)
                .multilineTextAlignment(.center).font(.body.monospacedDigit().weight(.semibold))
                .frame(width: typeSize.isAccessibilitySize ? 84 : 56).frame(minHeight: 44)
                .accessibilityLabel("Order quantity").accessibilityIdentifier("development-quantity")
                .onChange(of: quantity) { _, value in
                    if value.contains(",") { quantity = value.replacingOccurrences(of: ",", with: "") }
                }
            step("plus", label: "Increase quantity", increment: 1)
            let maximum = ShipyardOrderLimits.maximum(quote: quote, snapshot: snapshot)
            Button {
                editing = false
                quantity = String(maximum)
            } label: {
                Text("Max").lineLimit(1).fixedSize(horizontal: true, vertical: false)
            }
            .buttonStyle(ShipyardButtonStyle())
            .disabled(maximum == 0).accessibilityLabel("Maximum affordable quantity")
            .accessibilityValue(String(maximum))
        }
    }

    private func step(_ symbol: String, label: String, increment: Int64) -> some View {
        let value = Int64(quantity) ?? 0
        return Button {
            editing = false
            let n = Int64(quantity) ?? 0
            let (next, overflow) = n.addingReportingOverflow(increment)
            if !overflow { quantity = String(max(1, next)) }
        } label: {
            Image(systemName: symbol).frame(minWidth: 18)
        }
        .buttonStyle(ShipyardButtonStyle())
        .disabled(increment < 0 ? value <= 1 : value == Int64.max)
        .accessibilityLabel(label)
    }

    private var costAndTime: some View {
        VStack(alignment: .leading, spacing: 0) {
            ShipyardValueRow("Order cost") {
                if let paid = quote?.terms["paid"], paid != .null {
                    let resources = DevelopFormat.resources.filter { key in
                        guard let cost = paid[key].stringValue else { return false }
                        return cost != "0"
                    }
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 12) { costs(resources, paid) }.fixedSize()
                        VStack(alignment: .trailing, spacing: 2) { costs(resources, paid) }
                    }
                } else { Text("—") }
            }
            Divider().overlay(OrbitPalette.ice.opacity(0.22))
            ShipyardValueRow("Order time") {
                if let start = quote?.reply["estimates"]["first_start_at"].intValue,
                   let end = quote?.reply["estimates"]["final_due_at"].intValue, end >= start {
                    Text(DevelopFormat.duration(end - start))
                } else { Text("—") }
            }
            if let start = quote?.reply["estimates"]["first_start_at"].intValue,
               let finish = quote?.reply["estimates"]["final_due_at"].intValue,
               Date(timeIntervalSince1970: Double(start) / 1_000) > game.serverNow.addingTimeInterval(1) {
                Divider().overlay(OrbitPalette.ice.opacity(0.22))
                ShipyardValueRow("Completes after queue") {
                    Text(Date(timeIntervalSince1970: Double(finish) / 1_000), format: .dateTime.month(.abbreviated).day().hour().minute())
                }
            }
        }
        .padding(.horizontal, 10)
        .background(OrbitPalette.panel.opacity(0.52), in: ShipyardPlate())
        .overlay { ShipyardPlate().stroke(OrbitPalette.ice.opacity(0.26), lineWidth: 0.75).allowsHitTesting(false) }
    }

    @ViewBuilder private func costs(_ resources: [String], _ paid: JSONValue) -> some View {
        if resources.isEmpty { Text("0") }
        ForEach(resources, id: \.self) { key in
            ResourceAmount(resource: key, amount: DevelopFormat.amount(paid[key].stringValue, exact: true))
        }
    }

    @ViewBuilder private var action: some View {
        if failed {
            Button("Retry order estimate", action: retry)
                .buttonStyle(ShipyardButtonStyle())
        } else if let quote, !quote.blockers.isEmpty {
            ForEach(Array(quote.blockers.enumerated()), id: \.offset) { _, blocker in
                DevelopmentBlocker(blocker: blocker, item: item, snapshot: snapshot)
                    .font(.subheadline).foregroundStyle(OrbitPalette.muted)
            }
            Button("Check again", action: retry)
                .buttonStyle(ShipyardButtonStyle())
        } else {
            Button {
                editing = false
                submit()
            } label: {
                Text(orderTitle)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(ShipyardButtonStyle(primary: true))
            .disabled(!commandReady || disabled)
            .accessibilityIdentifier("development-submit")
        }
    }

    private var orderTitle: String {
        if submitting || game.pendingCommand { return "Checking order…" }
        if quote == nil { return "Checking availability…" }
        if !commandReady { return "Order unavailable" }
        return quantity == "1" ? "Order 1 ship" : "Order \(quantity) ships"
    }
}

struct ShipyardValueRow<Value: View>: View {
    let label: String
    @ViewBuilder let value: Value

    init(_ label: String, @ViewBuilder value: () -> Value) {
        self.label = label
        self.value = value()
    }

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(label).foregroundStyle(OrbitPalette.muted).fixedSize()
                Spacer(minLength: 0)
                value.fixedSize()
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(label).foregroundStyle(OrbitPalette.muted)
                value
            }
        }
        .font(.subheadline.monospacedDigit())
        .padding(.vertical, 7)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
