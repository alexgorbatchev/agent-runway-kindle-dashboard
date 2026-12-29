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
    pub error_banner: Option<String>,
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

struct HotspotLayout {
    s1_y: f64,
    s1_h: f64,
    s1_pad_top: f64,
    qr1_y: f64,
    qr1_size: f64,
    field_h: f64,
    ssid_label_y: f64,
    ssid_box_y: f64,
    ssid_text_y: f64,
    pass_label_y: f64,
    pass_box_y: f64,
    pass_text_y: f64,
    hint1_y: f64,
    hint2_y: f64,
    s2_y: f64,
    s2_h: f64,
    s2_pad_top: f64,
    qr2_y: f64,
    s2_body1_y: f64,
    s2_body2_y: f64,
    url_box_y: f64,
    url_box_h: f64,
    url_text_y: f64,
    s3_y: f64,
}

impl HotspotLayout {
    const fn for_banner(has_banner: bool) -> Self {
        if has_banner {
            Self {
                s1_y: 178.0,
                s1_h: 516.0,
                s1_pad_top: 28.0,
                qr1_y: 304.0,
                qr1_size: 360.0,
                field_h: 68.0,
                ssid_label_y: 342.0,
                ssid_box_y: 356.0,
                ssid_text_y: 400.0,
                pass_label_y: 470.0,
                pass_box_y: 484.0,
                pass_text_y: 528.0,
                hint1_y: 598.0,
                hint2_y: 624.0,
                s2_y: 718.0,
                s2_h: 356.0,
                s2_pad_top: 28.0,
                qr2_y: 798.0,
                s2_body1_y: 842.0,
                s2_body2_y: 872.0,
                url_box_y: 900.0,
                url_box_h: 70.0,
                url_text_y: 945.0,
                s3_y: 1098.0,
            }
        } else {
            Self {
                s1_y: 96.0,
                s1_h: 560.0,
                s1_pad_top: 32.0,
                qr1_y: 238.0,
                qr1_size: 368.0,
                field_h: 72.0,
                ssid_label_y: 290.0,
                ssid_box_y: 306.0,
                ssid_text_y: 352.0,
                pass_label_y: 430.0,
                pass_box_y: 446.0,
                pass_text_y: 492.0,
                hint1_y: 566.0,
                hint2_y: 592.0,
                s2_y: 704.0,
                s2_h: 364.0,
                s2_pad_top: 32.0,
                qr2_y: 784.0,
                s2_body1_y: 836.0,
                s2_body2_y: 866.0,
                url_box_y: 896.0,
                url_box_h: 72.0,
                url_text_y: 942.0,
                s3_y: 1096.0,
            }
        }
    }
}

/// Builds the SVG markup for the Wi-Fi setup hotspot screen.
pub fn build_hotspot_svg(config: &HotspotScreenConfig) -> Result<String> {
    let error_banner = config
        .error_banner
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let l = HotspotLayout::for_banner(error_banner.is_some());

    let wifi_payload = wifi_qr_payload(&config.ssid, &config.password);
    let wifi_qr = render_qr_group(&wifi_payload, 64.0, l.qr1_y, l.qr1_size)
        .context("failed to encode Wi-Fi QR code")?;
    let url_qr = render_qr_group(&config.portal_url, 754.0, l.qr2_y, 248.0)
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
<text x="34" y="60" font-family="{FONT_FAMILY}" font-size="38" font-weight="700" fill="#000000">Agent Runway</text>
<text x="336" y="59" font-family="{FONT_FAMILY}" font-size="19" font-weight="400" fill="#555555">Wi-Fi setup</text>
<rect x="758" y="26" width="280" height="44" rx="7" fill="#000000"/>
<text x="898" y="55" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="19" font-weight="700" fill="#ffffff">Hotspot active</text>
"##
    );

    if let Some(banner) = error_banner {
        let truncated = truncate_banner(banner, 62);
        let _ = write!(
            out,
            r##"<rect x="34" y="92" width="1004" height="68" rx="12" fill="#000000"/>
<rect x="41" y="99" width="990" height="54" rx="7" fill="none" stroke="#ffffff" stroke-width="2"/>
<path d="M80 110 L96 138 L64 138 Z" fill="#ffffff" stroke="#ffffff" stroke-width="3" stroke-linejoin="round"/>
<rect x="78.2" y="119" width="3.6" height="10" rx="1.5" fill="#000000"/>
<circle cx="80" cy="133.5" r="2.1" fill="#000000"/>
<text x="114" y="133" font-family="{FONT_FAMILY}" font-size="21" font-weight="700" fill="#ffffff">{banner}</text>
"##,
            banner = escape_xml(&truncated),
        );
    }

    write_step1_card(&mut out, config, &l, &wifi_qr);
    write_step2_and_step3_cards(&mut out, &config.portal_url, &l, &url_qr, &timeout_label);
    Ok(out)
}

