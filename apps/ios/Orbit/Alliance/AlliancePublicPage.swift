import SwiftUI

struct AlliancePublicPage: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let allianceID: String?
    var invitation: String? = nil
    @EnvironmentObject private var game: GameStore
    @State private var data: JSONValue?
    @State private var failed = false
    @State private var attempt = 0

    var body: some View {
        Group {
            if let data {
                AlliancePublicPresentation(data: data) {
                    AllianceRecruitment(model: model, summary: data["summary"])
                    if !data["wars"].arrayValue.isEmpty {
                        Text("Alliance wars").font(.headline).accessibilityAddTraits(.isHeader)
                        AllianceWarRows(model: model, wars: data["wars"].arrayValue, alliance: data["summary"]["id"], manage: true)
                    }
                    if model.can("ManageWars"), data["summary"]["id"] != model.detail["summary"]["id"],
                       !model.detail["wars"].arrayValue.contains(where: {
                           ($0["declarer"]["id"] == data["summary"]["id"] || $0["opponent"]["id"] == data["summary"]["id"]) &&
                           Double($0["truce_until"].intValue ?? 0) > game.serverNow.timeIntervalSince1970 * 1000
                       }) {
                        AdminConfirm(title: "Declare war", message: "Members of both alliances will receive a circular. After 24 hours of public notice, attacks between your alliance and \(data["summary"].allianceText("name")) are exempt from bashing for up to 14 days.") {
                            Task { _ = await model.adminCommand("DeclareWar", ["opponent":data["summary"]["id"]], game: game) }
                        }.buttonStyle(.bordered).controlSize(.large).disabled(model.busy)
                    }
                }
                .toolbar {
                    if let url = AlliancePublicPresentation.publicURL(data["summary"]) {
                        ShareLink(item: url) { Label("Share public page", systemImage: "square.and.arrow.up") }
                    }
                }
            } else if failed {
                ContentUnavailableView {
                    Label("Alliance unavailable", systemImage: "person.3")
                } actions: { Button("Try again") { attempt += 1 } }
            } else { ProgressView("Loading public page") }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(OrbitPalette.background)
        .allianceKeyboard()
        .navigationTitle("Public page").navigationBarTitleDisplayMode(.inline)
        .task(id: "\(allianceID ?? "")-\(invitation ?? "")-\(attempt)-\(game.revision)-\(model.detail["revision"].intValue ?? 0)") {
            repeat {
                do {
                    let next = try await AllianceAPI.publicPage(id: allianceID, invitation: invitation, game: game)
                    try Task.checkCancellation()
                    data = next
                    failed = false
                } catch {
                    guard !Task.isCancelled else { return }
                    failed = true
                    data = nil
                    game.report(error, operation: "Load public alliance page")
                    return
                }
                do { try await Task.sleep(for: .seconds(60)) } catch { return }
            } while !Task.isCancelled
        }
    }
}

struct AlliancePublicPresentation: View {
    let data: JSONValue
    private let recruit: AnyView?
    init(data: JSONValue) { self.data = data; self.recruit = nil }
    init<Content: View>(data: JSONValue, @ViewBuilder recruitment: () -> Content) {
        self.data = data
        self.recruit = AnyView(recruitment())
    }
    static func publicURL(_ summary: JSONValue) -> URL? {
        guard let universe = summary["universe"].stringValue, let id = summary["id"].stringValue else { return nil }
        return OrbitServer.origin.appending(path: "alliances/\(universe)/\(id)")
    }

