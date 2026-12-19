use super::*;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::collections::BTreeSet;

/// A reading aid, resolved per audience from the printed words, never filed by staff.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PressMention {
    pub name: String,
    pub player: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insignia: Option<serde_json::Value>,
}

pub fn press_names(article: &Clipping) -> BTreeSet<String> {
    // Only the article body can contain player links. A headline can itself
    // be a link to the clipping, so it stays free of nested interactive text.
    Parser::new(&article.body)
        .filter_map(|event| match event {
            Event::Code(name) => Some(name.into_string()),
            _ => None,
        })
        .collect()
}

/// Visible text for share metadata and validating reader quotations across formatting.
pub fn press_text(copy: &str) -> String {
    let mut text = String::new();
    for event in Parser::new(copy) {
        match event {
            Event::Text(s) | Event::Code(s) | Event::Html(s) | Event::InlineHtml(s) => {
                text.push_str(&s)
            }
            Event::SoftBreak
            | Event::HardBreak
            | Event::Rule
            | Event::Start(Tag::Item)
            | Event::End(
                TagEnd::Heading(_) | TagEnd::Paragraph | TagEnd::Item | TagEnd::CodeBlock,
            ) => text.push(' '),
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Headlines and decks are inline Markdown, even when starting with "10. "
/// or "# ". Start a paragraph before the copy so block markers stay literal.
pub fn press_inline_text(copy: &str) -> String {
    let line = copy.replace(['\r', '\n'], " ");
    let visible = press_text(&format!(". {line}"));
    visible.strip_prefix(". ").unwrap_or_default().to_owned()
}
