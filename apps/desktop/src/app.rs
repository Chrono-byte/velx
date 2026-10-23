mod runtime;
mod view;
mod windows;
pub(crate) use runtime::run;
use view::{Surface, View, icons, toolbar};
mod capture;
mod persistence;
use persistence::load_state;

use crate::{
    editor::{Edit, Editor, InkStyle, Phase, PointerEvent},
    model::{Background, Fade, Point, Settings, Tool},
};
use crate::{
    hotkeys::{Action, Hotkeys},
    platform::{Desktop, Display},
    wake::Wake,
};
use gpui::{Bounds, Pixels};
use std::{collections::BTreeMap, time::Instant};

#[cfg(test)]
mod tests;

const QUICK: [[u8; 3]; 6] = [
    [0, 255, 255],
    [255, 255, 0],
    [255, 0, 255],
    [0, 0, 0],
    [0, 128, 0],
    [255, 0, 0],
];

struct Preferences {
    background: Background,
    cursor_halo: bool,
    save_ink: bool,
}
impl From<&Settings> for Preferences {
    fn from(settings: &Settings) -> Self {
        Self {
            background: settings.background,
            cursor_halo: settings.cursor_halo,
            save_ink: settings.save_ink,
        }
    }
}

#[derive(Clone, Copy)]
enum Command {
    Action(Action),
    Edit(Edit),
    Finish(bool),
    ClosePanel,
    Dismiss,
    CollapseToolbar,
    ShapePanel(Tool),
    TogglePanel(toolbar::Panel),
    OpenPanel(toolbar::Panel),
    Color([u8; 3]),
    CustomColor,
    Background(Background),
    ToggleHalo,
    MenuAction(Action),
    MenuRedo,
    Redo,
    PickColor {
        x: f32,
        y: f32,
        hue: bool,
    },
    NudgeColor {
        dx: f32,
        dy: f32,
        hue: bool,
    },
}

pub struct App {
    ctx: Wake,
    editor: Editor,
    preferences: Preferences,
    ink_visible: bool,
    ghost: bool,
    toolbar_state: toolbar::State,
    popout: Option<(String, Bounds<Pixels>)>,
    displays: Vec<Display>,
    selected: usize,
    desktop: Option<Desktop>,
    hotkeys: Option<Hotkeys>,
    hotkey_errors: Vec<String>,
    capture: capture::Capture,
    screenshot_folder: String,
    status: String,
    start: Instant,
    cursor: Option<Point>,
}

