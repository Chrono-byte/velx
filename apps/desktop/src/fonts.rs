//! Desktop Excalifont merged from the pinned upstream's seven WOFF2 subsets.
//! Source revision, hashes and glyph metrics: assets/fonts/Excalifont-provenance.json.
pub const EXCALIFONT: &[u8] = include_bytes!("../assets/fonts/Excalifont-Regular.ttf");
pub const EXCALIFONT_FAMILY: &str = "Excalifont";

pub fn install(cx: &gpui::App) -> Result<(), String> {
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Borrowed(EXCALIFONT)])
        .map_err(|error| error.to_string())
}

/// Render Excalifont text with a font database that includes the bundled face.
/// GPUI's stock SVG bridge only loads two fixed bundled font paths.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "Graphics coordinates and raster dimensions intentionally narrow to the rendering API. Drawing coordinates and text layout use floating point pixel precision. Raster dimensions are validated positive before conversion."
)]
pub fn render_text_svg(bytes: &[u8], scale: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    use resvg::{tiny_skia, usvg};
    use std::sync::{Arc, LazyLock};
    static DATABASE: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(EXCALIFONT.to_vec());
        db.load_system_fonts();
        db.set_sans_serif_family(EXCALIFONT_FAMILY);
        Arc::new(db)
    });
    if !scale.is_finite() || scale <= 0. {
        return None;
    }
    let options = usvg::Options {
        fontdb: DATABASE.clone(),
        font_family: EXCALIFONT_FAMILY.into(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(bytes, &options).ok()?;
    let size = tree.size();
    let factor = (scale * 2.)
        .min(8192. / size.width())
        .min(8192. / size.height());
    let width = (size.width() * factor).max(1.) as u32;
    let height = (size.height() * factor).max(1.) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(
            width as f32 / size.width(),
            height as f32 / size.height(),
        ),
        &mut pixmap.as_mut(),
    );
    let mut data = pixmap.take();
    for pixel in data.as_chunks_mut::<4>().0 {
        gpui::swap_rgba_pa_to_bgra(pixel);
    }
    let buffer = image::RgbaImage::from_raw(width, height, data)?;
    Some(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        buffer,
    )])))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_font_has_every_upstream_codepoint_and_advance() {
        #[derive(serde::Deserialize)]
        struct Provenance {
            revision: String,
            units_per_em: u16,
            codepoints: Vec<u32>,
            advances: Vec<(u32, u16)>,
        }
        let source: Provenance =
            serde_json::from_str(include_str!("../assets/fonts/Excalifont-provenance.json"))
                .unwrap();
        let face = ttf_parser::Face::parse(EXCALIFONT, 0).unwrap();
        assert_eq!(source.revision, "b7de45e88111f5680ae4bb3c3f3541c7d3b279fe");
        assert_eq!(source.codepoints.len(), 561);
        assert_eq!(source.advances.len(), source.codepoints.len());
        assert_eq!(face.units_per_em(), source.units_per_em);
        assert!(
            face.names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
                .any(|n| n.to_string().as_deref() == Some(EXCALIFONT_FAMILY))
        );
        for (codepoint, advance) in source.advances {
            let glyph = face
                .glyph_index(char::from_u32(codepoint).unwrap())
                .unwrap();
            assert_eq!(
                face.glyph_hor_advance(glyph),
                Some(advance),
                "U+{codepoint:04X}"
            );
        }
    }
}
