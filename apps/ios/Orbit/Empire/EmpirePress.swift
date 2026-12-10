import SwiftUI
import SafariServices

struct EmpirePressEdition: Identifiable {
    let id: String
    let paper: String
    let headline: String
    let number: Int
    let rehearsal: Bool
    let url: URL

    init?(_ value: JSONValue, universe: String, servedAt: Date?) {
        guard let id = value["id"].stringValue, UUID(uuidString: id) != nil,
              let paper = value["masthead"].stringValue, let headline = value["headline"].stringValue,
              let number = value["number"].intValue, let published = value["published_at"].intValue else { return nil }
        self.id = id; self.paper = paper; self.headline = headline; self.number = number
        rehearsal = value["rehearsal"].boolValue ?? servedAt.map {
            published / 86_400_000 > Int($0.timeIntervalSince1970) / 86_400
        } ?? false
        url = OrbitServer.origin.appending(path: "newspaper/\(universe)/editions/\(id)")
    }
}

private final class EmpirePressObservation: ObservableObject {
    @Published var enabled = false
    @Published var latest: EmpirePressEdition?
}

struct EmpirePressSource: ViewModifier {
    @EnvironmentObject private var game: GameStore
    @Environment(\.scenePhase) private var phase
    @StateObject private var press = EmpirePressObservation()

    func body(content: Content) -> some View {
        content.environmentObject(press)
            .task(id: "\(game.player?.universe ?? "")/\(phase == .active)") {
                guard phase == .active, let player = game.player, game.overview["protocol"] == 4 else { return }
                while !Task.isCancelled {
                    do {
                        let config = try await game.request("/v1/auth/config")
                        try Task.checkCancellation()
                        press.enabled = config["newspaper"] == true
                        if press.enabled { press.latest = try await fetch(universe: player.universe) }
                        else { press.latest = nil }
                    } catch let issue as OrbitFailure where issue.status == 404 {
                        press.enabled = false; press.latest = nil
                    } catch {
                        // Keep the last confirmed edition through a transient failure.
                    }
                    do { try await Task.sleep(for: .seconds(120)) } catch { return }
                }
            }
    }

    private func fetch(universe: String) async throws -> EmpirePressEdition? {
        let url = OrbitServer.origin.appending(path: "v1/public/universes/\(universe)/newspaper/editions")
            .appending(queryItems: [URLQueryItem(name: "limit", value: "1")])
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData)
        request.httpShouldHandleCookies = false
        let (data, response) = try await URLSession.shared.data(for: request)
        try Task.checkCancellation()
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            throw OrbitFailure(site: "ios.press.editions", message: "The latest edition couldn’t be loaded.",
                               detail: "Public edition archive returned HTTP \((response as? HTTPURLResponse)?.statusCode ?? 0)",
                               status: (response as? HTTPURLResponse)?.statusCode)
        }
        let page = try JSONDecoder().decode(JSONValue.self, from: data)
        guard case .array(let editions) = page["editions"] else {
            throw OrbitFailure.invalid("ios.press.archive", "Public archive response omitted editions")
        }
        guard let first = editions.first else { return nil }
        let format = DateFormatter()
        format.locale = Locale(identifier: "en_US_POSIX"); format.timeZone = TimeZone(secondsFromGMT: 0)
        format.dateFormat = "EEE, dd MMM yyyy HH:mm:ss zzz"
        let served = http.value(forHTTPHeaderField: "Date").flatMap(format.date(from:))
        guard let edition = EmpirePressEdition(first, universe: universe, servedAt: served) else {
            throw OrbitFailure.invalid("ios.press.lead", "Published edition lacks its identifier, headline, number, masthead or timestamp")
        }
        return edition
    }
}

struct EmpirePressLead: View {
    @EnvironmentObject private var press: EmpirePressObservation
    @State private var opened: EmpirePressEdition?
    var body: some View {
        if press.enabled, let issue = press.latest {
            Button { opened = issue } label: {
                HStack(spacing: 12) {
                    Image(systemName: "newspaper").font(.title2).foregroundStyle(OrbitPalette.gold)
                    VStack(alignment: .leading, spacing: 5) {
                        Text("\(issue.paper) · No. \(issue.number)" + (issue.rehearsal ? " · Time-advanced edition" : ""))
                            .font(.subheadline).foregroundStyle(OrbitPalette.muted)
                        Text(issue.headline).font(.system(.headline, design: .serif)).foregroundStyle(.primary)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "arrow.up.right").font(.caption.bold()).foregroundStyle(OrbitPalette.ice)
                }
                .frame(minHeight: 44).developPanel().contentShape(Rectangle())
            }
            .buttonStyle(.plain).accessibilityHint("Reads this edition").accessibilityIdentifier("empire-press-lead")
            .sheet(item: $opened) { EmpireEditionReader(url: $0.url).ignoresSafeArea() }
        }
    }
}

struct EmpirePressTipLink: View {
    var source = "Empire"
    @EnvironmentObject private var press: EmpirePressObservation
    var body: some View {
        if press.enabled {
            NavigationLink {
                EmpirePressTip(edition: press.latest, source: source)
                    .toolbar(.visible, for: .navigationBar)
            } label: {
                Label("Tip the paper", systemImage: "paperplane").font(.subheadline.weight(.semibold))
                    .frame(minHeight: 44)
            }.accessibilityIdentifier("\(source.lowercased())-press-tip")
        }
    }
}

struct EmpireEditionReader: UIViewControllerRepresentable {
    let url: URL
    func makeUIViewController(context: Context) -> SFSafariViewController { SFSafariViewController(url: url) }
    func updateUIViewController(_ controller: SFSafariViewController, context: Context) {}
}