impl App {
    pub fn new(
        ctx: Wake,
        displays: Vec<Display>,
        mut desktop: Desktop,
    ) -> Self {
        let saved = load_state();
        let preferences = Preferences::from(&saved.settings);
        let editor = Editor::new(
            InkStyle::from(&saved.settings),
            if saved.settings.save_ink {
                saved.boards
            } else {
                BTreeMap::new()
            },
        );
        let (hotkeys, errors) = match Hotkeys::new(ctx.clone()) {
            Ok((h, e)) => (Some(h), e),
            Err(e) => (None, vec![e]),
        };
        let selected = displays.iter().position(|d| d.primary).unwrap_or(0);
        desktop.configure(&ctx, saved.settings.cursor_halo, false, true);
        Self {
            ctx,
            editor,
            preferences,
            ink_visible: true,
            ghost: false,
            toolbar_state: toolbar::State::default(),
            popout: None,
            displays,
            selected,
            desktop: Some(desktop),
            hotkeys,
            hotkey_errors: errors,
            capture: capture::Capture::default(),
            screenshot_folder: if saved.screenshot_folder.is_empty() {
                "screenshots".into()
            } else {
                saved.screenshot_folder
            },
            status: String::new(),
            start: Instant::now(),
            cursor: None,
        }
    }
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
    fn finish_input(&mut self, commit: bool) {
        self.editor.finish(commit, self.now());
    }
    fn choose_tool(&mut self, tool: Tool) {
        self.editor.edit(Edit::Tool(tool), self.now());
        self.toolbar_state.selected_tool(tool);
        self.status.clear();
        self.capture.cancel_selection();
        self.ink_visible = true;
    }
    fn choose_color(&mut self, color: [u8; 3]) {
        self.editor.edit(Edit::Color(color), self.now());
    }
    fn size_delta(&mut self, delta: i32) {
        self.editor.edit(Edit::SizeDelta(delta), self.now());
    }
    fn dispatch(&mut self, command: Command) {
        match command {
            Command::Action(action) => self.action(action),
            Command::Edit(edit) => {
                self.editor.edit(edit, self.now());
                self.toolbar_state.panel = None;
            }
            Command::Finish(commit) => self.finish_input(commit),
            Command::ClosePanel => self.toolbar_state.panel = None,
            Command::Dismiss => {
                self.toolbar_state.panel = None;
                self.status.clear();
                self.capture.cancel_selection();
            }
            Command::CollapseToolbar => self.toolbar_state.collapse(),
            Command::ShapePanel(tool) => {
                self.choose_tool(tool);
                self.toolbar_state.toggle(toolbar::Panel::Shape);
            }
            Command::TogglePanel(panel) => self.toolbar_state.toggle(panel),
            Command::OpenPanel(panel) => self.toolbar_state.panel = Some(panel),
            Command::Color(color) => {
                self.choose_color(color);
                self.toolbar_state.panel = None;
            }
            Command::CustomColor => {
                self.toolbar_state.picker =
                    view::color_picker::Picker::from_rgb(
                        self.editor.style().color,
                    );
                self.toolbar_state.panel = Some(toolbar::Panel::CustomColor);
            }
            Command::Background(background) => {
                self.preferences.background = background;
                self.toolbar_state.panel = None;
            }
            Command::ToggleHalo => {
                self.preferences.cursor_halo = !self.preferences.cursor_halo;
                self.toolbar_state.panel = None;
            }
            Command::MenuAction(action) => {
                self.action(action);
                self.toolbar_state.panel = None;
            }
            Command::Redo => self.editor.edit(Edit::Redo, self.now()),
            Command::MenuRedo => {
                self.editor.edit(Edit::Redo, self.now());
                self.toolbar_state.panel = None;
            }
            Command::PickColor {
                x,
                y,
                hue,
            } => {
                self.toolbar_state.picker =
                    self.toolbar_state.picker.color_at(x, y, hue);
                self.choose_color(self.toolbar_state.picker.rgb());
            }
            Command::NudgeColor {
                dx,
                dy,
                hue,
            } => {
                let picker = self.toolbar_state.picker;
                self.toolbar_state.picker = picker.nudge(dx, dy, hue);
                self.choose_color(self.toolbar_state.picker.rgb());
            }
        }
    }
    fn action(&mut self, action: Action) {
        match action {
            Action::Tool(tool) => self.choose_tool(tool),
            Action::Visibility => {
                self.finish_input(true);
                self.ink_visible = !self.ink_visible;
            }
            Action::Undo => self.editor.edit(Edit::Undo, self.now()),
            Action::Clear => self.editor.edit(Edit::Clear, self.now()),
            Action::Screenshot => {
                let portal = self
                    .desktop
                    .as_ref()
                    .is_some_and(Desktop::uses_capture_portal);
                if self.capture.begin(self.selected, portal, Instant::now()) {
                    self.finish_input(true);
                    if portal {
                        self.toolbar_state.panel = None;
                    }
                    self.ink_visible = true;
                }
            }
            Action::SizeUp => self.size_delta(1),
            Action::SizeDown => self.size_delta(-1),
            Action::Fade => {
                let i = Fade::ALL
                    .iter()
                    .position(|f| *f == self.editor.style().fade)
                    .unwrap_or(0);
                self.editor
                    .edit(Edit::Fade(Fade::ALL[(i + 1) % 5]), self.now());
            }
            Action::Whiteboard => {
                self.preferences.background =
                    if self.preferences.background == Background::White {
                        Background::Desktop
                    } else {
                        Background::White
                    }
            }
            Action::Blackboard => {
                self.preferences.background =
                    if self.preferences.background == Background::Black {
                        Background::Desktop
                    } else {
                        Background::Black
                    }
            }
            Action::Ghost => {
                if self.ghost
                    || self
                        .hotkeys
                        .as_ref()
                        .is_some_and(Hotkeys::can_restore_toolbar)
                {
                    self.ghost = !self.ghost;
                } else {
                    self.status =
                        "Ghost mode needs a working global shortcut to restore the toolbar.".into();
                }
            }
            Action::LastColor => self.editor.edit(Edit::LastColor, self.now()),
            Action::QuickColor(i) => self.choose_color(QUICK[i]),
        }
    }
    fn pointer(
        &mut self,
        display: &Display,
        id: u64,
        phase: Phase,
        pos: Point,
        force: Option<f32>,
    ) {
        if self.capture.busy()
            || (self.editor.tool() == Tool::Cursor && !self.capture.selecting())
            || self
                .editor
                .text()
                .is_some_and(|edit| edit.display == display.key)
        {
            return;
        }
        let point = Point::new(pos.x, pos.y);
        if !point.finite() {
            return;
        }
        if self.capture.selecting() {
            let index = self.displays.iter().position(|d| d.key == display.key);
            self.capture.pointer(display, phase, point, index, Instant::now());
            return;
        }
        self.editor.pointer(
            &display.key,
            PointerEvent {
                id,
                phase,
                point,
                force,
            },
            self.now(),
        );
    }
}
