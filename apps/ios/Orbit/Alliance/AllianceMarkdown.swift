import SwiftUI

/// Basic alliance Markdown supports headings, lists, quotes, code, emphasis and links.
struct AllianceMarkdown: View {
    let source: String
    var body: some View {
        if !source.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(AllianceMarkdownText.lines(source).enumerated()), id: \.offset) { _, line in
                    switch line {
                    case let .heading(text): Text(AllianceMarkdownText.inline(text)).font(.headline).accessibilityAddTraits(.isHeader)
                    case let .body(text): Text(AllianceMarkdownText.inline(text))
                    case let .quote(text):
                        HStack(alignment: .top, spacing: 8) {
                            Rectangle().fill(OrbitPalette.gold).frame(width: 2)
                            Text(AllianceMarkdownText.inline(text))
                        }.fixedSize(horizontal: false, vertical: true)
                    case let .code(text): Text(verbatim: text).font(.system(.callout, design: .monospaced))
                    case .space: Color.clear.frame(height: 2)
                    }
                }
            }.textSelection(.enabled)
                .environment(\.openURL, OpenURLAction { url in
                    guard let scheme = url.scheme?.lowercased(), ["http", "https", "mailto"].contains(scheme) else { return .discarded }
                    return .systemAction
                })
        }
    }
}

enum AllianceMarkdownText {
    enum Line: Equatable { case heading(String), body(String), quote(String), code(String), space }
    static func lines(_ source: String) -> [Line] {
        var result = [Line]()
        var fenced = false
        for line in source.components(separatedBy: .newlines) {
            if line.hasPrefix("\u{60}\u{60}\u{60}") { fenced.toggle(); continue }
            if fenced { result.append(.code(line)); continue }
            if line.isEmpty { if result.last != .space { result.append(.space) }; continue }
            let hashes = line.prefix(while: { $0 == "#" })
            let after = line.dropFirst(hashes.count)
            if (1...6).contains(hashes.count), after.first == " " {
                result.append(.heading(String(after.dropFirst())))
            } else if line.hasPrefix("> ") {
                result.append(.quote(String(line.dropFirst(2))))
            } else if ["- ", "* ", "+ "].contains(where: line.hasPrefix) {
                result.append(.body("• " + line.dropFirst(2)))
            } else { result.append(.body(line)) }
        }
        return result
    }
    private static let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
    static func inline(_ text: String) -> AttributedString {
        var value = (try? AttributedString(markdown: text, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace),
                                           baseURL: OrbitServer.origin)) ?? AttributedString(text)
        let plain = String(value.characters)
        let matches = detector?.matches(in: plain, range: NSRange(plain.startIndex..., in: plain)) ?? []
        for match in matches {
            guard let url = match.url, let range = Range(match.range, in: plain),
                  let start = AttributedString.Index(range.lowerBound, within: value),
                  let end = AttributedString.Index(range.upperBound, within: value),
                  value[start..<end].runs.allSatisfy({ $0.link == nil }) else { continue }
            value[start..<end].link = url
        }
        return value
    }
}
