import SwiftUI

struct ShipAppearanceEditor: View {
    let target: String
    let onClose: () -> Void
    @EnvironmentObject private var appearances: ShipAppearanceStore
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var edits: ShipPaintDraft?
    @State private var equipmentRevision: Int?
    @State private var headRevision: Int?
    @State private var channel = "primary"
    @State private var previousTreatment = "full"
    @State private var newDesignID = UUID().uuidString.lowercased()
    @State private var pendingSave: JSONValue?
    @State private var options = false
    @State private var discarding = false
    @State private var failureDetails: OrbitFailure?
    @State private var editingEmblem = false

    private var state: JSONValue { appearances.snapshot }
    private var equipment: JSONValue { appearances.equipment(target) }
    private var draft: ShipPaintDraft? { edits ?? ShipPaintDraft.initial(target, state: state, equipment: equipment) }
    private var dirty: Bool {
        guard let edits else { return false }
        return edits != ShipPaintDraft.initial(target, state: state, equipment: equipment) && !edits.isSaved(in: state)
    }

    var body: some View {
        GeometryReader { frame in
            let tablet = frame.size.width >= 760 && !typeSize.isAccessibilitySize
            let split = tablet && frame.size.width >= frame.size.height * 1.15
            let portraitBay = min((frame.size.width - 48) * 0.88, max(250, frame.size.height - 310))
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    heading
                    if let draft {
                        if split {
                            HStack(alignment: .top, spacing: 22) {
                                stage(draft).frame(maxWidth: .infinity).frame(height: min(460, max(280, frame.size.height * 0.66)))
                                console(draft).frame(width: min(405, frame.size.width * 0.43))
                            }
                        } else {
                            let phoneBay = min(typeSize.isAccessibilitySize ? 190 : 350, max(150, frame.size.height * 0.42))
                            stage(draft).frame(height: tablet ? portraitBay : phoneBay)
                            console(draft, horizontal: tablet).padding(.top, tablet ? 16 : 10)
                        }
                    } else {
                        Text(appearances.loading ? "Opening the hangar…" : "No available skins for this hull.")
                            .font(.body).padding(.vertical, 20)
                        feedback
                    }
                }
                .padding(.horizontal, tablet ? 24 : 16).padding(.bottom, 20)
                .frame(maxWidth: 1120).frame(maxWidth: .infinity)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(OrbitPalette.background)
            .accessibilityHidden(discarding || editingEmblem)
        }
        .toolbar(.hidden, for: .navigationBar)
        .navigationBarBackButtonHidden()
        .shipyardChrome(appearance: true)
        .overlay { if discarding { discardPrompt } }
        .accessibilityAction(.escape) { back() }
        .sheet(item: $failureDetails) { OrbitFailureDetails(issue: $0) }
        .overlay {
            if editingEmblem {
                ShipyardEmblemChooser { changed in
                    editingEmblem = false
                    if changed { Task { await reload() } }
                }
            }
        }
        .onChange(of: state) { _, _ in reconcileSave() }
    }

    private var heading: some View {
        HStack(alignment: .center) {
            VStack(alignment: .leading, spacing: 1) {
                ShipyardBackButton(title: DevelopFormat.label(target), action: back).disabled(appearances.busy)
                Text("Appearance").font(.system(.largeTitle, design: .serif, weight: .semibold))
                    .accessibilityAddTraits(.isHeader)
            }
            Spacer(minLength: 8)
            Button {
                options.toggle()
            } label: {
                Image(systemName: options ? "xmark" : "ellipsis").font(.headline).frame(width: 44, height: 44)
                    .background(ShipyardPlate().fill(OrbitPalette.panel))
                    .overlay { ShipyardPlate().stroke(OrbitPalette.muted.opacity(0.35), lineWidth: 1) }
            }.buttonStyle(.plain).accessibilityLabel(options ? "Close design options" : "Design options").disabled(appearances.busy)
        }.padding(.bottom, 9)
    }

    @ViewBuilder private func stage(_ draft: ShipPaintDraft) -> some View {
        let skin = state["catalog"].arrayValue.first { $0["id"] == draft.recipe["skin_id"] && $0["package_revision"] == draft.recipe["package_revision"] }
        let primary = dye(draft.recipe["primary"])["color"].stringValue
        let accent = dye(draft.recipe["accent"])["color"].stringValue
        ShipyardStage {
            if let skin, let primary, let accent {
                ShipyardPaintPreview(itemID: target, skin: skin, primary: primary, accent: accent,
                                     emblem: state["emblem"], treatment: draft.recipe["emblem"]["treatment"].stringValue ?? "none",
                                     placement: draft.recipe["emblem"]["placement"].stringValue ?? "paired")
                    .accessibilityLabel("\(DevelopFormat.label(target)) paint preview")
            } else {
                Text("Choose an available skin and dyes to preview this design.").font(.subheadline).padding()
            }
        }
    }

    private func console(_ draft: ShipPaintDraft, horizontal: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if options {
                ShipPaintLibrary(state: state, draft: draft, resetAvailable: equipment["design_id"] != .null,
                                 choose: choose, rename: { value in update { $0.name = value } },
                                 reset: { Task { await reset() } })
            }
            let layout = horizontal ? AnyLayout(HStackLayout(alignment: .top, spacing: 18)) : AnyLayout(VStackLayout(alignment: .leading, spacing: 12))
            layout {
                ShipPaintControls(draft: draft, state: state, channel: $channel) { key, value in
                    update { $0.paint(key, value: value) }
                }
                .frame(maxWidth: horizontal ? 410 : .infinity)
                paintActions(draft)
            }
        }.disabled(appearances.busy)
    }

    private func paintActions(_ draft: ShipPaintDraft) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            emblemRow(draft)
            if let problem = draft.problem(in: state) { Text(problem).font(.footnote).foregroundStyle(OrbitPalette.gold) }
            feedback
            let saved = draft.isSaved(in: state)
            let equipped = saved && equipment["design_id"] == .string(draft.id) && equipment["design_revision"].intValue == draft.revision
            Button {
                Task { await submit(draft, existing: saved) }
            } label: {
                Text(appearances.busy ? "Saving…" : equipped ? "Equipped" : saved ? "Equip saved design" : "Save and equip")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(ShipyardButtonStyle(primary: true))
            .disabled(appearances.busy || equipped || draft.problem(in: state) != nil)
            if equipped { renderState }
        }
    }

    private func emblemRow(_ draft: ShipPaintDraft) -> some View {
        let emblem = state["emblem"]
        let visible = emblem != .null && draft.recipe["emblem"]["treatment"] != "none"
        return HStack(spacing: 4) {
            Button { editingEmblem = true } label: {
                HStack(spacing: 8) {
                    if emblem != .null { ShipyardEmblemBadge(emblem: emblem, size: 31) }
                    Text("Empire emblem").font(.system(.headline, design: .serif))
                    if emblem != .null { Image(systemName: "pencil").font(.caption).accessibilityHidden(true) }
                    Spacer(minLength: 5)
                    if emblem == .null {
                        Text("Choose").font(.subheadline.weight(.semibold)).foregroundStyle(OrbitPalette.ice)
                        Image(systemName: "chevron.forward").font(.caption2).foregroundStyle(OrbitPalette.ice)
                    }
                }.frame(maxWidth: .infinity, minHeight: 48).contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityLabel(emblem == .null ? "Choose empire emblem" : "Change empire emblem")
            if emblem != .null {
                Button {
                    if visible { previousTreatment = draft.recipe["emblem"]["treatment"].stringValue ?? "full" }
                    var fields = draft.recipe["emblem"].objectValue
                    fields["treatment"] = .string(visible ? "none" : previousTreatment)
                    update { $0.paint("emblem", value: .object(fields)) }
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: visible ? "checkmark" : "minus")
                        Text(visible ? "On" : "Off")
                    }
                    .font(.footnote.weight(.bold)).foregroundStyle(visible ? OrbitPalette.ice : OrbitPalette.muted)
                    .padding(.horizontal, 7).frame(minWidth: 52, minHeight: 30)
                    .background(ShipyardPlate(cut: 4).fill(visible ? OrbitPalette.ice.opacity(0.15) : OrbitPalette.background))
                    .overlay { ShipyardPlate(cut: 4).stroke(visible ? OrbitPalette.ice.opacity(0.8) : OrbitPalette.muted.opacity(0.4), lineWidth: 1) }
                    .frame(minWidth: 60, minHeight: 48).contentShape(Rectangle())
                }.buttonStyle(.plain)
                    .accessibilityLabel("Display empire emblem").accessibilityValue(visible ? "On" : "Off")
            }
        }.padding(.horizontal, 11)
            .background(ShipyardPlate().fill(OrbitPalette.panel))
            .overlay { ShipyardPlate().stroke(OrbitPalette.muted.opacity(0.27), lineWidth: 1) }
    }

    @ViewBuilder private var feedback: some View {
        if let issue = appearances.issue {
            VStack(alignment: .leading, spacing: 4) {
                Text(issue.message).font(.subheadline)
                HStack {
                    Button("Details") { failureDetails = issue }
                    Button("Reload choices") { Task { await reload() } }
                }.buttonStyle(ShipyardButtonStyle())
            }.accessibilityElement(children: .contain)
        }
    }

    @ViewBuilder private var renderState: some View {
        let render = equipment["render"]
        if let stage = render["stage"].stringValue {
            HStack {
                Image(systemName: stage == "ready" ? "checkmark.diamond" : "square.3.layers.3d")
                Text(ShipPaintLibrary.stageLabel(stage)).font(.footnote)
                Spacer()
                if stage == "failed" || equipment["fallback_reason"] != .null {
                    Button("Details") {
                        failureDetails = OrbitFailure(site: "ios.shipyard.appearance.render", message: "Ship artwork needs attention.",
                                                      detail: "Render \(render["id"].stringValue ?? "unknown") · \(stage)\n\(render["error"].stringValue ?? equipment["fallback_reason"].stringValue ?? "No additional status")")
                    }.font(.footnote).frame(minHeight: 44)
                }
                if render["can_cancel"] == true || render["can_retry"] == true {
                    let action = render["can_retry"] == true ? "Retry" : "Cancel"
                    Button(action) { Task { await appearances.perform(["type": .string(action), "request_id": render["id"]]) } }
                        .frame(minHeight: 44).accessibilityLabel("\(action) render")
                }
            }.buttonStyle(.plain).foregroundStyle(OrbitPalette.ice)
        }
    }

    private var discardPrompt: some View {
        ZStack {
            Color.black.opacity(0.76).ignoresSafeArea()
            VStack(alignment: .leading, spacing: 15) {
                Text("Discard paint changes?").font(.system(.title2, design: .serif, weight: .semibold))
                Text("Your saved designs and queued renders will be kept.").font(.subheadline).foregroundStyle(OrbitPalette.muted)
                Button("Keep editing") { discarding = false }.buttonStyle(ShipyardButtonStyle(primary: true))
                Button("Discard and leave", action: onClose).buttonStyle(ShipyardButtonStyle())
            }.padding(20).background(ShipyardPlate().fill(OrbitPalette.panel))
                .overlay { ShipyardPlate().stroke(OrbitPalette.gold, lineWidth: 1) }
                .frame(maxWidth: 350).padding(16).accessibilityAddTraits(.isModal)
        }
    }

    private func back() {
        guard !appearances.busy else { return }
        if dirty { discarding = true } else { onClose() }
    }

    private func dye(_ id: JSONValue) -> JSONValue { state["dyes"].arrayValue.first { $0["id"] == id } ?? .null }

    private func update(_ body: (inout ShipPaintDraft) -> Void) {
        guard var current = draft else { return }
        if edits == nil {
            headRevision = current.head(in: state)
            equipmentRevision = equipment["revision"].intValue ?? 0
        }
        pendingSave = nil
        body(&current)
        edits = current
    }

    private func choose(_ next: ShipPaintDraft) {
        edits = next
        headRevision = next.head(in: state)
        equipmentRevision = equipment["revision"].intValue ?? 0
        newDesignID = UUID().uuidString.lowercased()
        pendingSave = nil
        previousTreatment = "full"
        options = false
    }

    private func reload() async {
        let conflicted = appearances.issue?.status == 409
        if await appearances.perform(["type": "Load"]) {
            if conflicted { pendingSave = nil }
            headRevision = draft?.head(in: state)
            equipmentRevision = equipment["revision"].intValue ?? 0
            appearances.clearFeedback()
        }
    }

    private func reset() async {
        if await appearances.perform(["type": "Reset", "target": .string(target),
                                     "expected_equipment_revision": equipment["revision"]]) { onClose() }
    }

    private func submit(_ draft: ShipPaintDraft, existing: Bool) async {
        let expected = equipmentRevision ?? equipment["revision"].intValue ?? 0
        if existing {
            if await appearances.perform(["type": "Equip", "target": .string(target), "design_id": .string(draft.id),
                                          "design_revision": .int(Int64(draft.revision)), "expected_equipment_revision": .int(Int64(expected))]) { onClose() }
        } else {
            let action = pendingSave ?? draft.saveAction(id: newDesignID, head: headRevision ?? draft.head(in: state), equipmentRevision: expected)
            pendingSave = action
            if await appearances.perform(action) { reconcileSave() }
        }
    }

    private func reconcileSave() {
        guard let action = pendingSave else { return }
        let saved = action["design"]
        guard equipment["design_id"] == saved["id"],
              let revision = equipment["design_revision"].intValue, revision > (saved["revision"].intValue ?? 0),
              state["library"].arrayValue.contains(where: {
                  $0["id"] == saved["id"] && $0["revision"].intValue == revision && $0["name"] == saved["name"] && $0["recipe"] == saved["recipe"]
              }) else { return }
        pendingSave = nil
        appearances.clearFeedback()
        onClose()
    }
}
