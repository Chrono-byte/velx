mod view;
mod windows;
use view::{Surface, View, icons, toolbar};
mod capture;
mod persistence;
use persistence::{Persisted, load_state, save_state, state_path};

use crate::{
    editor::{Edit, Editor, InkStyle, Phase, PointerEvent},
    model::{Background, Fade, Point, Settings, Tool},
};
use crate::{
    hotkeys::{Action, Hotkeys},
    platform::{Desktop, Display},
    wake::Wake,
};
use gpui::{AppContext, Bounds, Pixels};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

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
                    || self.hotkeys.as_ref().is_some_and(
                        Hotkeys::can_restore_toolbar,
                    )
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
    fn repaint_delay(&self) -> Option<Duration> {
        let now = self.now();
        let fade = self.editor.repaint_delay(now);
        let halo = (self.preferences.cursor_halo
            && !self
                .desktop
                .as_ref()
                .is_some_and(Desktop::is_wayland))
        .then_some(Duration::from_millis(16));
        let capture = self.capture.next_repaint(Instant::now());
        [fade, halo, capture].into_iter().flatten().min()
    }
    fn capture_tick(&mut self) {
        if let Some(status) = self.capture.tick(
            &self.displays,
            self.desktop.as_ref(),
            &self.screenshot_folder,
            &self.ctx,
            Instant::now(),
        ) {
            self.status = status;
        }
    }
}

impl App {
    fn snapshot(&self) -> Persisted {
        let style = self.editor.style();
        Persisted {
            settings: Settings {
                color: style.color,
                sizes: style.sizes,
                fade: style.fade,
                pen_pressure: style.pen_pressure,
                background: self.preferences.background,
                cursor_halo: self.preferences.cursor_halo,
                save_ink: self.preferences.save_ink,
            },
            boards: if self.preferences.save_ink {
                self.editor.persisted_boards()
            } else {
                BTreeMap::new()
            },
            screenshot_folder: self.screenshot_folder.clone(),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        save_state(&state_path(), &self.snapshot())
    }
    fn hidden(&self) -> bool {
        self.ghost || self.capture.busy()
    }
    fn passthrough(&self) -> bool {
        self.capture.busy()
            || !self
                .desktop
                .as_ref()
                .is_none_or(Desktop::healthy)
            || ((self.editor.tool() == Tool::Cursor || !self.ink_visible)
                && !self.capture.selecting())
    }
    fn tick(&mut self) {
        if let Some(desktop) = &mut self.desktop
            && desktop.healthy()
            && let Err(error) = desktop.drain_events()
        {
            self.finish_input(false);
            self.editor.edit(Edit::Tool(Tool::Cursor), self.now());
            self.ink_visible = false;
            self.ghost = false;
            self.toolbar_state.panel = None;
            self.capture.reset();
            self.status = format!(
                "Wayland companion disconnected. Enable it and restart the app. {error}"
            );
        }
        if let Some(displays) = self
            .desktop
            .as_ref()
            .and_then(Desktop::current_displays)
            && !displays.is_empty()
            && displays != self.displays
        {
            let selected_key =
                self.displays.get(self.selected).map(|d| d.key.clone());
            self.finish_input(true);
            self.displays = displays;
            self.selected = self
                .displays
                .iter()
                .position(|d| Some(&d.key) == selected_key.as_ref())
                .or_else(|| self.displays.iter().position(|d| d.primary))
                .unwrap_or(0);
            self.capture.displays_changed();
        }
        if let Some(hotkeys) = &mut self.hotkeys {
            let actions = hotkeys.drain();
            if let Some(errors) = hotkeys.errors() {
                self.hotkey_errors = errors;
            }
            if self.ghost && !hotkeys.can_restore_toolbar() {
                self.ghost = false;
            }
            for action in actions {
                self.action(action);
            }
        }
        self.capture_tick();
        self.editor.prune(self.now());
        self.cursor = self
            .preferences
            .cursor_halo
            .then(|| {
                self.desktop.as_ref().and_then(Desktop::cursor)
            })
            .flatten();
        let hide = self.hidden();
        let passthrough = self.passthrough();
        if let Some(desktop) = &mut self.desktop {
            desktop.configure(
                &self.ctx,
                self.preferences.cursor_halo,
                hide,
                passthrough,
            );
        }
    }
}

pub fn run(mut desktop: Desktop, mut displays: Vec<Display>) {
    crate::platform::application().run(move |cx| {
        if desktop.is_layer_shell() {
            desktop.refresh_layer_displays(cx);
            displays = desktop.current_displays().unwrap_or_default();
            if displays.is_empty() {
                eprintln!(
                    "Velx: The Wayland compositor reported no usable displays."
                );
                cx.quit();
                return;
            }
        }
        icons::install(cx);
        cx.bind_keys(
            gpui_elements::editable_text::actions::default_bindings()
                .as_keybindings(Some(
                gpui_elements::editable_text::actions::DEFAULT_INPUT_CONTEXT,
            )),
        );
        let (wake, receiver) = Wake::channel();
        let app = cx.new(|_| App::new(wake, displays, desktop));
        let mut windows = windows::Windows::new(cx, &app);
        let quit_app = app.clone();
        cx.on_app_quit(move |cx| {
            quit_app.update(cx, |app, _| {
                app.finish_input(true);
                if let Err(error) = app.save() {
                    eprintln!("Could not save Velx state: {error}");
                }
            });
            async {}
        })
        .detach();
        app.read(cx).ctx.request_repaint();
        app.update(cx, |app, _| {
            if let Some(desktop) = &mut app.desktop {
                desktop.refresh_toolbar();
            }
        });
        cx.spawn(async move |cx| {
            let mut saved_at = Instant::now();
            loop {
                let delay = app.read_with(cx, |app, _| {
                    let delay = app
                        .repaint_delay()
                        .unwrap_or(Duration::from_secs(30))
                        .min(Duration::from_secs(30));
                    if app.desktop.as_ref().is_some_and(Desktop::is_layer_shell)
                    {
                        delay.min(Duration::from_secs(2))
                    } else {
                        delay
                    }
                });
                futures_lite::future::race(
                    async {
                        let _ = receiver.recv().await;
                    },
                    async {
                        cx.background_executor().timer(delay).await;
                    },
                )
                .await;
                cx.update(|cx| {
                    app.update(cx, |app, cx| {
                        if let Some(desktop) = &mut app.desktop {
                            desktop.refresh_layer_displays(cx);
                        }
                        app.tick();
                        if saved_at.elapsed() >= Duration::from_secs(30) {
                            if let Err(error) = app.save() {
                                eprintln!(
                                    "Could not autosave Velx state: {error}"
                                );
                            }
                            saved_at = Instant::now();
                        }
                        if app.toolbar_state.panel.is_none()
                            && (!app.status.is_empty()
                                || app.capture.selecting())
                        {
                            app.toolbar_state.panel =
                                Some(toolbar::Panel::Status);
                        }
                        cx.notify();
                    });
                    windows.reconcile(cx, &app);
                });
            }
        })
        .detach();
    });
}

#[cfg(test)]
mod tests;