fn write_step1_card(
    out: &mut String,
    config: &HotspotScreenConfig,
    l: &HotspotLayout,
    wifi_qr: &str,
) {
    let badge_y = l.s1_y + l.s1_pad_top;
    let _ = write!(
        out,
        r##"<rect x="34" y="{s1_y}" width="1004" height="{s1_h}" rx="16" fill="#ffffff" stroke="#000000" stroke-width="3"/>
<rect x="64" y="{badge_y}" width="44" height="44" rx="8" fill="#000000"/>
<text x="86" y="{badge_text_y}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#ffffff">1</text>
<text x="128" y="{title_y}" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">Join the Kindle setup Wi-Fi</text>
<text x="128" y="{sub_y}" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">Scan the QR code with your phone camera or connect manually.</text>
<rect x="64" y="{qr1_y}" width="{qr1_size}" height="{qr1_size}" rx="12" fill="#ffffff" stroke="#000000" stroke-width="2.5"/>
{wifi_qr}
<text x="470" y="{ssid_label_y}" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="#555555">NETWORK (SSID)</text>
<rect x="470" y="{ssid_box_y}" width="532" height="{field_h}" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="494" y="{ssid_text_y}" font-family="{FONT_FAMILY}" font-size="28" font-weight="700" fill="#000000">{ssid}</text>
"##,
        s1_y = l.s1_y,
        s1_h = l.s1_h,
        badge_text_y = badge_y + 31.0,
        title_y = badge_y + 32.0,
        sub_y = badge_y + 68.0,
        qr1_y = l.qr1_y,
        qr1_size = l.qr1_size,
        ssid_label_y = l.ssid_label_y,
        ssid_box_y = l.ssid_box_y,
        field_h = l.field_h,
        ssid_text_y = l.ssid_text_y,
        ssid = escape_xml(&config.ssid),
    );

    if config.password.is_empty() {
        let _ = write!(
            out,
            r##"<text x="470" y="{pass_label_y}" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="#555555">SECURITY</text>
<rect x="470" y="{pass_box_y}" width="532" height="{field_h}" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="494" y="{pass_text_y}" font-family="{FONT_FAMILY}" font-size="28" font-weight="700" fill="#000000">Open (no password)</text>
"##,
            pass_label_y = l.pass_label_y,
            pass_box_y = l.pass_box_y,
            field_h = l.field_h,
            pass_text_y = l.pass_text_y,
        );
    } else {
        let _ = write!(
            out,
            r##"<text x="470" y="{pass_label_y}" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="#555555">PASSWORD</text>
<rect x="470" y="{pass_box_y}" width="532" height="{field_h}" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="494" y="{pass_text_y}" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">{password}</text>
"##,
            pass_label_y = l.pass_label_y,
            pass_box_y = l.pass_box_y,
            field_h = l.field_h,
            pass_text_y = l.pass_text_y,
            password = escape_xml(&config.password),
        );
    }

    let _ = write!(
        out,
        r##"<text x="470" y="{hint1_y}" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#333333">Keep this device nearby while you</text>
<text x="470" y="{hint2_y}" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#333333">pick your new Wi-Fi network.</text>
"##,
        hint1_y = l.hint1_y,
        hint2_y = l.hint2_y,
    );
}

