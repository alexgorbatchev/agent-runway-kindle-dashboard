use crate::{
    model::Dashboard,
    svg::{self, DEFAULT_HEIGHT, DEFAULT_WIDTH},
};
use anyhow::{Context, Result};
use chrono_tz::Tz;
use resvg::{tiny_skia::Pixmap, usvg};
use std::sync::Arc;

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/MapleMonoNormalNL-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/MapleMonoNormalNL-SemiBold.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/MapleMonoNormalNL-Bold.ttf");

/// Reusable SVG-to-grayscale-PNG rasterizer holding the preloaded Maple Mono font database.
pub struct Renderer {
    fontdb: Arc<usvg::fontdb::Database>,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    #[must_use]
    pub fn new() -> Self {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(FONT_REGULAR.to_vec());
        db.load_font_data(FONT_SEMIBOLD.to_vec());
        db.load_font_data(FONT_BOLD.to_vec());
        db.set_monospace_family("Maple Mono Normal NL");
        Self {
            fontdb: Arc::new(db),
        }
    }

    /// Renders a dashboard snapshot to an 8-bit grayscale 1072x1448 PNG.
    pub fn render_png(&self, dashboard: &Dashboard, tz: Tz) -> Result<Vec<u8>> {
        let markup = svg::build_svg(dashboard, tz);
        self.rasterize_svg_to_grayscale_png(&markup, DEFAULT_WIDTH, DEFAULT_HEIGHT)
    }

    /// Rasterizes any SVG document into an 8-bit grayscale PNG of the requested dimensions.
    pub fn rasterize_svg_to_grayscale_png(
        &self,
        svg_markup: &str,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>> {
        let options = usvg::Options {
            fontdb: Arc::clone(&self.fontdb),
            font_family: "Maple Mono Normal NL".to_owned(),
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_str(svg_markup, &options).context("failed to parse SVG")?;
        let mut pixmap =
            Pixmap::new(width, height).context("invalid output dimensions for pixmap")?;
        pixmap.fill(resvg::tiny_skia::Color::WHITE);

        let scale_x = width as f32 / tree.size().width();
        let scale_y = height as f32 / tree.size().height();
        let transform = resvg::tiny_skia::Transform::from_scale(scale_x, scale_y);
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        encode_grayscale_png(pixmap.data(), width, height)
    }
}

fn encode_grayscale_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut gray = Vec::with_capacity((width as usize) * (height as usize));
    for px in rgba.as_chunks::<4>().0 {
        // Rec. 709 luma over white-composited premultiplied RGBA
        let luma =
            (2126 * u32::from(px[0]) + 7152 * u32::from(px[1]) + 722 * u32::from(px[2]) + 5000)
                / 10_000;
        gray.push(luma as u8);
    }

    let mut png_bytes = Vec::with_capacity(gray.len() / 8);
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Default);
        let mut writer = encoder
            .write_header()
            .context("failed to write PNG header")?;
        writer
            .write_image_data(&gray)
            .context("failed to write PNG grayscale pixels")?;
    }
    Ok(png_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ForecastState, Limit, LimitChart, Pace, Provider};

    #[test]
    fn renders_valid_1072x1448_grayscale_png() {
        let dashboard = Dashboard {
            generated_at: "2026-12-28T22:48:00Z".to_owned(),
            providers: vec![Provider {
                id: "claude".to_owned(),
                name: "Claude".to_owned(),
                plan: Some("max".to_owned()),
                checked_at: None,
                state: ForecastState::Lasts,
                headline: "Lasts until reset".to_owned(),
                detail: String::new(),
                before_reset: None,
                notice: None,
                sign_in_url: None,
                limits: vec![Limit {
                    id: "claude-weekly".to_owned(),
                    name: "Weekly limit".to_owned(),
                    state: ForecastState::Lasts,
                    outlook: "Lasts until reset".to_owned(),
                    used: "37%".to_owned(),
                    pace: Some(Pace {
                        label: "4% ahead of pace".to_owned(),
                        used_percent: 37.0,
                        even_percent: 33.1,
                        refill: Some("+37% in 4d 16h".to_owned()),
                    }),
                    burn_rate: Some("<0.1%/h".to_owned()),
                    sustainable_rate: Some("0.6%/h".to_owned()),
                    unused_at_reset: Some("58%".to_owned()),
                    runs_out_at: None,
                    resets_at: Some("2027-01-02T15:00:00Z".to_owned()),
                    chart: Some(LimitChart {
                        starts_at: 1_798_297_200,
                        resets_at: 1_798_902_000,
                        points: vec![(1_798_297_868, 0.0), (1_798_498_000, 37.0)],
                        projection: Some((1_798_902_000, 42.0)),
                    }),
                }],
            }],
        };

        let renderer = Renderer::default();
        let bytes = renderer
            .render_png(&dashboard, chrono_tz::America::Los_Angeles)
            .unwrap();

        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n']));
        let decoder = png::Decoder::new(bytes.as_slice());
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!(info.width, DEFAULT_WIDTH);
        assert_eq!(info.height, DEFAULT_HEIGHT);
        assert_eq!(info.color_type, png::ColorType::Grayscale);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
    }
}