    private var summary: JSONValue { data["summary"] }
    private var content: JSONValue { data["presentation"]["document"]["content"] }
    private var template: String { data["presentation"].allianceText("template_id", fallback: "flagship") }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                AllianceHero(summary: summary, placement: content["hero_media"])
                if template == "transmission" {
                    article(content.allianceText("letter_heading", fallback: "You don’t have to explore alone."),
                            content.allianceText("letter_markdown", fallback: data.allianceText("public_text", fallback: "Commander, there’s a place for you in \(summary.allianceText("name")).")))
                    if !content.allianceText("signature").isEmpty { Text(content.allianceText("signature")).italic() }
                } else {
                    article(template == "citadel" ? content.allianceText("hero_heading") : "",
                            content.allianceText("hero_markdown", fallback: "Build an empire with people who have your back."))
                }
                if let recruit { recruit }
                AllianceFacts(summary: summary)
                if template != "transmission" && !data.allianceText("public_text").isEmpty {
                    article("About the alliance", data.allianceText("public_text"))
                }
                if template == "citadel" {
                    ForEach(Array(content["sections"].arrayValue.enumerated()), id: \.offset) { _, section in
                        article(section.allianceText("heading"), section.allianceText("markdown"))
                    }
                } else if template != "transmission" {
                    article(content.allianceText("recruitment_heading", fallback: "A place for your kind of commander."),
                            content.allianceText("recruitment_markdown", fallback: "Build, explore, and find your people in \(summary.allianceText("name"))."))
                }
                if !content.allianceText("community_markdown").isEmpty { article("Our community", content.allianceText("community_markdown")) }
                if template == "citadel" {
                    ForEach(Array(content["gallery"].arrayValue.enumerated()), id: \.offset) { _, item in
                        VStack(alignment: .leading, spacing: 4) {
                            AllianceArtwork(universe: summary.allianceText("universe"), placement: item).frame(height: 160).clipShape(RoundedRectangle(cornerRadius: 10))
                            if !item.allianceText("alt").isEmpty { Text(item.allianceText("alt")).font(.footnote) }
                        }
                    }
                }
                if recruit != nil { AllianceHonors(allianceID: summary.allianceRowID) }
            }.frame(maxWidth: 640, alignment: .leading).padding().frame(maxWidth: .infinity)
        }.background(OrbitPalette.background)
    }

    private func article(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            if !title.isEmpty { Text(title).font(.system(.title3, design: .serif, weight: .semibold)).accessibilityAddTraits(.isHeader) }
            AllianceMarkdown(source: text)
        }
    }
}

struct AllianceFacts: View {
    let summary: JSONValue
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            LabeledContent("Commanders", value: "\(summary["member_count"].intValue ?? 0)")
            LabeledContent("Recruitment", value: AllianceSearch.mode(summary))
            if let rank = summary["ranking"]["rank"].intValue {
                LabeledContent("Universe standing", value: "#\(rank.formatted())")
                LabeledContent("Points", value: summary["ranking"].allianceText("points"))
                LabeledContent("Average points", value: summary["ranking"].allianceText("average_points"))
            }
            let preferences = AllianceSearch.preferences(summary)
            if !preferences.isEmpty { Text(preferences).foregroundStyle(OrbitPalette.muted) }
        }.font(.subheadline).padding(14).background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 10))
    }
}

private struct AllianceRecruitment: View {
    @ObservedObject var model: AllianceWorkspaceModel
    let summary: JSONValue
    @EnvironmentObject private var game: GameStore
    @State private var message = ""
    @State private var confirming = false
    init(model: AllianceWorkspaceModel, summary: JSONValue) {
        self.model = model
        self.summary = summary
        _message = State(initialValue: model.drafts["apply-" + summary.allianceRowID] ?? "")
    }
    var body: some View {
        Group {
            switch AllianceRules.recruitment(summary: summary, detail: model.detail, applications: model.applications) {
            case .alreadyMember:
                NavigationLink { AllianceHallScreen(model: model) } label: { Label("Open your alliance hall", systemImage: "person.3") }
            case .otherMember: Text("You already belong to an alliance. Leave it before joining another.")
            case .pending: Text("You have a pending application to this alliance.")
            case .closed: Text("This alliance is not recruiting.")
            case .limit: Text("You have five pending applications. Withdraw one before applying here.")
            case .join:
                OrbitPrimaryButton(title: "Join \(summary.allianceText("tag"))", busy: model.sending) { confirming = true }
                    .disabled(model.busy)
            case .apply:
                VStack(alignment: .leading, spacing: 10) {
                    Text("Application message").font(.headline)
                    TextField("Introduce yourself", text: $message, axis: .vertical).lineLimit(3...8)
                        .padding(12).background(OrbitPalette.panel, in: RoundedRectangle(cornerRadius: 8))
                    OrbitPrimaryButton(title: "Send application", busy: model.sending) {
                        Task {
                            if await model.run(["type": "Apply", "alliance": summary["id"], "text": .string(message)], game: game) { message = "" }
                        }
                    }.disabled(model.busy || message.count > 4000)
                    if message.count > 4000 { Text("Shorten your message to 4,000 characters.").font(.footnote) }
                }
            }
        }.onChange(of: message) { _, value in model.drafts["apply-" + summary.allianceRowID] = value }
        .alert("Join \(summary.allianceText("name"))?", isPresented: $confirming) {
            Button("Join alliance") { Task { _ = await model.run(["type": "Join", "alliance": summary["id"]], game: game) } }
            Button("Cancel", role: .cancel) {}
        } message: { Text("Your pending applications will be withdrawn.") }
    }
}
