use crate::model::{Dashboard, ForecastState, Limit, LimitChart, Provider};
use chrono::{DateTime, Datelike, Duration, TimeZone, Timelike};
use chrono_tz::Tz;
use std::fmt::Write as _;

/// Kindle Paperwhite 3 native portrait dimensions (300 PPI).
pub const DEFAULT_WIDTH: u32 = 1072;
pub const DEFAULT_HEIGHT: u32 = 1448;

const FONT_FAMILY: &str = "Maple Mono Normal NL";
const PAD_X: f64 = 34.0;
const PAD_TOP: f64 = 28.0;
const PAD_BOTTOM: f64 = 30.0;
const HEADER_HEIGHT: f64 = 40.0;
const HEADER_GAP: f64 = 16.0;
const CARD_GAP: f64 = 18.0;
/// Every Maple Mono glyph advances by this share of the font size.
const GLYPH_ADVANCE: f64 = 0.6;
/// Space between a status pill's edges and its content.
const PILL_PAD: f64 = 14.0;
/// Where a pill's text starts when an icon precedes it.
const PILL_TEXT_X: f64 = 34.0;

/// Builds the complete 1072x1448 e-ink SVG document for an Agent Runway dashboard snapshot.
#[must_use]
pub fn build_svg(dashboard: &Dashboard, tz: Tz) -> String {
    let w = f64::from(DEFAULT_WIDTH);
    let h = f64::from(DEFAULT_HEIGHT);
    let content_w = w - PAD_X * 2.0;

    let mut out = String::with_capacity(16_384);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{DEFAULT_WIDTH}" height="{DEFAULT_HEIGHT}" viewBox="0 0 {DEFAULT_WIDTH} {DEFAULT_HEIGHT}">"#
    );
    let _ = writeln!(
        out,
        r##"<rect x="0" y="0" width="{DEFAULT_WIDTH}" height="{DEFAULT_HEIGHT}" fill="#ffffff"/>"##
    );

    // Header (no bottom border line; top card border serves as the visual divider)
    let header_baseline = PAD_TOP + 30.0;
    let updated = format_iso(&dashboard.generated_at, tz);
    let flip_btn_size = 30.0;
    let flip_btn_x = w - PAD_X - flip_btn_size;
    let flip_btn_y = header_baseline - 7.0 - flip_btn_size / 2.0;
    let _ = writeln!(
        out,
        r##"<text x="{PAD_X}" y="{header_baseline}" font-family="{FONT_FAMILY}" font-size="35" font-weight="700" fill="#000000">Agent Runway</text>"##
    );
    let _ = writeln!(
        out,
        r##"<text x="{}" y="{header_baseline}" font-family="{FONT_FAMILY}" font-size="18" font-weight="600" fill="#262626">Usage &amp; burn rate</text>"##,
        PAD_X + 276.0
    );
    let _ = writeln!(
        out,
        r##"<text x="{}" y="{header_baseline}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="18" font-weight="600" fill="#111111">Updated {}</text>"##,
        flip_btn_x - 20.0,
        escape_xml(&updated)
    );
    draw_flip_button(&mut out, flip_btn_x, flip_btn_y, flip_btn_size);

    let cards_top = PAD_TOP + HEADER_HEIGHT + HEADER_GAP;
    let cards_avail_h = h - cards_top - PAD_BOTTOM;

    if dashboard.providers.is_empty() {
        draw_empty_state(&mut out, PAD_X, cards_top, content_w, cards_avail_h);
    } else {
        let count = dashboard.providers.len();
        let total_gaps = CARD_GAP * (count.saturating_sub(1) as f64);
        let usable_h = cards_avail_h - total_gaps;
        // Allocate slightly extra height to cards with active secondary rows to avoid empty voids.
        let weights: Vec<f64> = dashboard
            .providers
            .iter()
            .map(|p| 1.0 + (p.active_secondary_limits().len() as f64) * 0.13)
            .collect();
        let total_weight: f64 = weights.iter().sum();

        let mut card_y = cards_top;
        for (provider, weight) in dashboard.providers.iter().zip(weights.iter()) {
            let card_h = usable_h * (*weight / total_weight);
            draw_provider_card(&mut out, provider, PAD_X, card_y, content_w, card_h, tz);
            card_y += card_h + CARD_GAP;
        }
    }

    out.push_str("</svg>\n");
    out
}

fn draw_flip_button(out: &mut String, x: f64, y: f64, size: f64) {
    let cx = x + size / 2.0;
    let cy = y + size / 2.0;
    let r = 7.2;
    // Classic clockwise rotate icon (275-degree arc ending in a crisp top-right arrowhead)
    let start_x = cx + r * 0.966; // +15 deg below right
    let start_y = cy + r * 0.259;
    let end_x = cx + r * 0.707; // -45 deg (top-right)
    let end_y = cy - r * 0.707;
    let _ = writeln!(
        out,
        r##"<g id="flip-button"><rect x="{x:.1}" y="{y:.1}" width="{size:.1}" height="{size:.1}" rx="6" ry="6" fill="#ffffff" stroke="#000000" stroke-width="1.8"/><path d="M {start_x:.1} {start_y:.1} A {r:.1} {r:.1} 0 1 1 {end_x:.1} {end_y:.1} M {end_x:.1} {end_y:.1} L {a1x:.1} {a1y:.1} M {end_x:.1} {end_y:.1} L {a2x:.1} {a2y:.1}" fill="none" stroke="#000000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></g>"##,
        a1x = end_x - 4.4,
        a1y = end_y + 0.2,
        a2x = end_x - 0.2,
        a2y = end_y - 4.4,
    );
}

fn draw_empty_state(out: &mut String, x: f64, y: f64, w: f64, h: f64) {
    let _ = writeln!(
        out,
        r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" ry="10" fill="#ffffff" stroke="#000000" stroke-width="2"/>"##
    );
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let _ = writeln!(
        out,
        r##"<text x="{cx}" y="{cy}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="24" font-weight="700" fill="#000000">No providers reported</text>"##
    );
}

