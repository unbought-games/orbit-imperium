import SwiftUI

struct AdminMenu: View {
    let label: String
    @Binding var selection: String
    let options: [(String, String)]
    var body: some View {
        Picker(label, selection: $selection) {
            if !options.contains(where: { $0.0 == selection }) { Text("Saved selection").tag(selection) }
            ForEach(options, id: \.0) { id, title in Text(title).tag(id) }
        }
    }
}

struct AdminImagePlacement: View {
    let label: String
    @Binding var value: JSONValue
    @ObservedObject var editor: AdminArtworkEditor
    @EnvironmentObject private var game: GameStore
    var body: some View {
        Section {
            AdminMenu(label: label, selection: Binding { value.allianceText("media_id") } set: { id in
                value = id.isEmpty ? .null : AlliancePresentationChange.placement(id)
            }, options: [("", "Default artwork")] + editor.ready.map { ($0.allianceText("id"), $0.allianceText("filename")) })
            if value != .null {
                AllianceArtwork(universe: game.player?.universe ?? "", placement: value).frame(height: 120).clipShape(RoundedRectangle(cornerRadius: 8))
                AdminTextField(label: "Image description", text: $value.adminField("alt").adminString, limit: 300)
                DisclosureGroup("Focal point") {
                    ForEach([("x", "Desktop horizontal"), ("y", "Desktop vertical"), ("mobile_x", "Mobile horizontal"), ("mobile_y", "Mobile vertical")], id: \.0) { key, title in
                        let position = value[key].intValue ?? value[key.hasSuffix("x") ? "x" : "y"].intValue ?? 50
                        VStack(alignment: .leading) {
                            LabeledContent(title, value: "\(position)%").font(.footnote)
                            Slider(value: Binding { Double(position) } set: { value = value.replacingAdminField(key, .int(Int64($0))) }, in: 0...100, step: 1)
                                .accessibilityLabel(title).accessibilityValue("\(position) percent")
                        }
                    }
                }
            }
        }
    }
}

struct AdminTemplateFields: View {
    @ObservedObject var editor: AdminArtworkEditor
    private var templateID: String { editor.draft.allianceText("active_template") }
    private var templates: [JSONValue] { editor.catalog["templates"].arrayValue }
    var body: some View {
        let template = templates.first { $0.allianceText("id") == templateID }
        Section {
            AdminMenu(label: "Template", selection: $editor.draft.adminField("active_template").adminString,
                      options: templates.map { ($0.allianceText("id"), $0.allianceText("name")) })
        } footer: { Text(template?.allianceText("description") ?? "This saved template is unavailable. Choose an installed template to edit your public page.") }
        AdminRows(items: template?["fields"].arrayValue ?? [], key: "key") { field in
            let key = field.allianceText("key"), label = field.allianceText("label"), limit = field["max_length"].intValue ?? 8000
            let binding = fieldBinding(key)
            switch field.allianceText("kind") {
            case "text", "markdown":
                Section { AdminTextField(label: label, text: binding.adminString, limit: limit, multiline: field["kind"] == "markdown") }
            case "media":
                AdminImagePlacement(label: label, value: binding, editor: editor)
            case "sections", "gallery":
                AdminRepeatFields(label: label, gallery: field["kind"] == "gallery", value: binding, limit: limit, editor: editor)
            default: EmptyView()
            }
        }
    }
    private func fieldBinding(_ key: String) -> Binding<JSONValue> {
        let id = templateID
        return Binding { editor.draft["templates"][id]["content"][key] } set: { value in
            let docs = editor.draft["templates"]
            let doc = docs[id].replacingAdminField("schema_version", 1)
            let content = doc["content"].replacingAdminField(key, value)
            editor.draft = editor.draft.replacingAdminField("templates", docs.replacingAdminField(id, doc.replacingAdminField("content", content)))
        }
    }
}

private struct AdminRepeatFields: View {
    let label: String
    let gallery: Bool
    @Binding var value: JSONValue
    let limit: Int
    @ObservedObject var editor: AdminArtworkEditor
    var body: some View {
        Section(label) {
            ForEach(value.arrayValue.indices, id: \.self) { index in
                let item = element(index)
                DisclosureGroup(gallery ? "Image \(index + 1)" : item.wrappedValue.allianceText("heading").nonemptyAdmin ?? "Section \(index + 1)") {
                    if gallery {
                        AdminImagePlacement(label: "Gallery image", value: item, editor: editor)
                    } else {
                        AdminTextField(label: "Heading", text: item.adminField("heading").adminString, limit: 120)
                        AdminTextField(label: "Markdown", text: item.adminField("markdown").adminString, limit: 8000, multiline: true)
                    }
                    Button(gallery ? "Remove image" : "Remove section", role: .destructive) { item.wrappedValue = .null }
                }
            }
            if gallery {
                Menu("Add image") {
                    AdminRows(items: editor.ready) { image in
                        Button(image.allianceText("filename")) { value = .array(value.arrayValue + [AlliancePresentationChange.placement(image.allianceText("id"))]) }
                    }
                }.disabled(value.arrayValue.count >= limit || editor.ready.isEmpty)
            } else {
                Button("Add section") { value = .array(value.arrayValue + [["heading": "", "markdown": ""]]) }.disabled(value.arrayValue.count >= limit)
            }
        }
    }
    private func element(_ index: Int) -> Binding<JSONValue> {
        Binding { value.arrayValue.indices.contains(index) ? value.arrayValue[index] : .null } set: { next in
            var items = value.arrayValue
            guard items.indices.contains(index) else { return }
            if next == .null { items.remove(at: index) } else { items[index] = next }
            value = .array(items)
        }
    }
}
