use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
        }
    }
    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    pub fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize,
)]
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
}

impl Tool {
    pub const ALL: [Self; 9] = [
        Self::Cursor,
        Self::Pen,
        Self::Highlighter,
        Self::Eraser,
        Self::Line,
        Self::Arrow,
        Self::Rectangle,
        Self::Ellipse,
        Self::Text,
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
        }
    }
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
    pub fn is_shape(self) -> bool {
        matches!(
            self,
            Self::Line | Self::Arrow | Self::Rectangle | Self::Ellipse
        )
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize,
)]
pub enum Size {
    Smallest,
    Small,
    #[default]
    Medium,
    Large,
    Largest,
}
impl Size {
    pub const ALL: [Self; 5] =
        [Self::Smallest, Self::Small, Self::Medium, Self::Large, Self::Largest];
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
        let step = [0.0, 1.0, 2.0, 3.0, 4.0][self.index()];
        ((-0.9_f64 + step * 0.67).exp() * 30.0) as f32
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize,
)]
pub enum Fade {
    #[default]
    Off,
    Shortest,
    Short,
    Medium,
    Long,
}
impl Fade {
    pub const ALL: [Self; 5] =
        [Self::Off, Self::Shortest, Self::Short, Self::Medium, Self::Long];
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
            (1.0 - ((elapsed - hold) / duration).max(0.0)).clamp(0.0, 1.0)
                as f32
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

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize,
)]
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
}
impl Element {
    pub fn opacity(&self, now: f64) -> f32 {
        self.fade.opacity((now - self.created).max(0.0))
    }
    pub fn valid(&self) -> bool {
        self.width.is_finite()
            && self.width > 0.0
            && self.width <= 500.0
            && self.created.is_finite()
            && match &self.content {
                Content::Stroke {
                    points,
                    ..
                } => {
                    !points.is_empty()
                        && points.len() <= 100_000
                        && points.iter().all(|s| {
                            s.point.finite()
                                && s.pressure.is_finite()
                                && (0.0..=1.0).contains(&s.pressure)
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
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            color: [255, 0, 0],
            sizes: [Size::Medium; 9],
            fade: Fade::Off,
            background: Background::Desktop,
            cursor_halo: false,
            save_ink: false,
            pen_pressure: false,
        }
    }
}
