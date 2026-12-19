use super::*;
use crate::location_card::escape;
use chrono::DateTime;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

pub(super) fn render(
    template: &str,
    origin: &str,
    u: Uuid,
    story: &Clipping,
    issue: &EditionSummary,
    corrections: &[ClippingCorrection],
) -> Result<String, ServiceError> {
    let title = escape(&press_inline_text(&story.headline));
    let desc = escape(&if story.dek.is_empty() {
        press_text(&story.body).chars().take(200).collect()
    } else {
        press_inline_text(&story.dek)
    });
    let author = escape(&story.byline);
    let url = escape(&format!("{origin}/newspaper/{u}/clippings/{}", story.id));
    let photo = story.image.as_ref().filter(|image| valid_art(&image.src));
    let image = photo.map(|image| {
        let src = escape(&format!("{origin}{}", image.src));
        let alt = escape(&image.alt);
        format!(r#"<meta property="og:image" content="{src}"><meta property="og:image:alt" content="{alt}">"#)
    }).unwrap_or_default();
    let card = if image.is_empty() {
        "summary"
    } else {
        "summary_large_image"
    };
    let metadata = format!(
        r#"<title>{title}</title><meta name="author" content="{author}"><meta name="description" content="{desc}"><meta property="og:type" content="article"><meta property="og:title" content="{title}"><meta property="og:description" content="{desc}"><meta property="og:url" content="{url}"><meta name="twitter:card" content="{card}">{image}<link rel="canonical" href="{url}"><link rel="stylesheet" href="/newspaper.css">"#
    );
    let template = render_metadata(template, &metadata)?;
    let (before, after) = template
        .split_once(r#"<div id="root"></div>"#)
        .ok_or(ServiceError::InvariantFailure)?;
    let body = article_body(u, story, issue, corrections, photo)?;
    // The browser can add sharing and refresh later artwork from this same edition.
    // Escaping '<' keeps printed copy from terminating the inert JSON script.
    let initial = serde_json::json!({ "story": story, "issue": issue, "corrections": corrections })
        .to_string()
        .replace('<', "\\u003c");
    Ok(format!(
        r#"{before}<div id="root">{body}</div><script id="printed-clipping" type="application/json">{initial}</script>{after}"#
    ))
}

fn valid_art(src: &str) -> bool {
    (src.starts_with("/art/") || src.starts_with("/v1/"))
        && !src.contains("..")
        && src
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._-%".contains(&c))
}

fn photograph(image: &PressImage) -> String {
    let src = escape(&image.src);
    let alt = escape(&image.alt);
    let landscape = if src.starts_with("/v1/public/universes/") {
        " data-landscape"
    } else {
        ""
    };
    let caption = image.caption.trim();
    let credit = caption == "AI-generated editorial illustration based on the published account."
        || (caption
            .starts_with("AI-generated editorial illustration using game reference artwork for ")
            && caption.ends_with('.'));
    let caption = if caption.is_empty() || credit {
        String::new()
    } else {
        format!(
            "<figcaption>{}</figcaption>",
            escape(&press_inline_text(caption))
        )
    };
    format!(
        r#"<figure class="photograph"{landscape}><div><img src="{src}" alt="{alt}"></div>{caption}</figure>"#
    )
}

fn correction_links(base: &str, corrections: &[ClippingCorrection]) -> String {
    if corrections.is_empty() {
        return String::new();
    }
    let title = if corrections.len() == 1 {
        "Published correction"
    } else {
        "Published corrections"
    };
    let items: String = corrections
        .iter()
        .map(|c| {
            format!(
                r#"<li><a href="{base}/clippings/{}">{}</a></li>"#,
                c.id,
                escape(&press_inline_text(&c.headline))
            )
        })
        .collect();
    format!(
        r#"<aside class="corrections" aria-label="Published corrections"><h3>{title}</h3><ul>{items}</ul></aside>"#
    )
}

fn article_body(
    u: Uuid,
    story: &Clipping,
    issue: &EditionSummary,
    corrections: &[ClippingCorrection],
    photo: Option<&PressImage>,
) -> Result<String, ServiceError> {
    let base = format!("/newspaper/{u}");
    let byline = escape(&story.byline);
    let author = match story.author_id {
        Some(id) => format!(r#"<a href="{base}/authors/{id}">{byline}</a>"#),
        None => byline,
    };
    let published = DateTime::from_timestamp_millis(issue.published_at)
        .ok_or(ServiceError::InvariantFailure)?;
    let section = story.section.trim();
    Ok(format!(
        include_str!("clipping.html"),
        u = u,
        base = base,
        id = story.id,
        edition = story.edition,
        number = issue.number,
        masthead = escape(issue.masthead.trim()),
        date = published.format("%A, %B %-d, %Y"),
        iso_date = published.to_rfc3339(),
        rehearsal = if issue.rehearsal {
            " · Time-advanced development edition"
        } else {
            ""
        },
        section = escape(section),
        section_query = utf8_percent_encode(section, NON_ALPHANUMERIC),
        headline = escape(&press_inline_text(&story.headline)),
        author = author,
        dek = if story.dek.is_empty() {
            String::new()
        } else {
            format!(
                r#"<p class="dek">{}</p>"#,
                escape(&press_inline_text(&story.dek))
            )
        },
        corrections = correction_links(&base, corrections),
        photo = photo.map(photograph).unwrap_or_default(),
        paragraphs = markdown::body(&story.body),
        original = story
            .corrects
            .map(|id| format!(r#"<a href="{base}/clippings/{id}">Read the original clipping</a>"#))
            .unwrap_or_default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_breaks_keep_markers_and_only_literal_backslashes() {
        assert_eq!(
            press_inline_text("10. **Ships**\\\r\n- from `Pilot`"),
            "10. Ships - from Pilot"
        );
        assert_eq!(press_inline_text("First\\\\\n# Next"), "First\\ # Next");
        assert_eq!(press_inline_text("`A\\\nB`"), "A\\ B");
    }
    #[test]
    fn shared_document_contains_the_complete_printed_article_before_javascript_runs() {
        let u = Uuid::new_v4();
        let clipping = Clipping {
            mentions: Vec::new(),
            author_id: Some(Uuid::new_v4()),
            id: Uuid::new_v4(),
            edition: Uuid::new_v4(),
            byline: "Vera".into(),
            section: "News & trade".into(),
            headline: "<Fuel> & salvage".into(),
            dek: "10. **Ships** from `Red Star`".into(),
            body: format!(
                "{}**Delivered.**\n\nThe final </script> & paragraph.",
                "Cargo arrives. ".repeat(30)
            ),
            image: Some(PressImage {
                src: "/art/debris/debris-large.webp".into(),
                alt: "\"Fleet\"".into(),
                caption: "Debris".into(),
            }),
            corrects: Some(Uuid::new_v4()),
        };
        let issue = EditionSummary {
            id: clipping.edition,
            number: 12,
            published_at: 1796212800000,
            masthead: "The Record".into(),
            rehearsal: false,
            headline: clipping.headline.clone(),
        };
        let correction = ClippingCorrection {
            id: Uuid::new_v4(),
            headline: "Follow-up & figures".into(),
        };
        let html = render(
            include_str!("../../../../apps/web/index.html"),
            "https://game.test",
            u,
            &clipping,
            &issue,
            std::slice::from_ref(&correction),
        )
        .unwrap();
        assert!(html.contains("<title>&lt;Fuel&gt; &amp; salvage</title>"));
        assert!(html.contains("content=\"&quot;Fleet&quot;\""));
        assert!(html.contains("https://game.test/art/debris/debris-large.webp"));
        assert!(html.contains(&format!(
            "https://game.test/newspaper/{u}/clippings/{}",
            clipping.id
        )));
        let (content, initial) = html
            .split_once(r#"<script id="printed-clipping" type="application/json">"#)
            .unwrap();
        let body = content.split_once("<body>").unwrap().1;
        assert!(body.contains("<h1>&lt;Fuel&gt; &amp; salvage</h1>"));
        assert!(body.contains("10. Ships from Red Star</p>"));
        assert!(content.contains(r#"name="description" content="10. Ships from Red Star""#));
        assert!(body.contains("Edition No. 12 · <time"));
        assert!(body.contains("Wednesday, December 2, 2026 UTC</time>"));
        assert!(body.contains(&format!(
            r#"href="/newspaper/{u}/authors/{}">Vera</a>"#,
            clipping.author_id.unwrap()
        )));
        assert!(body.contains("sections?name=News%20%26%20trade\">News &amp; trade</a>"));
        assert!(body.contains(&format!(
            r#"<div class="copy"><p>{}<strong>Delivered.</strong></p><p>The final &lt;/script&gt; &amp; paragraph.</p></div>"#,
            "Cargo arrives. ".repeat(30)
        )));
        assert!(
            body.contains(r#"<img src="/art/debris/debris-large.webp" alt="&quot;Fleet&quot;">"#)
        );
        assert!(body.contains("<figcaption>Debris</figcaption>"));
        assert!(body.contains(&format!(
            "/clippings/{}\">Follow-up &amp; figures</a>",
            correction.id
        )));
        assert!(body.contains(&format!(
            "/clippings/{}\">Read the original clipping</a>",
            clipping.corrects.unwrap()
        )));
        let (json, _) = initial.split_once("</script>").unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(json).unwrap()["story"]["body"],
            clipping.body
        );
        assert_eq!(html.matches("property=\"og:title\"").count(), 1);
    }

    #[test]
    fn images_only_embed_local_press_art_and_hide_legacy_production_captions() {
        for src in [
            "https://elsewhere.test/image",
            "//elsewhere.test/art/ship",
            "/v1/../page",
            "/art/bad\"src",
        ] {
            assert!(!valid_art(src));
        }
        let image = PressImage {
            src: "/v1/public/universes/example/newspaper/art/example".into(),
            alt: "Ship".into(),
            caption: "AI-generated editorial illustration based on the published account.".into(),
        };
        assert!(valid_art(&image.src));
        assert!(!photograph(&image).contains("figcaption"));
        assert!(correction_links("/newspaper/example", &[]).is_empty());
    }
}
