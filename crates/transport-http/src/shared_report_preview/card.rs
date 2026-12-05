use super::{SharedReport, printed::address, side};
use crate::location_card::{asset, bounded, escape, png, render_options, size};
use std::path::Path;

pub(super) struct ReportCard {
    pub kind: &'static str,
    pub heading: String,
    pub opponent: String,
    pub outcome: &'static str,
    pub coordinates: Option<String>,
    detail: String,
    art: &'static str,
}

impl ReportCard {
    pub fn new(report: &SharedReport) -> Self {
        let p = &report.payload;
        let target = &p["target"];
        match p["kind"].as_str() {
            Some("Combat") => {
                let rounds = p["rounds"].as_array().map_or(0, Vec::len);
                Self {
                    kind: "Combat report",
                    heading: side(report, "Attacker"),
                    opponent: side(report, "Defender"),
                    outcome: match p["outcome"].as_str() {
                        Some("AttackerVictory") => "Attacker victory",
                        Some("DefenderVictory") => "Defender victory",
                        Some("MutualDestruction") => "Mutual destruction",
                        Some("Draw") => "Draw",
                        _ => "Outcome unavailable",
                    },
                    coordinates: address(target),
                    detail: format!("{rounds} {}", if rounds == 1 { "round" } else { "rounds" }),
                    art: "battlecruiser",
                }
            }
            Some("ContactLost") => Self {
                kind: "Contact lost",
                heading: "Contact lost".into(),
                opponent: String::new(),
                outcome: "Contact was lost with the attacking fleet. The defender’s outcome is unknown",
                coordinates: address(target),
                detail: "Last fleet transmission".into(),
                art: "light-fighter",
            },
            _ => Self {
                kind: "Espionage report",
                heading: target["name"].as_str().unwrap_or("Espionage report").into(),
                opponent: String::new(),
                outcome: "Intelligence from a single observation",
                coordinates: address(&target["coordinates"]),
                detail: target["owner"]
                    .as_str()
                    .and_then(|owner| report.player_names.get(owner))
                    .cloned()
                    .unwrap_or_default(),
                art: "espionage-probe",
            },
        }
    }
    pub fn render(&self, assets: &str) -> Result<Vec<u8>, String> {
        let options = render_options();
        let root = Path::new(assets);
        let background = asset(root, "art/atlas/atmosphere-1600.webp", "image/webp")?;
        let ship = asset(
            root,
            &format!("art/atlas/objects/{}-640.webp", self.art),
            "image/webp",
        )?;
        let mark = asset(root, "brand-mark.svg", "image/svg+xml")?;
        let line = |name: &str, y, max| -> Result<String, String> {
            let text = bounded(name, 36);
            let scale = size(&text, max, 640., 0., 700, &options)?;
            Ok(format!(
                r##"<text x="60" y="{y}" fill="#f8f4eb" font-size="{scale}" font-weight="700">{}</text>"##,
                escape(&text)
            ))
        };
        let headline = if self.opponent.is_empty() {
            line(&self.heading, 330, 76.)?
        } else {
            format!(
                r##"{}<path d="M62 306h30m50 0h96" stroke="#a68d62"/><text x="102" y="312" font-size="18" fill="#d4bc91">vs</text>{}"##,
                line(&self.heading, 270, 78.)?,
                line(&self.opponent, 400, 78.)?
            )
        };
        let kind = if self.kind == "Contact lost" {
            "Combat report"
        } else {
            self.kind
        }
        .to_uppercase();
        let footer = if self.kind == "Combat report" {
            self.outcome
        } else {
            &self.detail
        };
        let footer = escape(&bounded(footer, 40));
        let detail = if self.kind == "Combat report" {
            self.detail.to_uppercase()
        } else {
            String::new()
        };
        let at = escape(self.coordinates.as_deref().unwrap_or(""));
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630">
          <defs><linearGradient id="shade"><stop stop-color="#06101a" stop-opacity=".95"/><stop offset=".52" stop-color="#091727" stop-opacity=".87"/><stop offset="1" stop-color="#122b40" stop-opacity=".32"/></linearGradient></defs>
          <rect width="1200" height="630" fill="#091320"/><image href="{background}" x="0" y="-60" width="1200" height="750"/><rect width="1200" height="630" fill="url(#shade)"/>
          <g fill="none" stroke="#84abc0" opacity=".4"><circle cx="935" cy="310" r="196"/><circle cx="935" cy="310" r="210" stroke-dasharray="2 10"/><path d="M680 310h70m370 0h70M935 60v68m0 368v46"/></g>
          <image href="{ship}" x="671" y="60" width="510" height="510"/>
          <image href="{mark}" x="56" y="40" width="50" height="50"/>
          <g font-family="IBM Plex Sans"><text x="122" y="73" font-size="22" letter-spacing="3" fill="#ded2bc">ORBIT IMPERIUM</text>
          <text x="62" y="167" font-size="20" letter-spacing="4" fill="#e2c291">{kind}</text>{headline}
          <text x="62" y="472" fill="#b9d3e5" font-size="32">{at}</text>
          <path d="M60 532h1080" stroke="#8a9fae" opacity=".5"/><text x="62" y="586" font-size="33" fill="#e4c99b">{footer}</text>
          <text x="1140" y="582" text-anchor="end" font-size="21" letter-spacing="3" fill="#aabfce">{detail}</text></g></svg>"##
        );
        png(&svg, &options)
    }
}