#[allow(clippy::too_many_lines)]
fn draw_provider_card(
    out: &mut String,
    provider: &Provider,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    tz: Tz,
) {
    let alert = provider.state.is_alert();
    let card_bg = if alert { "#000000" } else { "#ffffff" };
    let fg = if alert { "#ffffff" } else { "#000000" };
    let sub_fg = if alert { "#efefef" } else { "#222222" };
    let border_w = if alert { "3" } else { "2" };

    let _ = writeln!(
        out,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="10" ry="10" fill="{card_bg}" stroke="#000000" stroke-width="{border_w}"/>"##
    );

    let pad_l = 22.0;
    let pad_r = 22.0;
    let ix = x + pad_l;
    let iw = w - pad_l - pad_r;
    let ir = ix + iw;

    // 1. Card Header
    let icon_y = y + 19.0;
    draw_provider_icon(out, &provider.id, ix, icon_y, fg);

    let mut cursor_x = ix + 40.0;
    let title_y = y + 44.0;
    let _ = writeln!(
        out,
        r#"<text x="{cursor_x:.1}" y="{title_y:.1}" font-family="{FONT_FAMILY}" font-size="30" font-weight="700" fill="{fg}">{}</text>"#,
        escape_xml(&provider.name)
    );
    cursor_x += (provider.name.chars().count() as f64) * 18.2 + 14.0;

    if let Some(plan) = provider.plan.as_deref().filter(|p| !p.is_empty()) {
        let tag_w = (plan.chars().count() as f64) * 9.8 + 16.0;
        let tag_stroke = if alert { "#dddddd" } else { "#222222" };
        let _ = writeln!(
            out,
            r#"<rect x="{cursor_x:.1}" y="{:.1}" width="{tag_w:.1}" height="24" rx="4" ry="4" fill="none" stroke="{tag_stroke}" stroke-width="1.5"/>"#,
            y + 22.0
        );
        let _ = writeln!(
            out,
            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="15.5" font-weight="700" fill="{fg}">{}</text>"#,
            cursor_x + tag_w / 2.0,
            y + 38.5,
            escape_xml(plan)
        );
        cursor_x += tag_w + 14.0;
    }

    let primary = provider.primary_limit();
    // Status pill (top-right). The limit name sits beside the plan, or on the meter when a long
    // status needs that space.
    let status = status_text(provider);
    let limit_name = primary.map(|limit| clean_primary_limit_name(&limit.name));
    let name_fits = limit_name.as_ref().is_none_or(|name| {
        cursor_x + (name.chars().count() as f64) * 10.8 + 12.0
            <= ir - status_pill_width(provider.state, &status)
    });
    if let Some(name) = limit_name.as_ref().filter(|_| name_fits) {
        let _ = writeln!(
            out,
            r#"<text x="{cursor_x:.1}" y="{:.1}" font-family="{FONT_FAMILY}" font-size="18" font-weight="600" fill="{sub_fg}">{}</text>"#,
            y + 41.0,
            escape_xml(name)
        );
    }
    draw_status_pill(out, provider.state, &status, ir, y + 16.0);
    let used_label = limit_name
        .filter(|_| !name_fits)
        .map_or_else(|| "Used".to_owned(), |name| format!("{name} used"));

    let Some(limit) = primary else {
        let msg = provider.notice.as_deref().unwrap_or(&provider.detail);
        let _ = writeln!(
            out,
            r#"<text x="{ix:.1}" y="{:.1}" font-family="{FONT_FAMILY}" font-size="19" font-weight="600" fill="{sub_fg}">{}</text>"#,
            y + h / 2.0,
            escape_xml(msg)
        );
        return;
    };

    // 2. Pace Meter
    let pace_top_y = y + 79.0;
    let _ = writeln!(
        out,
        r#"<text x="{ix:.1}" y="{pace_top_y:.1}" font-family="{FONT_FAMILY}" font-size="17" font-weight="600" fill="{sub_fg}">{}</text>"#,
        escape_xml(&used_label)
    );
    let _ = writeln!(
        out,
        r#"<text x="{ir:.1}" y="{pace_top_y:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="26" font-weight="700" fill="{fg}">{}</text>"#,
        escape_xml(&limit.used)
    );

    let bar_y = y + 89.0;
    let bar_h = 16.0;
    let used_pct = limit
        .pace
        .as_ref()
        .map_or_else(|| parse_percent(&limit.used), |p| p.used_percent);
    let even_pct = limit.pace.as_ref().map(|p| p.even_percent);
    draw_pace_bar(out, ix, bar_y, iw, bar_h, used_pct, even_pct, alert);

    let sub_y = bar_y + bar_h + 22.0;
    if let Some(pace) = &limit.pace {
        if let Some(refill) = &pace.refill {
            draw_refresh_icon(out, ix, sub_y - 12.5, 14.0, sub_fg);
            let _ = writeln!(
                out,
                r#"<text x="{:.1}" y="{sub_y:.1}" font-family="{FONT_FAMILY}" font-size="16" font-weight="600" fill="{sub_fg}">{}</text>"#,
                ix + 20.0,
                escape_xml(refill)
            );
        }
        let pace_weight = if pace.label.contains("ahead") {
            "700"
        } else {
            "600"
        };
        let pace_col = if pace.label.contains("ahead") {
            fg
        } else {
            sub_fg
        };
        let _ = writeln!(
            out,
            r#"<text x="{ir:.1}" y="{sub_y:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="16" font-weight="{pace_weight}" fill="{pace_col}">{}</text>"#,
            escape_xml(&pace.label)
        );
    }

    // 3. Secondary footer geometry
    let secondary = provider.active_secondary_limits();
    let sec_row_h = 30.0;
    let sec_block_h = if secondary.is_empty() {
        0.0
    } else {
        12.0 + (secondary.len() as f64) * sec_row_h
    };
    let body_top = sub_y + 16.0;
    let body_bottom = y + h - 14.0 - sec_block_h;
    let body_h = (body_bottom - body_top).max(120.0);

    // 4. Main Body: Left Metrics (364px) + Right Chart
    let metrics_w = 364.0;
    draw_metrics_table(out, limit, ix, body_top, metrics_w, body_h, alert, tz);

    if let Some(chart) = &limit.chart {
        let chart_x = ix + metrics_w + 22.0;
        let chart_w = ir - chart_x;
        let chart_h = body_h.clamp(145.0, 192.0);
        let chart_y = body_top + (body_h - chart_h) / 2.0;
        draw_burn_chart(out, chart, chart_x, chart_y, chart_w, chart_h, alert, tz);
    }

    // 5. Active Secondary Limits Footer
    if !secondary.is_empty() {
        let div_y = body_bottom + 4.0;
        let div_col = if alert { "#777777" } else { "#333333" };
        let _ = writeln!(
            out,
            r#"<line x1="{ix:.1}" x2="{ir:.1}" y1="{div_y:.1}" y2="{div_y:.1}" stroke="{div_col}" stroke-width="1.5"/>"#
        );
        for (idx, sec) in secondary.iter().enumerate() {
            let ry = div_y + 24.0 + (idx as f64) * sec_row_h;
            draw_secondary_row(out, sec, ix, ry, iw, alert, tz);
        }
    }
}

