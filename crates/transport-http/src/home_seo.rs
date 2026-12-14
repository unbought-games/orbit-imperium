//! Public discovery files and route-scoped metadata use the configured browser
//! origin, never Host/Forwarded headers or the official service's hardcoded URL.
const HEAD: &str = include_str!("../assets/home-head.html");

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(super) fn with_origin(template: &str, origin: &str) -> String {
    let json = serde_json::to_string(origin).expect("string serialization");
    template
        .replace(
            "__ORBIT_ORIGIN_JSON__",
            &json[1..json.len() - 1].replace('<', "\\u003c"),
        )
        .replace("__ORBIT_ORIGIN__", &escape(origin))
}

pub(super) fn head(origin: &str) -> String {
    with_origin(HEAD, origin)
}

pub(super) fn decorate(html: String, origin: &str) -> String {
    html.replace("<title>Orbit Imperium</title>", &head(origin))
}

// Read once alongside the static site. Older builds have no page inventory.
pub(super) fn sitemap(assets: &str, origin: &str) -> String {
    let paths = std::fs::read_to_string(std::path::Path::new(assets).join("wiki/pages.txt"))
        .unwrap_or_else(|_| "/wiki/".into());
    let origin = escape(origin);
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    for path in std::iter::once("/").chain(paths.lines()) {
        xml.push_str(&format!("<url><loc>{origin}{}</loc></url>\n", escape(path)));
    }
    xml.push_str("</urlset>\n");
    xml
}

pub(super) fn discovery(path: &str, origin: &str, sitemap: &str) -> Option<(&'static str, String)> {
    match path {
        "/llms.txt" => Some((
            "text/plain; charset=utf-8",
            format!(
                "# Orbit Imperium\n\n- [Player wiki]({origin}/wiki/)\n- [API documentation]({origin}/docs/llms.txt)\n"
            ),
        )),
        "/robots.txt" => Some((
            "text/plain; charset=utf-8",
            format!("User-agent: *\nAllow: /\n\nSitemap: {origin}/sitemap.xml\n"),
        )),
        "/sitemap.xml" => Some(("application/xml; charset=utf-8", sitemap.to_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_uses_the_self_hosted_origin_and_valid_structured_data() {
        let output = head("https://community.example:8443");
        assert!(output.contains("rel=\"canonical\" href=\"https://community.example:8443/\""));
        assert!(!output.contains("orbitimperium.com"));
        assert!(!output.contains("__ORBIT_ORIGIN"));
        let json = output
            .split("type=\"application/ld+json\">")
            .nth(1)
            .unwrap()
            .split("</script>")
            .next()
            .unwrap();
        let graph: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(graph["@graph"][1]["url"], "https://community.example:8443/");
        assert_eq!(graph["@graph"][1]["@type"], "VideoGame");
        assert!(graph["@graph"][1].get("aggregateRating").is_none());
    }
    #[test]
    fn metadata_never_injects_markup_from_origin() {
        let output = head("https://example.test/\"><script>&");
        assert!(!output.contains("<script>&"));
        let json = output
            .split("type=\"application/ld+json\">")
            .nth(1)
            .unwrap()
            .split("</script>")
            .next()
            .unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(json).is_ok());
    }
}
