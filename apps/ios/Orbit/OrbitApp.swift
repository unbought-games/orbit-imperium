import SwiftUI

@main
struct OrbitApp: App {
    @StateObject private var game = GameStore()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            OrbitRoot().environmentObject(game).preferredColorScheme(.dark).tint(OrbitPalette.ice)
                .task(id: scenePhase) {
                    guard scenePhase == .active else { return }
                    await game.activate()
                    while !Task.isCancelled {
                        do { try await Task.sleep(for: .seconds(game.pendingCommand ? 2 : 12)) }
                        catch { return }
                        await game.refresh()
                    }
                }
        }
    }
}

struct OrbitRoot: View {
    @EnvironmentObject private var game: GameStore
    @State private var details: OrbitFailure?

    var body: some View {
        VStack(spacing: 0) {
            if let issue = game.issue {
                HStack(alignment: .center, spacing: 12) {
                    Text(issue.message).font(.subheadline).frame(maxWidth: .infinity, alignment: .leading)
                    Button("Details") { details = issue }.frame(minHeight: 44)
                    Button { game.issue = nil } label: {
                        Image(systemName: "xmark").frame(width: 44, height: 44)
                    }.accessibilityLabel("Dismiss message")
                }
                .padding(.leading, 16).background(OrbitPalette.panel)
                Divider()
            }
            switch game.phase {
            case .opening: ProgressView("Opening empire").frame(maxWidth: .infinity, maxHeight: .infinity)
            case .playing: GameShell()
            case .signedOut, .noMembership, .unavailable: WelcomeScreen()
            }
        }
        .background(OrbitPalette.background)
        .sheet(item: $details) { issue in
            NavigationStack {
                ScrollView {
                    Text(verbatim: issue.report).font(.system(.footnote, design: .monospaced)).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading).padding()
                }
                .navigationTitle("Error details").navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button("Done") { details = nil } }
                    ToolbarItem(placement: .primaryAction) { Button("Copy report") { UIPasteboard.general.string = issue.report } }
                }
            }.presentationDetents([.medium, .large])
        }
    }
}

private struct WelcomeScreen: View {
    @EnvironmentObject private var game: GameStore

    private var action: String {
        switch game.phase {
        case .noMembership: "Join \(game.universeName)"
        case .unavailable: "Try again"
        default: "Sign in with Unbought Games"
        }
    }
    var body: some View {
        GeometryReader { geometry in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 12) {
                        Image("OrbitMark").resizable().frame(width: 42, height: 42)
                        Text("Orbit Imperium").font(.system(.title2, design: .serif, weight: .semibold))
                    }.accessibilityElement(children: .combine)
                    Spacer(minLength: 20)
                    Image("WelcomePlanet").resizable().scaledToFit().accessibilityHidden(true)
                        .frame(height: min(max(geometry.size.height * 0.33, 128), 300)).frame(maxWidth: .infinity)
                    Spacer(minLength: 22)
                    Text(game.phase == .noMembership ? "Establish your empire" : game.universeName)
                        .font(.system(.largeTitle, design: .serif, weight: .semibold)).accessibilityAddTraits(.isHeader)
                    Text(game.phase == .noMembership ? "Join this universe to settle your homeworld." :
                            game.phase == .unavailable ? "Your empire is temporarily unavailable." : "Sign in to command your empire.")
                        .font(.body).foregroundStyle(OrbitPalette.muted).padding(.top, 7)
                    OrbitPrimaryButton(title: action, busy: game.signing) {
                        Task {
                            switch game.phase {
                            case .noMembership: await game.enroll()
                            case .unavailable: await game.activate()
                            default: await game.signIn()
                            }
                        }
                    }.padding(.top, 24)
                    if game.phase == .noMembership || game.phase == .unavailable {
                        Button("Sign out of this device") { Task { await game.signOut() } }.frame(minHeight: 44)
                    }
                }
                .padding(24).frame(maxWidth: 452)
                .frame(minHeight: min(geometry.size.height, 760))
                .frame(maxWidth: .infinity, minHeight: geometry.size.height)
            }.scrollBounceBehavior(.basedOnSize)
        }
    }
}
