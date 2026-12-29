use crate::{
    render::Renderer,
    svg::{DEFAULT_HEIGHT, DEFAULT_WIDTH},
};
use anyhow::{Context, Result};
use qrcode::{Color, QrCode};
use std::fmt::Write as _;

const FONT_FAMILY: &str = "Maple Mono Normal NL, monospace";

/// Configuration for the e-ink Wi-Fi setup hotspot instruction screen.
#[derive(Debug, Clone)]
pub struct HotspotScreenConfig {
    pub ssid: String,
    pub password: String,
    pub portal_url: String,
    pub timeout_secs: u64,
}

/// Renders the Wi-Fi setup hotspot screen (QR codes + credentials + steps) as 1072x1448 grayscale PNG.
pub fn render_hotspot_png(renderer: &Renderer, config: &HotspotScreenConfig) -> Result<Vec<u8>> {
    let svg = build_hotspot_svg(config)?;
    renderer.rasterize_svg_to_grayscale_png(&svg, DEFAULT_WIDTH, DEFAULT_HEIGHT)
}

/// Renders a full-screen status card (e.g., while reconnecting to a newly saved network) as 1072x1448 grayscale PNG.
pub fn render_status_png(
    renderer: &Renderer,
    title: &str,
    highlight: &str,
    detail: &str,
) -> Result<Vec<u8>> {
    let svg = build_status_svg(title, highlight, detail);
    renderer.rasterize_svg_to_grayscale_png(&svg, DEFAULT_WIDTH, DEFAULT_HEIGHT)
}

/// Formats a standard `WIFI:` QR payload with proper backslash escaping.
#[must_use]
pub fn wifi_qr_payload(ssid: &str, password: &str) -> String {
    let esc_ssid = escape_wifi_field(ssid);
    if password.is_empty() {
        format!("WIFI:T:nopass;S:{esc_ssid};;")
    } else {
        let esc_pass = escape_wifi_field(password);
        format!("WIFI:T:WPA;S:{esc_ssid};P:{esc_pass};;")
    }
}