fn text_width(text: &str, font_size: f64) -> f64 {
    (text.chars().count() as f64) * font_size * GLYPH_ADVANCE
}

const fn status_font_size(state: ForecastState) -> f64 {
    match state {
        ForecastState::RunsOut | ForecastState::Exhausted => 19.5,
        ForecastState::Lasts | ForecastState::Unknown => 19.0,
    }
}

fn status_pill_width(state: ForecastState, text: &str) -> f64 {
    let text_x = match state {
        ForecastState::Unknown => PILL_PAD,
        _ => PILL_TEXT_X,
    };
    text_x + text_width(text, status_font_size(state)) + PILL_PAD
}

/// The headline, extended with what the card needs to judge it: for a limit that lasts, the share
/// of the charted limit left over at its reset; for one that runs out, how long before its reset
/// that happens, naming the limit when it is not the charted one.
fn status_text(provider: &Provider) -> String {
    if provider.state == ForecastState::Lasts
        && let Some(unused) = provider
            .primary_limit()
            .and_then(|limit| limit.unused_at_reset.as_deref())
    {
        return format!("{}, with {unused} unused", provider.headline);
    }
    let (Some(before), Some(when)) = (
        provider.before_reset.as_deref(),
        provider.headline.strip_prefix("Runs out "),
    ) else {
        return provider.headline.clone();
    };
    // Agent Runway builds its headline from the limit that runs out first.
    let first_out = provider
        .limits
        .iter()
        .filter(|limit| limit.state == ForecastState::RunsOut)
        .min_by_key(|limit| {
            limit
                .runs_out_at
                .as_deref()
                .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        });
    let primary_id = provider.primary_limit().map(|limit| limit.id.as_str());
    let subject = first_out
        .filter(|limit| Some(limit.id.as_str()) != primary_id)
        .map_or_else(
            || "Runs out".to_owned(),
            |limit| {
                let name = clean_primary_limit_name(&strip_limit_suffix(&limit.name));
                format!("{name} runs out")
            },
        );
    format!("{subject} {before}, {when}")
}

