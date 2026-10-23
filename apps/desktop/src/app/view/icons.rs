use lucide_icons::Icon;

#[allow(
    clippy::expect_used,
    reason = "Failure to initialize this required application resource is fatal."
)]
pub fn install(cx: &gpui::App) {
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Borrowed(
            lucide_icons::LUCIDE_FONT_BYTES,
        )])
        .expect("load Lucide font");
}

pub fn icon(name: &str) -> char {
    char::from(Icon::try_from(name).unwrap_or(Icon::Pencil))
}