/// Builds the SVG markup for the Wi-Fi setup hotspot screen.
pub fn build_hotspot_svg(config: &HotspotScreenConfig) -> Result<String> {
    let wifi_payload = wifi_qr_payload(&config.ssid, &config.password);
    let wifi_qr = render_qr_group(&wifi_payload, 64.0, 238.0, 368.0)
        .context("failed to encode Wi-Fi QR code")?;
    let url_qr = render_qr_group(&config.portal_url, 754.0, 784.0, 248.0)
        .context("failed to encode portal URL QR code")?;

    let timeout_mins = config.timeout_secs.div_ceil(60).max(1);
    let timeout_label = if timeout_mins == 1 {
        "1 min".to_owned()
    } else {
        format!("{timeout_mins} min")
    };

    let mut out = String::with_capacity(24_000);
    let _ = write!(
        out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{DEFAULT_WIDTH}" height="{DEFAULT_HEIGHT}" viewBox="0 0 {DEFAULT_WIDTH} {DEFAULT_HEIGHT}">
<rect width="{DEFAULT_WIDTH}" height="{DEFAULT_HEIGHT}" fill="#ffffff"/>
"##
    );

    // Header matching dashboard styling
    let _ = write!(
        out,
        r##"<text x="34" y="60" font-family="{FONT_FAMILY}" font-size="38" font-weight="700" fill="#000000">Agent Runway</text>
<text x="336" y="59" font-family="{FONT_FAMILY}" font-size="19" font-weight="400" fill="#555555">Wi-Fi setup</text>
<rect x="758" y="26" width="280" height="44" rx="7" fill="#000000"/>
<text x="898" y="55" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="19" font-weight="700" fill="#ffffff">Hotspot active</text>
"##
    );

    // Step 1 card: Join Kindle hotspot
    let _ = write!(
        out,
        r##"<rect x="34" y="96" width="1004" height="560" rx="16" fill="#ffffff" stroke="#000000" stroke-width="3"/>
<rect x="64" y="128" width="44" height="44" rx="8" fill="#000000"/>
<text x="86" y="159" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#ffffff">1</text>
<text x="128" y="160" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">Join the Kindle setup Wi-Fi</text>
<text x="128" y="198" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">Scan the QR code with your phone camera or connect manually.</text>
<rect x="64" y="238" width="368" height="368" rx="12" fill="#ffffff" stroke="#000000" stroke-width="2.5"/>
{wifi_qr}
<text x="470" y="290" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="#555555">NETWORK (SSID)</text>
<rect x="470" y="306" width="532" height="72" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="494" y="352" font-family="{FONT_FAMILY}" font-size="28" font-weight="700" fill="#000000">{ssid}</text>
"##,
        ssid = escape_xml(&config.ssid),
    );

    if config.password.is_empty() {
        let _ = write!(
            out,
            r##"<text x="470" y="430" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="#555555">SECURITY</text>
<rect x="470" y="446" width="532" height="72" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="494" y="492" font-family="{FONT_FAMILY}" font-size="28" font-weight="700" fill="#000000">Open (no password)</text>
"##
        );
    } else {
        let _ = write!(
            out,
            r##"<text x="470" y="430" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="#555555">PASSWORD</text>
<rect x="470" y="446" width="532" height="72" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="494" y="492" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">{password}</text>
"##,
            password = escape_xml(&config.password),
        );
    }

    let _ = write!(
        out,
        r##"<text x="470" y="566" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#333333">Keep this device nearby while you</text>
<text x="470" y="592" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#333333">pick your new Wi-Fi network.</text>
"##
    );

    // Step 2 card: Open captive portal
    let _ = write!(
        out,
        r##"<rect x="34" y="704" width="1004" height="364" rx="16" fill="#ffffff" stroke="#000000" stroke-width="3"/>
<rect x="64" y="736" width="44" height="44" rx="8" fill="#000000"/>
<text x="86" y="767" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#ffffff">2</text>
<text x="128" y="768" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">Open the Wi-Fi setup page</text>
<text x="64" y="836" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">Most phones open setup automatically after</text>
<text x="64" y="866" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">joining. If not, scan the QR code or visit:</text>
<rect x="64" y="896" width="654" height="72" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="88" y="942" font-family="{FONT_FAMILY}" font-size="28" font-weight="700" fill="#000000">{portal_url}</text>
<text x="64" y="1014" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#555555">Select your Wi-Fi network, enter its password,</text>
<text x="64" y="1040" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#555555">and tap Save and connect.</text>
<rect x="754" y="784" width="248" height="248" rx="12" fill="#ffffff" stroke="#000000" stroke-width="2.5"/>
{url_qr}
"##,
        portal_url = escape_xml(&config.portal_url),
    );

    // Step 3 card: Automatic reconnect
    let _ = write!(
        out,
        r##"<rect x="34" y="1096" width="1004" height="170" rx="16" fill="#ffffff" stroke="#000000" stroke-width="3"/>
<rect x="64" y="1128" width="44" height="44" rx="8" fill="#000000"/>
<text x="86" y="1159" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#ffffff">3</text>
<text x="128" y="1160" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">Automatic reconnect</text>
<text x="128" y="1202" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">Once saved, the Kindle closes this hotspot, joins your</text>
<text x="128" y="1232" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">new Wi-Fi network, and refreshes the dashboard.</text>
"##
    );

    // Inverted dark footer bar
    let _ = write!(
        out,
        r##"<rect x="34" y="1296" width="1004" height="114" rx="16" fill="#000000"/>
<text x="536" y="1344" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="22" font-weight="700" fill="#ffffff">Hotspot closes automatically after {timeout_label}</text>
<text x="536" y="1382" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#f0f0f0">Press and hold the screen for 4 seconds anytime to reopen Wi-Fi setup</text>
</svg>"##
    );

    Ok(out)
}

