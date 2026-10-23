use super::*;

impl View {
    pub(super) fn paste_canvas(
        &self,
        display: String,
        screen: Point,
        plain: bool,
        width: f32,
        cx: &mut Context<Self>,
    ) {
        let at = self.app.read(cx).editor.viewport(&display).scene(screen);
        let clipboard = cx.read_from_clipboard_async();
        let renderer = cx.svg_renderer();
        cx.spawn(async move |view, cx| {
            let result = match clipboard.await {
                Ok(Some(item)) => {
                    cx.background_spawn(async move {
                        let text = item.text();
                        decode_clipboard_image(item, &renderer).map(|image| (image, text))
                    })
                    .await
                }
                Ok(None) => Ok((None, None)),
                Err(error) => Err(error.to_string()),
            };
            let _ = view.update(cx, |view, cx| {
                let text_system = gpui::WindowTextSystem::new(cx.text_system().clone());
                view.change(cx, |app| match result {
                    Ok((Some((png, bounds, svg)), _)) => {
                        app.editor.insert_image(
                            &display,
                            Point::new(at.x - bounds.x / 2., at.y - bounds.y / 2.),
                            png,
                            bounds,
                            svg,
                            app.now(),
                        );
                    }
                    Ok((None, Some(text))) => {
                        let font_size = app.editor.style().size(Tool::Text).font_size();
                        let text_font = app.editor.style().shape.text_font;
                        app.editor.paste_text(
                            &display,
                            crate::editor::TextPaste {
                                at,
                                text,
                                plain,
                                max_width: width / app.editor.viewport(&display).zoom,
                            },
                            |s| text::text_bounds(s, font_size, text_font, &text_system),
                            app.now(),
                        );
                    }
                    Ok((None, None)) => {}
                    Err(error) => {
                        app.status = format!("Could not paste: {error}");
                        app.toolbar_state.panel = Some(toolbar::Panel::Status);
                    }
                })
            });
        })
        .detach();
    }
    pub(super) fn import_image(&self, cx: &mut Context<Self>) {
        let previous = self.app.read(cx).editor.tool();
        self.change(cx, |app| app.choose_tool(Tool::Image));
        let renderer = cx.svg_renderer();
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Insert image".into()),
        });
        cx.spawn(async move |view, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    let path = paths.into_iter().next();
                    if let Some(path) = path {
                        Some(
                            cx.background_spawn(async move { read_image(&path, &renderer) })
                                .await,
                        )
                    } else {
                        None
                    }
                }
                Ok(Ok(None)) => None,
                Ok(Err(error)) => Some(Err(error.to_string())),
                Err(error) => Some(Err(error.to_string())),
            };
            let _ = view.update(cx, |view, cx| {
                view.change(cx, |app| match result {
                    Some(Ok((png, bounds, svg))) => {
                        if svg.is_some() {
                            app.editor.prepare_image_source(png, bounds, svg);
                        } else {
                            app.editor.prepare_image(png, bounds);
                        }
                        app.status = "Click a display to place the image.".into();
                    }
                    Some(Err(error)) => {
                        app.choose_tool(previous);
                        app.status = format!("Could not open image: {error}");
                        app.toolbar_state.panel = Some(toolbar::Panel::Status);
                    }
                    None => app.choose_tool(previous),
                });
            });
        })
        .detach();
    }
}
type ImportedImage = (Vec<u8>, Point, Option<std::sync::Arc<String>>);
fn decode_clipboard_image(
    item: gpui::ClipboardItem,
    renderer: &gpui::SvgRenderer,
) -> Result<Option<ImportedImage>, String> {
    // Clipboard image data takes precedence over a text/HTML alternative.
    if let Some(image) = item.entries.iter().find_map(|entry| match entry {
        gpui::ClipboardEntry::Image(image) => Some(image),
        _ => None,
    }) {
        return decode_image(image.bytes().to_vec(), renderer).map(Some);
    }
    for entry in &item.entries {
        if let gpui::ClipboardEntry::String(text) = entry
            && text
                .text
                .as_bytes()
                .windows(4)
                .any(|bytes| bytes == b"<svg")
        {
            return decode_image(text.text.as_bytes().to_vec(), renderer).map(Some);
        }
        if let gpui::ClipboardEntry::ExternalPaths(paths) = entry
            && let Some(path) = paths.0.first()
        {
            return read_image(path, renderer).map(Some);
        }
    }
    Ok(None)
}
fn read_image(
    path: &std::path::Path,
    renderer: &gpui::SvgRenderer,
) -> Result<ImportedImage, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Images must be smaller than 32 MB.".into());
    }
    decode_image(bytes, renderer)
}
#[allow(
    clippy::cast_sign_loss,
    reason = "Raster dimensions are validated positive before conversion."
)]
fn decode_image(bytes: Vec<u8>, renderer: &gpui::SvgRenderer) -> Result<ImportedImage, String> {
    use std::io::Cursor;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Images must be smaller than 32 MB.".into());
    }
    if image::guess_format(&bytes).is_err() && bytes.windows(4).any(|p| p == b"<svg") {
        let source = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        let parsed = renderer
            .parse_svg(source.as_bytes())
            .map_err(|e| e.to_string())?;
        let raster = renderer
            .render_parsed(&parsed, gpui::SvgSize::ScaleFactor(0.5))
            .map_err(|e| e.to_string())?;
        let size = raster.size(0);
        let mut pixels = raster
            .as_bytes(0)
            .ok_or("The SVG produced no image.")?
            .to_vec();
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let image = image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, pixels)
            .ok_or("Invalid SVG dimensions.")?;
        let (png, bounds) = encode_image(image.into())?;
        return Ok((png, bounds, Some(std::sync::Arc::new(source))));
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    let (png, bounds) = encode_image(image)?;
    Ok((png, bounds, None))
}
#[allow(
    clippy::cast_precision_loss,
    reason = "Drawing coordinates and text layout use floating point pixel precision."
)]
fn encode_image(image: image::DynamicImage) -> Result<(Vec<u8>, Point), String> {
    use std::io::Cursor;
    if u64::from(image.width()) * u64::from(image.height()) > 32 * 1024 * 1024 {
        return Err("The decoded image is too large.".into());
    }
    let scale = (640. / image.width() as f32)
        .min(480. / image.height() as f32)
        .min(1.);
    let bounds = Point::new(image.width() as f32 * scale, image.height() as f32 * scale);
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let png = png.into_inner();
    if png.len() > 32 * 1024 * 1024 {
        return Err("The decoded image is too large.".into());
    }
    Ok((png, bounds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{editor::PointerEvent, model::Settings};
    #[test]
    fn svg_import_preserves_source_dimensions_alpha_and_placement_serialization() {
        let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(gpui::AssetRegistry::default()));
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><rect width="200" height="100" fill="#ff0000" opacity="0.5"/></svg>"##;
        let (png, bounds, svg) = decode_image(source.as_bytes().to_vec(), &renderer).unwrap();
        assert_eq!(bounds, Point::new(200., 100.));
        assert_eq!(svg.as_deref().map(String::as_str), Some(source));
        let fallback = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(fallback.dimensions(), (200, 100));
        let pixel = fallback.get_pixel(100, 50).0;
        // Native raster conversion can lose one channel level when unpremultiplying alpha.
        assert!((254..=255).contains(&pixel[0]));
        assert_eq!(&pixel[1..3], &[0, 0]);
        assert!((127..=128).contains(&pixel[3]));
        let mut editor = crate::editor::Editor::new(
            crate::editor::InkStyle::from(&Settings::default()),
            Default::default(),
        );
        editor.prepare_image_source(png, bounds, svg);
        editor.edit(Edit::Tool(Tool::Image), 0.);
        editor.pointer(
            "test",
            PointerEvent {
                id: 0,
                phase: Phase::Start,
                point: Point::new(30., 40.),
                force: None,
            },
            0.,
        );
        let saved = serde_json::to_string(&editor.persisted_boards()).unwrap();
        let restored = crate::editor::Editor::new(
            crate::editor::InkStyle::from(&Settings::default()),
            serde_json::from_str(&saved).unwrap(),
        );
        assert_eq!(editor.boards(), restored.boards());
        let crate::model::Content::Image { svg: Some(svg), .. } =
            &restored.boards()["test"].elements[0].content
        else {
            panic!()
        };
        assert_eq!(svg.as_str(), source);
    }
    #[test]
    fn clipboard_prefers_image_payload_and_accepts_svg_text_and_file_entries() {
        let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(gpui::AssetRegistry::default()));
        let image = image::RgbaImage::from_pixel(12, 8, image::Rgba([0, 255, 0, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let mut item = gpui::ClipboardItem::new_string("<svg><bad".into());
        item.entries
            .push(gpui::ClipboardEntry::Image(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                png.into_inner(),
            )));
        let (png, bounds, svg) = decode_clipboard_image(item, &renderer).unwrap().unwrap();
        assert_eq!(bounds, Point::new(12., 8.));
        assert!(svg.is_none());
        assert_eq!(
            image::load_from_memory(&png)
                .unwrap()
                .to_rgba8()
                .get_pixel(4, 4)
                .0,
            [0, 255, 0, 255]
        );
        let mut bmp = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bmp, image::ImageFormat::Bmp).unwrap();
        let item = gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(
            gpui::ImageFormat::Bmp,
            bmp.into_inner(),
        ));
        let (_, bmp_bounds, svg) = decode_clipboard_image(item, &renderer).unwrap().unwrap();
        assert_eq!(bmp_bounds, bounds);
        assert!(svg.is_none());
        let source = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="red"/></svg>"#;
        let (_, bounds, svg) =
            decode_clipboard_image(gpui::ClipboardItem::new_string(source.into()), &renderer)
                .unwrap()
                .unwrap();
        assert_eq!(bounds, Point::new(100., 50.));
        assert_eq!(svg.as_deref().map(String::as_str), Some(source));
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), source).unwrap();
        let item = gpui::ClipboardItem {
            entries: vec![gpui::ClipboardEntry::ExternalPaths(gpui::ExternalPaths(
                vec![file.path().into()].into(),
            ))],
        };
        assert!(
            decode_clipboard_image(item, &renderer)
                .unwrap()
                .unwrap()
                .2
                .is_some()
        );
        assert!(
            decode_clipboard_image(
                gpui::ClipboardItem::new_string("plain text".into()),
                &renderer
            )
            .unwrap()
            .is_none()
        );
        assert!(
            decode_clipboard_image(
                gpui::ClipboardItem::new_string("<svg><bad".into()),
                &renderer
            )
            .is_err()
        );
    }

    #[test]
    fn malformed_svg_and_non_image_bytes_return_import_errors() {
        let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(gpui::AssetRegistry::default()));
        assert!(decode_image(b"<svg><bad".to_vec(), &renderer).is_err());
        assert!(decode_image(b"not an image".to_vec(), &renderer).is_err());
    }
}
