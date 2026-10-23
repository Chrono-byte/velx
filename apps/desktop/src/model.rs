use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    pub fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
    pub fn rotate(self, center: Self, angle: f32) -> Self {
        if angle == 0. {
            return self;
        }
        let (s, c) = angle.sin_cos();
        let (x, y) = (self.x - center.x, self.y - center.y);
        Self::new(center.x + x * c - y * s, center.y + x * s + y * c)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct Binding {
    pub target: u64,
    pub anchor: Point,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FillStyle {
    Solid,
    #[default]
    Hachure,
    CrossHatch,
    Zigzag,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}
impl StrokeStyle {
    pub fn width(self, width: f32) -> f32 {
        if self == Self::Solid {
            width
        } else {
            width + 0.5
        }
    }
    pub fn dash(self, width: f32) -> Option<Vec<f64>> {
        match self {
            Self::Solid => None,
            Self::Dashed => Some(vec![8., 8. + width as f64]),
            Self::Dotted => Some(vec![1.5, 6. + width as f64]),
        }
    }
}

/// Excalidraw arrowhead names; legacy names remain readable on import.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrowhead {
    Arrow,
    Bar,
    #[serde(alias = "dot")]
    Circle,
    CircleOutline,
    Triangle,
    TriangleOutline,
    Diamond,
    DiamondOutline,
    #[serde(alias = "crowfoot_one")]
    CardinalityOne,
    #[serde(alias = "crowfoot_many")]
    CardinalityMany,
    #[serde(alias = "crowfoot_one_or_many")]
    CardinalityOneOrMany,
    CardinalityExactlyOne,
    CardinalityZeroOrOne,
    CardinalityZeroOrMany,
}
impl Arrowhead {
    pub const ALL: [Self; 14] = [
        Self::Arrow,
        Self::Bar,
        Self::Circle,
        Self::CircleOutline,
        Self::Triangle,
        Self::TriangleOutline,
        Self::Diamond,
        Self::DiamondOutline,
        Self::CardinalityOne,
        Self::CardinalityMany,
        Self::CardinalityOneOrMany,
        Self::CardinalityExactlyOne,
        Self::CardinalityZeroOrOne,
        Self::CardinalityZeroOrMany,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Arrow => "Arrow",
            Self::Bar => "Bar",
            Self::Circle => "Circle",
            Self::CircleOutline => "Circle outline",
            Self::Triangle => "Triangle",
            Self::TriangleOutline => "Triangle outline",
            Self::Diamond => "Diamond",
            Self::DiamondOutline => "Diamond outline",
            Self::CardinalityOne => "One",
            Self::CardinalityMany => "Many",
            Self::CardinalityOneOrMany => "One or many",
            Self::CardinalityExactlyOne => "Exactly one",
            Self::CardinalityZeroOrOne => "Zero or one",
            Self::CardinalityZeroOrMany => "Zero or many",
        }
    }
    pub fn cardinality(self) -> bool {
        matches!(
            self,
            Self::CardinalityOne
                | Self::CardinalityMany
                | Self::CardinalityOneOrMany
                | Self::CardinalityExactlyOne
                | Self::CardinalityZeroOrOne
                | Self::CardinalityZeroOrMany
        )
    }
    pub fn outlined(self) -> bool {
        matches!(
            self,
            Self::CircleOutline | Self::TriangleOutline | Self::DiamondOutline
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextFont {
    #[default]
    Native,
    Excalifont,
}
impl TextFont {
    pub fn family(self) -> &'static str {
        match self {
            Self::Native => "sans-serif",
            Self::Excalifont => crate::fonts::EXCALIFONT_FAMILY,
        }
    }
    pub fn line_height(self) -> f32 {
        match self {
            Self::Native => 1.2,
            Self::Excalifont => 1.25,
        }
    }
    pub fn baseline(self) -> f32 {
        match self {
            Self::Native => 0.95,
            Self::Excalifont => 0.886 + (1.25 - 0.886 - 0.374) / 2.,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeStyle {
    pub text_font: TextFont,
    pub stroke_style: StrokeStyle,
    pub start_head: Option<Arrowhead>,
    pub end_head: Option<Arrowhead>,
    pub rounded: bool,
    pub locked: bool,
    pub fill: Option<[u8; 3]>,
    pub fill_style: FillStyle,
    pub roughness: f32,
    pub opacity: f32,
}
impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            text_font: TextFont::Excalifont,
            stroke_style: StrokeStyle::Solid,
            start_head: None,
            end_head: Some(Arrowhead::Arrow),
            rounded: false,
            locked: false,
            fill: None,
            fill_style: FillStyle::Solid,
            roughness: 1.,
            opacity: 1.,
        }
    }
}
impl ShapeStyle {
    pub fn appearance(&self) -> Appearance {
        Appearance {
            text_font: self.text_font,
            stroke_style: self.stroke_style,
            start_head: self.start_head,
            end_head: self.end_head,
            rounded: self.rounded,
            fill: self.fill,
            fill_style: self.fill_style,
            roughness: self.roughness,
            opacity: self.opacity,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub text_font: TextFont,
    pub image_flip_x: bool,
    pub image_flip_y: bool,
    pub stroke_style: StrokeStyle,
    pub start_head: Option<Arrowhead>,
    pub end_head: Option<Arrowhead>,
    pub rounded: bool,
    pub id: u64,
    pub frame: Option<u64>,
    pub start_binding: Option<Binding>,
    pub end_binding: Option<Binding>,
    pub seed: u64,
    pub roughness: f32,
    pub fill_style: FillStyle,
    pub angle: f32,
    pub fill: Option<[u8; 3]>,
    pub fill_only: bool,
    pub note: bool,
    pub opacity: f32,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            text_font: TextFont::Native,
            image_flip_x: false,
            image_flip_y: false,
            stroke_style: StrokeStyle::Solid,
            start_head: None,
            end_head: Some(Arrowhead::Arrow),
            rounded: false,
            id: 0,
            frame: None,
            start_binding: None,
            end_binding: None,
            seed: 0,
            roughness: 0.,
            fill_style: FillStyle::Solid,
            angle: 0.,
            fill: None,
            fill_only: false,
            note: false,
            opacity: 1.,
        }
    }
}
impl Appearance {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    fn valid(&self) -> bool {
        [&self.start_binding, &self.end_binding]
            .into_iter()
            .flatten()
            .all(|binding| {
                binding.anchor.finite()
                    && binding.anchor.x.abs() <= 2.
                    && binding.anchor.y.abs() <= 2.
            })
            && self.roughness.is_finite()
            && (0. ..=2.).contains(&self.roughness)
            && self.angle.is_finite()
            && self.opacity.is_finite()
            && (0. ..=1.).contains(&self.opacity)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub offset: Point,
    pub zoom: f32,
}
impl Default for Viewport {
    fn default() -> Self {
        Self {
            offset: Point::default(),
            zoom: 1.,
        }
    }
}
impl Viewport {
    pub fn screen(self, p: Point) -> Point {
        Point::new(
            p.x * self.zoom + self.offset.x,
            p.y * self.zoom + self.offset.y,
        )
    }
    pub fn scene(self, p: Point) -> Point {
        Point::new(
            (p.x - self.offset.x) / self.zoom,
            (p.y - self.offset.y) / self.zoom,
        )
    }
    pub fn zoom_at(&mut self, screen: Point, zoom: f32) {
        if !screen.finite() || !zoom.is_finite() {
            return;
        }
        let scene = self.scene(screen);
        self.zoom = zoom.clamp(0.1, 30.);
        self.offset = Point::new(
            screen.x - scene.x * self.zoom,
            screen.y - scene.y * self.zoom,
        );
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    Cursor,
    #[default]
    Pen,
    Highlighter,
    Eraser,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Text,
    Select,
    Diamond,
    Hand,
    Frame,
    Laser,
    Lasso,
    Image,
    AutoShape,
    StickyNote,
    BucketFill,
}

impl Tool {
    pub const ALL: [Self; 19] = [
        Self::Cursor,
        Self::Pen,
        Self::Highlighter,
        Self::Eraser,
        Self::Line,
        Self::Arrow,
        Self::Rectangle,
        Self::Ellipse,
        Self::Text,
        Self::Select,
        Self::Diamond,
        Self::Hand,
        Self::Frame,
        Self::Laser,
        Self::Lasso,
        Self::Image,
        Self::AutoShape,
        Self::StickyNote,
        Self::BucketFill,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cursor => "Pointer",
            Self::Pen => "Pen",
            Self::Highlighter => "Highlight",
            Self::Eraser => "Eraser",
            Self::Line => "Line",
            Self::Arrow => "Arrow",
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Text => "Text",
            Self::Select => "Select",
            Self::Diamond => "Diamond",
            Self::Hand => "Hand",
            Self::Frame => "Frame",
            Self::Laser => "Laser pointer",
            Self::Lasso => "Lasso",
            Self::Image => "Image",
            Self::AutoShape => "Draw shape",
            Self::StickyNote => "Sticky note",
            Self::BucketFill => "Bucket fill",
        }
    }
    pub fn shortcut(key: &str, shift: bool) -> Option<Self> {
        Some(match key {
            "v" | "1" => Self::Select,
            "r" | "2" => Self::Rectangle,
            "d" | "3" => Self::Diamond,
            "o" | "4" => Self::Ellipse,
            "a" | "5" => Self::Arrow,
            "l" | "6" => Self::Line,
            "p" | "x" | "7" if !shift => Self::Pen,
            "x" if shift => Self::AutoShape,
            "n" => Self::StickyNote,
            "b" => Self::BucketFill,
            "t" | "8" => Self::Text,
            "9" => Self::Image,
            "e" | "0" => Self::Eraser,
            "h" => Self::Hand,
            "f" => Self::Frame,
            "k" => Self::Laser,
            _ => return None,
        })
    }
    pub fn index(self) -> usize {
        // Preserve the nine legacy settings slots when adding tools.
        match self {
            Self::Select | Self::Lasso | Self::Hand | Self::Image | Self::BucketFill => 0,
            Self::Diamond | Self::Frame => 6,
            Self::StickyNote => 8,
            Self::Laser | Self::AutoShape => 1,
            _ => Self::ALL.iter().position(|t| *t == self).unwrap_or(0),
        }
    }
    pub fn is_selection(self) -> bool {
        matches!(self, Self::Select | Self::Lasso)
    }

    pub fn is_shape(self) -> bool {
        matches!(
            self,
            Self::Line
                | Self::Arrow
                | Self::Rectangle
                | Self::Ellipse
                | Self::Diamond
                | Self::Frame
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    Smallest,
    Small,
    #[default]
    Medium,
    Large,
    Largest,
}
impl Size {
    pub const ALL: [Self; 5] = [
        Self::Smallest,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::Largest,
    ];
    pub fn index(self) -> usize {
        match self {
            Self::Smallest => 0,
            Self::Small => 1,
            Self::Medium => 2,
            Self::Large => 3,
            Self::Largest => 4,
        }
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
    )]
    pub fn shape_width(self) -> f32 {
        let step = [0.0, 1.0, 2.0, 3.0, 4.0][self.index()];
        (0.7_f64 + step * 0.605).exp() as f32
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
    )]
    pub fn font_size(self) -> f32 {
        [12., 16., 20., 28., 36.][self.index()]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fade {
    #[default]
    Off,
    Shortest,
    Short,
    Medium,
    Long,
}
impl Fade {
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::Shortest,
        Self::Short,
        Self::Medium,
        Self::Long,
    ];
    /// Hold time and fade duration, in seconds; InkWindow.Utils.
    pub fn timing(self) -> Option<(f64, f64)> {
        match self {
            Self::Off => None,
            Self::Shortest => Some((1.0, 0.8)),
            Self::Short => Some((2.0, 1.0)),
            Self::Medium => Some((5.0, 1.5)),
            Self::Long => Some((10.0, 2.0)),
        }
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "The output uses pixel precision; rounding or narrowing to the graphics API is intentional."
    )]
    pub fn opacity(self, elapsed: f64) -> f32 {
        self.timing().map_or(1.0, |(hold, duration)| {
            (1.0 - ((elapsed - hold) / duration).max(0.0)).clamp(0.0, 1.0) as f32
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Shortest => "1 s",
            Self::Short => "2 s",
            Self::Medium => "5 s",
            Self::Long => "10 s",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    #[default]
    Desktop,
    White,
    Black,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub point: Point,
    /// Normalized input pressure: mouse = 0.5, pen = 0..1.
    pub pressure: f32,
}
impl Sample {
    pub fn new(point: Point, pressure: Option<f32>) -> Self {
        Self {
            point,
            pressure: pressure
                .filter(|v| v.is_finite())
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Stroke {
        tool: Tool,
        points: Vec<Sample>,
        /// Absent on older strokes, which retain their original ink geometry.
        #[serde(default)]
        ink: Option<InkOptions>,
    },
    Image {
        at: Point,
        bounds: Point,
        png: std::sync::Arc<Vec<u8>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        svg: Option<std::sync::Arc<String>>,
    },
    Text {
        at: Point,
        text: String,
        font_size: f32,
        bounds: Point,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InkOptions {
    pub pressure: bool,
    pub simulate_pressure: bool,
    pub precise: bool,
}

impl InkOptions {
    #[allow(
        clippy::float_cmp,
        reason = "Cache identity and protocol sentinel values require exact comparison."
    )]
    pub fn new(pressure: bool, force: Option<f32>) -> Self {
        let force = force.filter(|v| v.is_finite());
        Self {
            pressure,
            simulate_pressure: force.is_none_or(|v| v == 0.5),
            precise: force.is_some(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub content: Content,
    pub color: [u8; 3],
    pub width: f32,
    pub fade: Fade,
    pub created: f64,
    #[serde(default, skip_serializing_if = "Appearance::is_default")]
    pub appearance: Appearance,
}
impl Element {
    pub fn center(&self) -> Point {
        let (min, max) = match &self.content {
            Content::Stroke { points, .. } => {
                let mut min = Point::new(f32::INFINITY, f32::INFINITY);
                let mut max = Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
                for sample in points {
                    min.x = min.x.min(sample.point.x);
                    min.y = min.y.min(sample.point.y);
                    max.x = max.x.max(sample.point.x);
                    max.y = max.y.max(sample.point.y);
                }
                (min, max)
            }
            Content::Text { at, bounds, .. } | Content::Image { at, bounds, .. } => {
                (*at, Point::new(at.x + bounds.x, at.y + bounds.y))
            }
        };
        Point::new((min.x + max.x) / 2., (min.y + max.y) / 2.)
    }
    pub fn opacity(&self, now: f64) -> f32 {
        self.fade.opacity((now - self.created).max(0.0))
    }
    pub fn valid(&self) -> bool {
        self.width.is_finite()
            && self.width > 0.0
            && self.width <= 500.0
            && self.created.is_finite()
            && self.appearance.valid()
            && match &self.content {
                Content::Stroke { points, .. } => {
                    !points.is_empty()
                        && points.len() <= 100_000
                        && points.iter().all(|s| {
                            s.point.finite()
                                && s.pressure.is_finite()
                                && (0.0..=1.0).contains(&s.pressure)
                        })
                }
                Content::Image {
                    at,
                    bounds,
                    png,
                    svg,
                } => {
                    svg.as_ref()
                        .is_none_or(|source| !source.is_empty() && source.len() <= 32 * 1024 * 1024)
                        && at.finite()
                        && bounds.finite()
                        && bounds.x > 0.
                        && bounds.y > 0.
                        && !png.is_empty()
                        && png.len() <= 32 * 1024 * 1024
                        && image::ImageReader::with_format(
                            std::io::Cursor::new(png.as_slice()),
                            image::ImageFormat::Png,
                        )
                        .into_dimensions()
                        .is_ok_and(|(width, height)| {
                            width > 0
                                && height > 0
                                && width <= 8192
                                && height <= 8192
                                && u64::from(width) * u64::from(height) <= 32 * 1024 * 1024
                        })
                }
                Content::Text {
                    at,
                    text,
                    font_size,
                    bounds,
                } => {
                    at.finite()
                        && text.len() <= 100_000
                        && font_size.is_finite()
                        && (1.0..=500.0).contains(font_size)
                        && bounds.finite()
                        && bounds.x >= 0.0
                        && bounds.y >= 0.0
                }
            }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub color: [u8; 3],
    pub sizes: [Size; 9],
    pub fade: Fade,
    pub background: Background,
    pub cursor_halo: bool,
    pub save_ink: bool,
    #[serde(default)]
    pub pen_pressure: bool,
    #[serde(default)]
    pub shape: ShapeStyle,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            color: [30, 30, 30],
            sizes: [Size::Medium; 9],
            fade: Fade::Off,
            background: Background::Desktop,
            cursor_halo: false,
            save_ink: false,
            pen_pressure: false,
            shape: ShapeStyle::default(),
        }
    }
}