/// Builds the SVG markup for a centered e-ink status screen (e.g., connecting to Wi-Fi).
#[must_use]
pub fn build_status_svg(title: &str, highlight: &str, detail: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{DEFAULT_WIDTH}" height="{DEFAULT_HEIGHT}" viewBox="0 0 {DEFAULT_WIDTH} {DEFAULT_HEIGHT}">
<rect width="{DEFAULT_WIDTH}" height="{DEFAULT_HEIGHT}" fill="#ffffff"/>
<text x="34" y="60" font-family="{FONT_FAMILY}" font-size="38" font-weight="700" fill="#000000">Agent Runway</text>
<text x="336" y="59" font-family="{FONT_FAMILY}" font-size="19" font-weight="400" fill="#555555">Wi-Fi setup</text>
<rect x="758" y="26" width="280" height="44" rx="7" fill="#000000"/>
<text x="898" y="55" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="19" font-weight="700" fill="#ffffff">Reconnecting</text>
<rect x="64" y="480" width="944" height="440" rx="20" fill="#000000"/>
<text x="536" y="590" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="30" font-weight="600" fill="#f0f0f0">{title}</text>
<rect x="128" y="636" width="816" height="96" rx="12" fill="#ffffff"/>
<text x="536" y="698" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="36" font-weight="700" fill="#000000">{highlight}</text>
<text x="536" y="810" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="22" font-weight="400" fill="#ffffff">{detail}</text>
<rect x="34" y="1296" width="1004" height="114" rx="16" fill="#000000"/>
<text x="536" y="1361" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="19" font-weight="400" fill="#f0f0f0">Press and hold the screen for 4 seconds anytime to reopen Wi-Fi setup</text>
</svg>"##,
        title = escape_xml(title),
        highlight = escape_xml(highlight),
        detail = escape_xml(detail),
    )
}

fn render_qr_group(payload: &str, box_x: f64, box_y: f64, box_size: f64) -> Result<String> {
    let code = QrCode::new(payload.as_bytes()).context("QR payload too large or invalid")?;
    let modules = code.width();
    let quiet_zone = 2usize;
    let total_modules = modules + quiet_zone * 2;
    let cell = ((box_size - 24.0) / (total_modules as f64))
        .floor()
        .max(1.0);
    let qr_px = cell * (total_modules as f64);
    let origin_x = (box_x + (box_size - qr_px) / 2.0).round();
    let origin_y = (box_y + (box_size - qr_px) / 2.0).round();

    let mut out = String::with_capacity(modules * modules * 24);
    let _ = writeln!(out, r##"<g fill="#000000" shape-rendering="crispEdges">"##);
    for row in 0..modules {
        for col in 0..modules {
            if code[(col, row)] == Color::Dark {
                let rx = origin_x + ((col + quiet_zone) as f64) * cell;
                let ry = origin_y + ((row + quiet_zone) as f64) * cell;
                let _ = writeln!(
                    out,
                    r#"<rect x="{rx:.0}" y="{ry:.0}" width="{cell:.0}" height="{cell:.0}"/>"#
                );
            }
        }
    }
    out.push_str("</g>");
    Ok(out)
}

fn escape_wifi_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_wifi_qr_payload_for_wpa_and_open_networks() {
        assert_eq!(
            wifi_qr_payload("Kindle-Setup", "a;b:c\\d\"e,f"),
            r#"WIFI:T:WPA;S:Kindle-Setup;P:a\;b\:c\\d\"e\,f;;"#
        );
        assert_eq!(
            wifi_qr_payload("Open-Net", ""),
            "WIFI:T:nopass;S:Open-Net;;"
        );
    }

    #[test]
    fn renders_hotspot_and_status_screens_as_1072x1448_grayscale_png() {
        let renderer = Renderer::new();
        let hotspot_png = render_hotspot_png(
            &renderer,
            &HotspotScreenConfig {
                ssid: "Kindle-Runway-Setup".to_owned(),
                password: "runway-setup-42".to_owned(),
                portal_url: "http://192.168.4.1".to_owned(),
                timeout_secs: 300,
            },
        )
        .unwrap();

        let decoder = png::Decoder::new(hotspot_png.as_slice());
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().width, DEFAULT_WIDTH);
        assert_eq!(reader.info().height, DEFAULT_HEIGHT);
        assert_eq!(reader.info().color_type, png::ColorType::Grayscale);

        let open_svg = build_hotspot_svg(&HotspotScreenConfig {
            ssid: "Kindle & <Setup>".to_owned(),
            password: String::new(),
            portal_url: "http://192.168.4.1".to_owned(),
            timeout_secs: 45,
        })
        .unwrap();
        assert!(open_svg.contains("Open (no password)"));
        assert!(open_svg.contains("Kindle &amp; &lt;Setup&gt;"));
        assert!(open_svg.contains("1 min"));

        let status_png = render_status_png(
            &renderer,
            "Connecting to Wi-Fi",
            "Studio-WiFi",
            "Returning to normal mode and refreshing dashboard",
        )
        .unwrap();
        assert!(status_png.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
