import SwiftUI

enum OrbitPalette {
    static let background = Color(red: 7/255, green: 22/255, blue: 32/255)
    static let panel = Color(red: 16/255, green: 35/255, blue: 46/255)
    static let gold = Color(red: 203/255, green: 182/255, blue: 141/255)
    static let ice = Color(red: 164/255, green: 219/255, blue: 239/255)
    static let muted = Color(red: 182/255, green: 198/255, blue: 214/255)
}

struct ResourceAmount: View {
    let resource: String
    let amount: String
    var body: some View {
        HStack(spacing: 4) {
            Image(resource.capitalized).resizable().scaledToFit().frame(width: 20, height: 20)
                .accessibilityHidden(true)
            Text(verbatim: amount).monospacedDigit()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("\(resource.capitalized) \(amount)"))
        .help(resource.capitalized)
    }
}

enum ColonyLabel {
    static func name(_ body: JSONValue) -> String {
        body["name"].stringValue ?? body["kind"].stringValue ?? "Colony"
    }
    static func coordinates(_ body: JSONValue) -> String {
        let c = body["coordinates"]
        return ["galaxy", "system", "position"].compactMap { c[$0].intValue.map(String.init) }.joined(separator: ":")
    }
    static func balance(_ value: JSONValue) -> String {
        guard let micros = value.stringValue, !micros.isEmpty, micros.allSatisfy(\.isNumber) else { return "—" }
        let whole = String(micros.dropLast(min(6, micros.count)))
        let trimmed = whole.drop(while: { $0 == "0" })
        if trimmed.count >= 5 {
            for (places, suffix) in [(12, "T"), (9, "B"), (6, "M"), (3, "K")] where trimmed.count > places {
                let fraction = trimmed.dropLast(places - 1).last
                let lead = trimmed.dropLast(places)
                return String(lead) + (lead.count < 3 && fraction != "0" ? "." + String(fraction!) : "") + suffix
            }
        }
        return trimmed.isEmpty ? "0" : String(trimmed)
    }
}

struct OrbitPrimaryButton: View {
    @Environment(\.isEnabled) private var isEnabled
    let title: String
    let busy: Bool
    let action: () -> Void
    private var ink: Color { isEnabled && !busy ? OrbitPalette.background : .white }
    var body: some View {
        Button(action: action) {
            HStack {
                if busy { ProgressView().tint(ink) }
                Text(title).font(.headline)
            }.frame(maxWidth: .infinity, minHeight: 36)
        }
        .buttonStyle(.borderedProminent).controlSize(.large)
        .tint(OrbitPalette.gold).foregroundStyle(ink).disabled(busy)
    }
}

struct OrbitFailureDetails: View {
    let issue: OrbitFailure
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                Text(verbatim: issue.report).font(.system(.footnote, design: .monospaced)).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading).padding()
            }
            .navigationTitle("Error details").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Done") { dismiss() } }
                ToolbarItem(placement: .primaryAction) { Button("Copy report") { UIPasteboard.general.string = issue.report } }
            }
        }.presentationDetents([.medium, .large])
    }
}
