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

pub fn tool_icon(tool: crate::model::Tool) -> char {
    use crate::model::Tool;
    char::from(match tool {
        Tool::Cursor | Tool::Select => Icon::MousePointer2,
        Tool::Pen => Icon::Pencil,
        Tool::Highlighter => Icon::Highlighter,
        Tool::Eraser => Icon::Eraser,
        Tool::Line => Icon::Minus,
        Tool::Arrow => Icon::MoveUpRight,
        Tool::Rectangle => Icon::RectangleHorizontal,
        Tool::Diamond => Icon::Diamond,
        Tool::Ellipse => Icon::Circle,
        Tool::Text => Icon::Type,
        Tool::Hand => Icon::Hand,
        Tool::Frame => Icon::Frame,
        Tool::Laser => Icon::ScanLine,
        Tool::Lasso => Icon::LassoSelect,
        Tool::Image => Icon::Image,
        Tool::AutoShape => Icon::WandSparkles,
        Tool::StickyNote => Icon::StickyNote,
        Tool::BucketFill => Icon::PaintBucket,
    })
}
