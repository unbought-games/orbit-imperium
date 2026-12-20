// The no-JS clipping and link unfurls must also be readable. Only emit known
// newsprint elements. Authored HTML is text and images come from the art desk.
use crate::location_card::escape;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};

pub(super) fn body(copy: &str) -> String {
    let mut html = String::new();
    let mut linked = false;
    for event in Parser::new(copy) {
        html.push_str(match event {
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) | Event::Code(text) => {
                html.push_str(&escape(&text));
                continue;
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                linked = dest_url.starts_with("https://") || dest_url.starts_with("http://");
                if linked {
                    html.push_str(&format!(
                        r#"<a href="{}" rel="noreferrer">"#,
                        escape(&dest_url)
                    ));
                }
                continue;
            }
            Event::End(TagEnd::Link) if std::mem::take(&mut linked) => "</a>",
            Event::Start(Tag::Paragraph) => "<p>",
            Event::End(TagEnd::Paragraph) => "</p>",
            Event::Start(Tag::Emphasis) => "<em>",
            Event::End(TagEnd::Emphasis) => "</em>",
            Event::Start(Tag::Strong) => "<strong>",
            Event::End(TagEnd::Strong) => "</strong>",
            Event::Start(Tag::Heading { .. }) => "<h3>",
            Event::End(TagEnd::Heading(_)) => "</h3>",
            Event::Start(Tag::BlockQuote(_)) => "<blockquote>",
            Event::End(TagEnd::BlockQuote(_)) => "</blockquote>",
            Event::Start(Tag::List(None)) => "<ul>",
            Event::Start(Tag::List(Some(n))) => {
                html.push_str(&format!(r#"<ol start="{n}">"#));
                continue;
            }
            Event::End(TagEnd::List(false)) => "</ul>",
            Event::End(TagEnd::List(true)) => "</ol>",
            Event::Start(Tag::Item) => "<li>",
            Event::End(TagEnd::Item) => "</li>",
            Event::Start(Tag::CodeBlock(_)) => "<pre><code>",
            Event::End(TagEnd::CodeBlock) => "</code></pre>",
            Event::SoftBreak | Event::HardBreak => "<br>",
            Event::Rule => "<hr>",
            _ => continue,
        });
    }
    html
}

#[test]
fn printed_copy_formats_prose_without_loading_author_media_or_executing_markup() {
    assert_eq!(body("First.\nSecond."), "<p>First.<br>Second.</p>");
    let html = body(
        "**News** from `Pilot`\n\n> *Wait!*\n\n<img onerror=bad>\n\n![alt](https://bad.test/x) [unsafe](javascript:alert) [source](https://example.org)",
    );
    assert!(html.contains("<strong>News</strong> from Pilot"));
    assert!(html.contains("<blockquote><p><em>Wait!</em></p></blockquote>"));
    assert!(html.contains("&lt;img onerror=bad&gt;"));
    assert!(html.contains("href=\"https://example.org\""));
    assert!(!html.contains("<img") && !html.contains("bad.test") && !html.contains("javascript:"));
}