fn draw_status_pill(out: &mut String, state: ForecastState, headline: &str, right_x: f64, y: f64) {
    let h = 36.0;
    let pill_w = status_pill_width(state, headline);
    let font_size = status_font_size(state);
    let px = right_x - pill_w;

    match state {
        ForecastState::RunsOut | ForecastState::Exhausted => {
            let _ = writeln!(
                out,
                r##"<rect x="{px:.1}" y="{y:.1}" width="{pill_w:.1}" height="{h}" rx="6" ry="6" fill="#ffffff"/>"##
            );
            // Solid triangle alert icon
            let tx = px + PILL_PAD;
            let ty = y + 11.0;
            let _ = writeln!(
                out,
                r##"<polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="#000000"/>"##,
                tx + 6.5,
                ty,
                tx + 13.0,
                ty + 13.0,
                tx,
                ty + 13.0
            );
            let _ = writeln!(
                out,
                r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_FAMILY}" font-size="{font_size}" font-weight="700" fill="#000000">{}</text>"##,
                px + PILL_TEXT_X,
                y + 24.5,
                escape_xml(headline)
            );
        }
        ForecastState::Lasts => {
            let _ = writeln!(
                out,
                r##"<rect x="{px:.1}" y="{y:.1}" width="{pill_w:.1}" height="{h}" rx="6" ry="6" fill="#ffffff" stroke="#000000" stroke-width="2"/>"##
            );
            // Crisp checkmark SVG
            let cx = px + PILL_PAD;
            let cy = y + 18.0;
            let _ = writeln!(
                out,
                r##"<polyline points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="none" stroke="#000000" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>"##,
                cx,
                cy + 1.0,
                cx + 4.5,
                cy + 5.5,
                cx + 12.5,
                cy - 4.5
            );
            let _ = writeln!(
                out,
                r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_FAMILY}" font-size="{font_size}" font-weight="700" fill="#000000">{}</text>"##,
                px + PILL_TEXT_X,
                y + 24.5,
                escape_xml(headline)
            );
        }
        ForecastState::Unknown => {
            let _ = writeln!(
                out,
                r##"<rect x="{px:.1}" y="{y:.1}" width="{pill_w:.1}" height="{h}" rx="6" ry="6" fill="#ffffff" stroke="#000000" stroke-width="2" stroke-dasharray="5 3"/>"##
            );
            let _ = writeln!(
                out,
                r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="{font_size}" font-weight="700" fill="#000000">{}</text>"##,
                px + pill_w / 2.0,
                y + 24.5,
                escape_xml(headline)
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pace_bar(
    out: &mut String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    used_pct: f64,
    even_pct: Option<f64>,
    alert: bool,
) {
    let track_bg = if alert { "#2b2b2b" } else { "#dfdfdf" };
    let border = if alert { "#ffffff" } else { "#000000" };
    let fill_col = if alert { "#ffffff" } else { "#222222" };
    let tick_col = if alert { "#ffffff" } else { "#000000" };
    let halo_col = if alert { "#000000" } else { "#ffffff" };

    let clamped_used = used_pct.clamp(0.0, 100.0);
    let fill_w = (w * clamped_used / 100.0).max(0.0);

    let _ = writeln!(
        out,
        r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="4" ry="4" fill="{track_bg}" stroke="{border}" stroke-width="2"/>"#
    );
    if fill_w > 0.5 {
        let inset = 1.0;
        let inner_w = (fill_w - inset).max(1.0).min(w - inset * 2.0);
        let _ = writeln!(
            out,
            r#"<rect x="{:.1}" y="{:.1}" width="{inner_w:.1}" height="{:.1}" rx="2" ry="2" fill="{fill_col}"/>"#,
            x + inset,
            y + inset,
            (h - inset * 2.0).max(1.0)
        );
    }
    if let Some(even) = even_pct {
        let clamped_even = even.clamp(0.0, 100.0);
        // Keep tick inside rounded cap radius so it never slices off an endcap sliver.
        let tx = (x + w * clamped_even / 100.0).clamp(x + 6.0, x + w - 6.0);
        let inside_fill = clamped_even <= clamped_used;
        let (t_col, h_col) = if alert && inside_fill {
            ("#000000", "#ffffff")
        } else {
            (tick_col, halo_col)
        };
        let _ = writeln!(
            out,
            r#"<rect x="{:.1}" y="{:.1}" width="8" height="{:.1}" rx="1.5" ry="1.5" fill="{h_col}"/>"#,
            tx - 4.0,
            y - 5.0,
            h + 10.0
        );
        let _ = writeln!(
            out,
            r#"<rect x="{:.1}" y="{:.1}" width="4" height="{:.1}" rx="1" ry="1" fill="{t_col}"/>"#,
            tx - 2.0,
            y - 4.0,
            h + 8.0
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_metrics_table(
    out: &mut String,
    limit: &Limit,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    alert: bool,
    tz: Tz,
) {
    let mut rows: Vec<(&str, String, bool)> = vec![
        (
            "Burn rate",
            limit.burn_rate.clone().unwrap_or_else(|| "—".to_owned()),
            false,
        ),
        (
            "Sustainable",
            limit
                .sustainable_rate
                .clone()
                .unwrap_or_else(|| "—".to_owned()),
            false,
        ),
    ];
    if let Some(runs_out) = &limit.runs_out_at {
        rows.push(("Runs out", format_iso(runs_out, tz), true));
    } else if let Some(unused) = &limit.unused_at_reset {
        rows.push(("Unused @ reset", unused.clone(), false));
    }
    rows.push((
        "Resets",
        limit
            .resets_at
            .as_deref()
            .map_or_else(|| "—".to_owned(), |iso| format_iso(iso, tz)),
        false,
    ));

    let row_h = 40.0;
    let total_h = (rows.len() as f64) * row_h;
    let start_y = y + ((h - total_h) / 2.0).max(0.0);
    let key_col = if alert { "#f2f2f2" } else { "#222222" };
    let val_col = if alert { "#ffffff" } else { "#000000" };
    let line_col = if alert { "#8c8c8c" } else { "#888888" };

    for (idx, (key, val, highlight)) in rows.iter().enumerate() {
        let ry = start_y + (idx as f64) * row_h;
        let baseline = ry + 24.0;
        let _ = writeln!(
            out,
            r#"<text x="{x:.1}" y="{baseline:.1}" font-family="{FONT_FAMILY}" font-size="18" font-weight="600" fill="{key_col}">{}</text>"#,
            escape_xml(key)
        );
        if *highlight {
            let badge_fill = if alert { "#ffffff" } else { "#000000" };
            let badge_text = if alert { "#000000" } else { "#ffffff" };
            let pw = text_width(val, 17.5) + 14.0;
            // Extend pill right edge by 7px so its inner text right-aligns cleanly with sibling rows.
            let px = x + w - pw + 7.0;
            let _ = writeln!(
                out,
                r#"<rect x="{px:.1}" y="{:.1}" width="{pw:.1}" height="26" rx="4" ry="4" fill="{badge_fill}"/>"#,
                ry + 5.0
            );
            let _ = writeln!(
                out,
                r#"<text x="{:.1}" y="{baseline:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="17.5" font-weight="700" fill="{badge_text}">{}</text>"#,
                x + w,
                escape_xml(val)
            );
        } else {
            let _ = writeln!(
                out,
                r#"<text x="{:.1}" y="{baseline:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="18" font-weight="700" fill="{val_col}">{}</text>"#,
                x + w,
                escape_xml(val)
            );
        }
        if idx + 1 < rows.len() {
            let ly = ry + row_h - 2.0;
            let _ = writeln!(
                out,
                r#"<line x1="{x:.1}" x2="{:.1}" y1="{ly:.1}" y2="{ly:.1}" stroke="{line_col}" stroke-width="1.2"/>"#,
                x + w
            );
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn draw_burn_chart(
    out: &mut String,
    chart: &LimitChart,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    inverted: bool,
    tz: Tz,
) {
    let pad_l = 52.0;
    let pad_r = 14.0;
    let pad_t = 12.0;
    let pad_b = 28.0;
    let pw = (w - pad_l - pad_r).max(60.0);
    let ph = (h - pad_t - pad_b).max(60.0);

    let t0 = chart.starts_at;
    let t1 = chart.resets_at.max(t0 + 1);
    let span = (t1 - t0) as f64;
    let x_of = |t: i64| x + pad_l + (((t - t0) as f64) / span).clamp(0.0, 1.0) * pw;
    let y_of = |pct: f64| y + pad_t + (1.0 - pct.clamp(0.0, 100.0) / 100.0) * ph;

    let fg = if inverted { "#ffffff" } else { "#000000" };
    let bg = if inverted { "#000000" } else { "#ffffff" };
    let mid_grid = if inverted { "#8c8c8c" } else { "#777777" };
    let diag_col = if inverted { "#c8c8c8" } else { "#555555" };
    let area_col = if inverted { "#4a4a4a" } else { "#d0d0d0" };
    let est_col = if inverted { "#cccccc" } else { "#333333" };
    let txt_col = if inverted { "#f0f0f0" } else { "#111111" };

    // Horizontal grid & Y labels
    for pct in [0, 50, 100] {
        let gy = y_of(f64::from(pct));
        let (stroke, sw, dash) = match pct {
            100 => (fg, "1.8", r#" stroke-dasharray="6 4""#),
            0 => (fg, "1.8", ""),
            _ => (mid_grid, "1.3", ""),
        };
        let _ = writeln!(
            out,
            r#"<line x1="{:.1}" x2="{:.1}" y1="{gy:.1}" y2="{gy:.1}" stroke="{stroke}" stroke-width="{sw}"{dash}/>"#,
            x + pad_l,
            x + w - pad_r
        );
        let _ = writeln!(
            out,
            r#"<text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="14" font-weight="700" fill="{txt_col}">{pct}%</text>"#,
            x + pad_l - 8.0,
            gy + 5.0
        );
    }

    // Midnight-aligned X ticks
    let ticks = calendar_ticks(t0, t1, tz, 4);
    let mut last_label_x = f64::NEG_INFINITY;
    for t in ticks {
        let tx = x_of(t);
        let _ = writeln!(
            out,
            r#"<line x1="{tx:.1}" x2="{tx:.1}" y1="{:.1}" y2="{:.1}" stroke="{fg}" stroke-width="1.8"/>"#,
            y + pad_t + ph,
            y + pad_t + ph + 6.0
        );
        if tx - last_label_x >= 72.0 && tx >= x + pad_l + 18.0 && tx <= x + w - pad_r - 18.0 {
            let label = format_short_date(t, tz);
            let _ = writeln!(
                out,
                r#"<text x="{tx:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_FAMILY}" font-size="14" font-weight="700" fill="{txt_col}">{label}</text>"#,
                y + h - 4.0
            );
            last_label_x = tx;
        }
    }

    if let Some((first_t, first_u)) = chart.points.first().copied() {
        let mut line_d = String::with_capacity(chart.points.len() * 14);
        let mut area_d = String::with_capacity(chart.points.len() * 14 + 32);
        let _ = write!(area_d, "M{:.1},{:.1}", x_of(first_t), y_of(0.0));
        for (idx, &(pt_t, pt_u)) in chart.points.iter().enumerate() {
            let px = x_of(pt_t);
            let py = y_of(pt_u);
            if idx == 0 {
                let _ = write!(line_d, "M{px:.1},{py:.1}");
            } else {
                let _ = write!(line_d, " L{px:.1},{py:.1}");
            }
            let _ = write!(area_d, " L{px:.1},{py:.1}");
        }
        if let Some(&(last_t, last_u)) = chart.points.last() {
            let _ = write!(area_d, " L{:.1},{:.1} Z", x_of(last_t), y_of(0.0));
            let _ = writeln!(out, r#"<path d="{area_d}" fill="{area_col}"/>"#);
            // Draw even-pace diagonal above the shaded fill so it remains continuous across the window.
            let _ = writeln!(
                out,
                r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{diag_col}" stroke-width="1.5" stroke-dasharray="4 4"/>"#,
                x_of(t0),
                y_of(0.0),
                x_of(t1),
                y_of(100.0)
            );
            if first_t > t0 + 3600 {
                let _ = writeln!(
                    out,
                    r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{est_col}" stroke-width="2.2" stroke-dasharray="3 4"/>"#,
                    x_of(t0),
                    y_of(0.0),
                    x_of(first_t),
                    y_of(first_u)
                );
            }
            let _ = writeln!(
                out,
                r#"<path d="{line_d}" fill="none" stroke="{fg}" stroke-width="3.2" stroke-linejoin="round" stroke-linecap="round"/>"#
            );

            let lx = x_of(last_t);
            let ly = y_of(last_u).min(y_of(0.0) - 3.5);

            if let Some((proj_t, proj_u)) = chart.projection {
                let px = x_of(proj_t);
                let py = y_of(proj_u).min(y_of(0.0) - 3.5);
                let _ = writeln!(
                    out,
                    r#"<line x1="{lx:.1}" y1="{ly:.1}" x2="{px:.1}" y2="{py:.1}" stroke="{fg}" stroke-width="2.8" stroke-dasharray="6 4" stroke-linecap="round"/>"#
                );
                if inverted {
                    let _ = writeln!(
                        out,
                        r##"<circle cx="{px:.1}" cy="{py:.1}" r="7.5" fill="#ffffff" stroke="#000000" stroke-width="2"/>"##
                    );
                } else {
                    let _ = writeln!(
                        out,
                        r##"<circle cx="{px:.1}" cy="{py:.1}" r="5.5" fill="#ffffff" stroke="#000000" stroke-width="2.4"/>"##
                    );
                }
            }

            let _ = writeln!(
                out,
                r#"<circle cx="{lx:.1}" cy="{ly:.1}" r="5.5" fill="{fg}" stroke="{bg}" stroke-width="1.6"/>"#
            );
        }
    } else {
        let _ = writeln!(
            out,
            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{diag_col}" stroke-width="1.5" stroke-dasharray="4 4"/>"#,
            x_of(t0),
            y_of(0.0),
            x_of(t1),
            y_of(100.0)
        );
    }
}

fn draw_secondary_row(
    out: &mut String,
    limit: &Limit,
    x: f64,
    baseline_y: f64,
    w: f64,
    alert: bool,
    tz: Tz,
) {
    let fg = if alert { "#ffffff" } else { "#000000" };
    let sub_fg = if alert { "#efefef" } else { "#222222" };

    let short_name = strip_limit_suffix(&limit.name);
    let _ = writeln!(
        out,
        r#"<text x="{x:.1}" y="{baseline_y:.1}" font-family="{FONT_FAMILY}" font-size="16.5" font-weight="700" fill="{fg}">{}</text>"#,
        escape_xml(&short_name)
    );

    let used_right_x = x + 275.0;
    let _ = writeln!(
        out,
        r#"<text x="{used_right_x:.1}" y="{baseline_y:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="16.5" font-weight="700" fill="{fg}">{}</text>"#,
        escape_xml(&limit.used)
    );

    let bar_x = used_right_x + 16.0;
    let bar_w = 180.0;
    let bar_y = baseline_y - 11.5;
    let used_pct = limit
        .pace
        .as_ref()
        .map_or_else(|| parse_percent(&limit.used), |p| p.used_percent);
    let even_pct = limit.pace.as_ref().map(|p| p.even_percent);
    draw_pace_bar(out, bar_x, bar_y, bar_w, 12.0, used_pct, even_pct, alert);

    let mid_x = bar_x + bar_w + 16.0;
    if let Some(refill) = limit.pace.as_ref().and_then(|p| p.refill.as_deref()) {
        draw_refresh_icon(out, mid_x, baseline_y - 12.5, 13.5, sub_fg);
        let _ = writeln!(
            out,
            r#"<text x="{:.1}" y="{baseline_y:.1}" font-family="{FONT_FAMILY}" font-size="16" font-weight="600" fill="{sub_fg}">{}</text>"#,
            mid_x + 19.0,
            escape_xml(refill)
        );
    } else if let Some(burn) = &limit.burn_rate {
        let _ = writeln!(
            out,
            r#"<text x="{mid_x:.1}" y="{baseline_y:.1}" font-family="{FONT_FAMILY}" font-size="16" font-weight="600" fill="{sub_fg}">{}</text>"#,
            escape_xml(burn)
        );
    }

    let right_txt = if let Some(runs_out) = &limit.runs_out_at {
        format!("Runs out {}", format_iso(runs_out, tz))
    } else if let Some(unused) = &limit.unused_at_reset {
        format!("{unused} unused")
    } else {
        limit.outlook.clone()
    };
    let _ = writeln!(
        out,
        r#"<text x="{:.1}" y="{baseline_y:.1}" text-anchor="end" font-family="{FONT_FAMILY}" font-size="16.5" font-weight="700" fill="{fg}">{}</text>"#,
        x + w,
        escape_xml(&right_txt)
    );
}

fn draw_provider_icon(out: &mut String, id: &str, x: f64, y: f64, stroke: &str) {
    let scale = 30.0 / 24.0;
    let _ = writeln!(
        out,
        r#"<g transform="translate({x:.1},{y:.1}) scale({scale:.4})" fill="none" stroke="{stroke}" stroke-linecap="round" stroke-linejoin="round">"#
    );
    match id {
        "codex" => {
            let _ = writeln!(
                out,
                r#"<path d="M12 2.8a4.6 4.6 0 0 1 4.4 3.2 4.6 4.6 0 0 1 3.7 6.8 4.6 4.6 0 0 1-2.5 6.8 4.6 4.6 0 0 1-6.6 1.2 4.6 4.6 0 0 1-5.4-5.4 4.6 4.6 0 0 1-.8-7.4A4.6 4.6 0 0 1 12 2.8Z" stroke-width="2"/>"#
            );
            let _ = writeln!(
                out,
                r#"<polygon points="12,8.4 15.1,10.2 15.1,13.8 12,15.6 8.9,13.8 8.9,10.2" stroke-width="2"/>"#
            );
        }
        "claude" => {
            let _ = writeln!(
                out,
                r#"<line x1="12" y1="2.5" x2="12" y2="21.5" stroke-width="2.3"/><line x1="2.5" y1="12" x2="21.5" y2="12" stroke-width="2.3"/><line x1="5.3" y1="5.3" x2="18.7" y2="18.7" stroke-width="2.3"/><line x1="18.7" y1="5.3" x2="5.3" y2="18.7" stroke-width="2.3"/>"#
            );
        }
        "agy" | "antigravity" => {
            let _ = writeln!(
                out,
                r#"<path d="M4 20 L12 4 L20 20" stroke-width="2.5"/><path d="M7.5 14.5 Q12 11.5 16.5 14.5" stroke-width="2.5"/>"#
            );
        }
        _ => {
            let _ = writeln!(out, r#"<circle cx="12" cy="12" r="8" stroke-width="2.2"/>"#);
        }
    }
    out.push_str("</g>\n");
}

fn draw_refresh_icon(out: &mut String, x: f64, y: f64, size: f64, stroke: &str) {
    let scale = size / 24.0;
    let _ = writeln!(
        out,
        r#"<g transform="translate({x:.1},{y:.1}) scale({scale:.4})" fill="none" stroke="{stroke}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></g>"#
    );
}

fn clean_primary_limit_name(name: &str) -> String {
    let stripped = name
        .strip_prefix("Gemini ")
        .or_else(|| name.strip_prefix("gemini "))
        .unwrap_or(name);
    capitalize_first(stripped)
}

fn strip_limit_suffix(name: &str) -> String {
    name.strip_suffix(" limit")
        .or_else(|| name.strip_suffix(" Limit"))
        .unwrap_or(name)
        .to_owned()
}

fn capitalize_first(input: &str) -> String {
    let mut chars = input.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn parse_percent(raw: &str) -> f64 {
    raw.trim()
        .trim_end_matches('%')
        .parse::<f64>()
        .unwrap_or(0.0)
}

fn format_iso(iso: &str, tz: Tz) -> String {
    let Ok(parsed) = DateTime::parse_from_rfc3339(iso) else {
        return iso.to_owned();
    };
    let local = parsed.with_timezone(&tz);
    let (is_pm, hour12) = local.hour12();
    let suffix = if is_pm { "PM" } else { "AM" };
    format!(
        "{}, {} {}, {}:{:02} {}",
        weekday_short(local.weekday()),
        month_short(local.month()),
        local.day(),
        hour12,
        local.minute(),
        suffix
    )
}

fn format_short_date(unix_sec: i64, tz: Tz) -> String {
    let Some(utc) = DateTime::from_timestamp(unix_sec, 0) else {
        return String::new();
    };
    let local = utc.with_timezone(&tz);
    format!("{} {}", month_short(local.month()), local.day())
}

fn weekday_short(day: chrono::Weekday) -> &'static str {
    match day {
        chrono::Weekday::Mon => "Mon",
        chrono::Weekday::Tue => "Tue",
        chrono::Weekday::Wed => "Wed",
        chrono::Weekday::Thu => "Thu",
        chrono::Weekday::Fri => "Fri",
        chrono::Weekday::Sat => "Sat",
        chrono::Weekday::Sun => "Sun",
    }
}

fn month_short(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

/// Computes local calendar-midnight ticks (or hourly ticks for short windows).
fn calendar_ticks(starts_at: i64, ends_at: i64, tz: Tz, max_ticks: i64) -> Vec<i64> {
    const HOUR: i64 = 3600;
    const DAY: i64 = 86_400;
    if ends_at <= starts_at {
        return Vec::new();
    }
    let Some(start_utc) = DateTime::from_timestamp(starts_at, 0) else {
        return Vec::new();
    };
    let span = ends_at - starts_at;
    let is_daily = span > 2 * DAY;
    let unit = if is_daily { DAY } else { HOUR };
    let step = ((span + unit * max_ticks - 1) / (unit * max_ticks)).max(1);

    let local_start = start_utc.with_timezone(&tz);
    let mut ticks = Vec::new();
    if is_daily {
        let mut date = local_start.date_naive();
        loop {
            if let Some(dt) = tz
                .with_ymd_and_hms(date.year(), date.month(), date.day(), 0, 0, 0)
                .earliest()
            {
                let ts = dt.timestamp();
                if ts >= ends_at {
                    break;
                }
                if ts > starts_at {
                    ticks.push(ts);
                }
            }
            let Some(next) = date.checked_add_signed(Duration::days(step)) else {
                break;
            };
            date = next;
        }
    } else {
        let mut cur = local_start
            .date_naive()
            .and_hms_opt(local_start.hour(), 0, 0)
            .and_then(|naive| tz.from_local_datetime(&naive).earliest())
            .map_or(starts_at, |dt| dt.timestamp());
        while cur < ends_at {
            if cur > starts_at {
                ticks.push(cur);
            }
            cur += step * HOUR;
        }
    }
    ticks
}

fn escape_xml(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Limit, LimitChart, Pace, Provider};

    fn sample_dashboard() -> Dashboard {
        Dashboard {
            generated_at: "2026-12-28T22:48:00Z".to_owned(),
            providers: vec![
                Provider {
                    id: "codex".to_owned(),
                    name: "Codex".to_owned(),
                    plan: Some("promax".to_owned()),
                    checked_at: Some("2026-12-28T22:47:00Z".to_owned()),
                    state: ForecastState::RunsOut,
                    headline: "Runs out in 4d 7h".to_owned(),
                    detail: "Weekly limit".to_owned(),
                    before_reset: None,
                    notice: None,
                    sign_in_url: None,
                    limits: vec![Limit {
                        id: "codex-weekly".to_owned(),
                        name: "Weekly limit".to_owned(),
                        state: ForecastState::RunsOut,
                        outlook: "Runs out in 4d 7h".to_owned(),
                        used: "18%".to_owned(),
                        pace: Some(Pace {
                            label: "4% ahead of pace".to_owned(),
                            used_percent: 18.0,
                            even_percent: 13.5,
                            refill: Some("+18% in 6d 1h".to_owned()),
                        }),
                        burn_rate: Some("0.8%/h".to_owned()),
                        sustainable_rate: Some("0.6%/h".to_owned()),
                        unused_at_reset: None,
                        runs_out_at: Some("2027-01-02T06:17:00Z".to_owned()),
                        resets_at: Some("2027-01-04T00:03:00Z".to_owned()),
                        chart: Some(LimitChart {
                            starts_at: 1_798_416_203,
                            resets_at: 1_799_021_003,
                            points: vec![(1_798_417_087, 0.0), (1_798_498_000, 18.0)],
                            projection: Some((1_798_870_620, 100.0)),
                        }),
                    }],
                },
                Provider {
                    id: "agy".to_owned(),
                    name: "Antigravity".to_owned(),
                    plan: None,
                    checked_at: None,
                    state: ForecastState::Lasts,
                    headline: "Lasts until reset".to_owned(),
                    detail: String::new(),
                    before_reset: None,
                    notice: None,
                    sign_in_url: None,
                    limits: vec![
                        Limit {
                            id: "gemini-weekly".to_owned(),
                            name: "Gemini weekly limit".to_owned(),
                            state: ForecastState::Lasts,
                            outlook: "Lasts until reset".to_owned(),
                            used: "3.4%".to_owned(),
                            pace: Some(Pace {
                                label: "24% under pace".to_owned(),
                                used_percent: 3.4,
                                even_percent: 27.1,
                                refill: Some("+3.4% in 5d 2h".to_owned()),
                            }),
                            burn_rate: Some("0%/h".to_owned()),
                            sustainable_rate: Some("0.8%/h".to_owned()),
                            unused_at_reset: Some("97%".to_owned()),
                            runs_out_at: None,
                            resets_at: Some("2027-01-03T01:13:00Z".to_owned()),
                            chart: Some(LimitChart {
                                starts_at: 1_798_334_000,
                                resets_at: 1_798_938_800,
                                points: vec![(1_798_340_000, 1.0), (1_798_498_000, 3.4)],
                                projection: Some((1_798_938_800, 3.4)),
                            }),
                        },
                        Limit {
                            id: "gemini-5h".to_owned(),
                            name: "Gemini 5-hour limit".to_owned(),
                            state: ForecastState::Lasts,
                            outlook: "Lasts until reset".to_owned(),
                            used: "13%".to_owned(),
                            pace: Some(Pace {
                                label: "under pace".to_owned(),
                                used_percent: 13.0,
                                even_percent: 90.0,
                                refill: Some("+13% in 18m".to_owned()),
                            }),
                            burn_rate: Some("0%/h".to_owned()),
                            sustainable_rate: Some("209%/h".to_owned()),
                            unused_at_reset: Some("87%".to_owned()),
                            runs_out_at: None,
                            resets_at: Some("2026-12-28T23:07:00Z".to_owned()),
                            chart: None,
                        },
                    ],
                },
            ],
        }
    }

    #[test]
    fn renders_inverted_alert_card_and_consistent_weekly_limit_header() {
        let svg = build_svg(&sample_dashboard(), chrono_tz::America::Los_Angeles);
        assert!(svg.contains("Agent Runway"));
        assert!(svg.contains("Updated Mon, Dec 28, 2:48 PM"));
        assert!(svg.contains(r##"fill="#000000""##));
        assert!(svg.contains("Runs out in 4d 7h"));
        assert!(svg.contains(">Weekly limit</text>"));
        assert!(!svg.contains(">Gemini weekly limit</text>"));
        assert!(svg.contains("Gemini 5-hour"));
        assert!(svg.contains("87% unused"));
    }

    #[test]
    fn headline_states_the_lead_before_reset_for_the_limit_that_runs_out_first() {
        let mut provider = sample_dashboard().providers.remove(0);
        assert_eq!(status_text(&provider), "Runs out in 4d 7h");

        provider.before_reset = Some("1d 17h before reset".to_owned());
        assert_eq!(
            status_text(&provider),
            "Runs out 1d 17h before reset, in 4d 7h"
        );

        let mut sooner = provider.limits[0].clone();
        sooner.id = "codex-5h".to_owned();
        sooner.name = "5-hour limit".to_owned();
        sooner.runs_out_at = Some("2026-12-29T01:00:00Z".to_owned());
        sooner.chart = None;
        provider.limits.push(sooner);
        assert_eq!(
            status_text(&provider),
            "5-hour runs out 1d 17h before reset, in 4d 7h"
        );

        provider.headline = "Used up".to_owned();
        assert_eq!(status_text(&provider), "Used up");
    }

    #[test]
    fn headline_states_what_the_charted_limit_leaves_unused() {
        let mut provider = sample_dashboard().providers.remove(1);
        assert_eq!(status_text(&provider), "Lasts until reset, with 97% unused");

        provider.limits[0].unused_at_reset = None;
        assert_eq!(status_text(&provider), "Lasts until reset");
    }

    #[test]
    fn moves_the_limit_name_to_the_meter_when_the_status_needs_its_space() {
        let mut dashboard = sample_dashboard();
        let svg = build_svg(&dashboard, chrono_tz::UTC);
        assert!(svg.contains(">Weekly limit</text>"));
        assert!(!svg.contains(">Weekly limit used</text>"));

        dashboard.providers[0].name = "A provider with a long name".to_owned();
        dashboard.providers[0].before_reset = Some("1d 17h before reset".to_owned());
        let svg = build_svg(&dashboard, chrono_tz::UTC);
        assert!(svg.contains(">Runs out 1d 17h before reset, in 4d 7h</text>"));
        assert!(svg.contains(">Weekly limit used</text>"));
        // Only the other card still carries the name in its header.
        assert_eq!(svg.matches(">Weekly limit</text>").count(), 1);
    }

    #[test]
    fn handles_empty_and_unknown_providers_without_panicking() {
        let empty = Dashboard {
            generated_at: "not-a-timestamp".to_owned(),
            providers: vec![],
        };
        let empty_svg = build_svg(&empty, chrono_tz::UTC);
        assert!(empty_svg.contains("No providers reported"));
        assert!(empty_svg.contains(r#"id="flip-button""#));

        let unknown = Dashboard {
            generated_at: "2026-12-28T22:48:00Z".to_owned(),
            providers: vec![Provider {
                id: "other".to_owned(),
                name: "Other <AI>".to_owned(),
                plan: None,
                checked_at: None,
                state: ForecastState::Unknown,
                headline: "Sign in required".to_owned(),
                detail: "Not authenticated".to_owned(),
                before_reset: None,
                notice: Some("Sign in at hub".to_owned()),
                sign_in_url: None,
                limits: vec![],
            }],
        };
        let unknown_svg = build_svg(&unknown, chrono_tz::UTC);
        assert!(unknown_svg.contains("Other &lt;AI&gt;"));
        assert!(unknown_svg.contains("Sign in at hub"));
    }

    #[test]
    fn computes_hourly_ticks_for_short_windows() {
        let ticks = calendar_ticks(1_798_480_000, 1_798_498_000, chrono_tz::UTC, 4);
        assert_ne!(ticks, [] as [i64; 0]);
        assert!(
            ticks
                .iter()
                .all(|&t| t > 1_798_480_000 && t < 1_798_498_000)
        );
        assert_eq!(
            calendar_ticks(200, 100, chrono_tz::UTC, 4),
            Vec::<i64>::new()
        );
    }

    #[test]
    fn exercises_secondary_variants_escaping_and_all_calendar_labels() {
        let mut dash = sample_dashboard();
        dash.providers[0].limits.push(Limit {
            id: "codex-5h".to_owned(),
            name: "5-hour Limit".to_owned(),
            state: ForecastState::RunsOut,
            outlook: "Runs out soon".to_owned(),
            used: "62%".to_owned(),
            pace: None,
            burn_rate: Some("12%/h".to_owned()),
            sustainable_rate: None,
            unused_at_reset: None,
            runs_out_at: Some("2026-12-29T01:00:00Z".to_owned()),
            resets_at: None,
            chart: None,
        });
        dash.providers[1].limits.push(Limit {
            id: "extra".to_owned(),
            name: "Extra \"quoted\" & 'apos'".to_owned(),
            state: ForecastState::Lasts,
            outlook: "OK".to_owned(),
            used: "1%".to_owned(),
            pace: None,
            burn_rate: None,
            sustainable_rate: None,
            unused_at_reset: None,
            runs_out_at: None,
            resets_at: None,
            chart: None,
        });
        let svg = build_svg(&dash, chrono_tz::UTC);
        assert!(svg.contains("5-hour"));
        assert!(svg.contains("12%/h"));
        assert!(svg.contains("&quot;quoted&quot; &amp; &apos;apos&apos;"));
        assert!((parse_percent("42.5%") - 42.5).abs() < f64::EPSILON);
        assert_eq!(capitalize_first(""), "");
        for m in 1..=12 {
            assert_eq!(month_short(m).len(), 3);
        }
        for d in [
            chrono::Weekday::Mon,
            chrono::Weekday::Tue,
            chrono::Weekday::Wed,
            chrono::Weekday::Thu,
            chrono::Weekday::Fri,
            chrono::Weekday::Sat,
            chrono::Weekday::Sun,
        ] {
            assert_eq!(weekday_short(d).len(), 3);
        }
    }
}