fn write_step2_and_step3_cards(
    out: &mut String,
    portal_url: &str,
    l: &HotspotLayout,
    url_qr: &str,
    timeout_label: &str,
) {
    let s2_badge_y = l.s2_y + l.s2_pad_top;
    let s3_badge_y = l.s3_y + 32.0;
    let _ = write!(
        out,
        r##"<rect x="34" y="{s2_y}" width="1004" height="{s2_h}" rx="16" fill="#ffffff" stroke="#000000" stroke-width="3"/>
<rect x="64" y="{s2_badge_y}" width="44" height="44" rx="8" fill="#000000"/>
<text x="86" y="{s2_badge_text_y}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#ffffff">2</text>
<text x="128" y="{s2_title_y}" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">Open the Wi-Fi setup page</text>
<text x="64" y="{s2_body1_y}" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">Most phones open setup automatically after</text>
<text x="64" y="{s2_body2_y}" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">joining. If not, scan the QR code or visit:</text>
<rect x="64" y="{url_box_y}" width="654" height="{url_box_h}" rx="10" fill="#f3f3f3" stroke="#000000" stroke-width="2"/>
<text x="88" y="{url_text_y}" font-family="{FONT_FAMILY}" font-size="28" font-weight="700" fill="#000000">{portal_url}</text>
<text x="64" y="1014" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#555555">Select your Wi-Fi network, enter its password,</text>
<text x="64" y="1040" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#555555">and tap Save and connect.</text>
<rect x="754" y="{qr2_y}" width="248" height="248" rx="12" fill="#ffffff" stroke="#000000" stroke-width="2.5"/>
{url_qr}
<rect x="34" y="{s3_y}" width="1004" height="170" rx="16" fill="#ffffff" stroke="#000000" stroke-width="3"/>
<rect x="64" y="{s3_badge_y}" width="44" height="44" rx="8" fill="#000000"/>
<text x="86" y="{s3_badge_text_y}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#ffffff">3</text>
<text x="128" y="{s3_title_y}" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="#000000">Automatic reconnect</text>
<text x="128" y="{s3_body1_y}" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">Once saved, the Kindle closes this hotspot, joins your</text>
<text x="128" y="{s3_body2_y}" font-family="{FONT_FAMILY}" font-size="20" font-weight="400" fill="#333333">new Wi-Fi network, and refreshes the dashboard.</text>
<rect x="34" y="1296" width="1004" height="114" rx="16" fill="#000000"/>
<text x="536" y="1344" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="22" font-weight="700" fill="#ffffff">Hotspot closes automatically after {timeout_label}</text>
<text x="536" y="1382" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="18" font-weight="400" fill="#f0f0f0">Press and hold the screen for 4 seconds anytime to reopen Wi-Fi setup</text>
</svg>"##,
        s2_y = l.s2_y,
        s2_h = l.s2_h,
        s2_badge_text_y = s2_badge_y + 31.0,
        s2_title_y = s2_badge_y + 32.0,
        s2_body1_y = l.s2_body1_y,
        s2_body2_y = l.s2_body2_y,
        url_box_y = l.url_box_y,
        url_box_h = l.url_box_h,
        url_text_y = l.url_text_y,
        portal_url = escape_xml(portal_url),
        qr2_y = l.qr2_y,
        s3_y = l.s3_y,
        s3_badge_text_y = s3_badge_y + 31.0,
        s3_title_y = s3_badge_y + 32.0,
        s3_body1_y = s3_badge_y + 74.0,
        s3_body2_y = s3_badge_y + 104.0,
    );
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

fn truncate_banner(raw: &str, max_chars: usize) -> String {
    let count = raw.chars().count();
    if count <= max_chars {
        return raw.to_owned();
    }
    let prefix: String = raw.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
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
                error_banner: None,
            },
        )
        .unwrap();

        let decoder = png::Decoder::new(hotspot_png.as_slice());
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().width, DEFAULT_WIDTH);
        assert_eq!(reader.info().height, DEFAULT_HEIGHT);
        assert_eq!(reader.info().color_type, png::ColorType::Grayscale);

        let error_svg = build_hotspot_svg(&HotspotScreenConfig {
            ssid: "Kindle-Runway-Setup".to_owned(),
            password: "runway-setup-42".to_owned(),
            portal_url: "http://192.168.4.1".to_owned(),
            timeout_secs: 300,
            error_banner: Some(
                "Could not connect to Studio-WiFi-Very-Long-Enterprise-Network-Name — check password"
                    .to_owned(),
            ),
        })
        .unwrap();
        assert!(error_svg.contains("Could not connect to Studio-WiFi"));
        assert!(error_svg.contains("M80 110 L96 138 L64 138 Z"));
        assert!(error_svg.contains('…'));

        let open_svg = build_hotspot_svg(&HotspotScreenConfig {
            ssid: "Kindle & <Setup>".to_owned(),
            password: String::new(),
            portal_url: "http://192.168.4.1".to_owned(),
            timeout_secs: 45,
            error_banner: None,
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
