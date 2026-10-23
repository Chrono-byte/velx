use crate::model::Tool;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Tool(Tool),
    Visibility,
    Undo,
    Clear,
    Screenshot,
    SizeUp,
    SizeDown,
    Fade,
    Whiteboard,
    Blackboard,
    Ghost,
    LastColor,
    QuickColor(usize),
}

pub enum Hotkeys {
    Native(NativeHotkeys),
    #[cfg(target_os = "linux")]
    Portal(crate::portals::PortalHotkeys),
}
impl Hotkeys {
    pub fn new(ctx: crate::wake::Wake) -> Result<(Self, Vec<String>), String> {
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")
        {
            return Ok((
                Self::Portal(crate::portals::PortalHotkeys::new(ctx)?),
                Vec::new(),
            ));
        }
        NativeHotkeys::new(ctx).map(|(keys, errors)| (Self::Native(keys), errors))
    }
    pub fn drain(&mut self) -> Vec<Action> {
        match self {
            Self::Native(keys) => keys.drain(),
            #[cfg(target_os = "linux")]
            Self::Portal(keys) => keys.drain(),
        }
    }
    pub fn can_restore_toolbar(&self) -> bool {
        match self {
            Self::Native(keys) => keys.can_restore_toolbar(),
            #[cfg(target_os = "linux")]
            Self::Portal(keys) => keys.can_restore_toolbar(),
        }
    }
    pub fn errors(&self) -> Option<Vec<String>> {
        match self {
            Self::Native(_) => None,
            #[cfg(target_os = "linux")]
            Self::Portal(keys) => Some(keys.errors()),
        }
    }
}

#[cfg(target_os = "linux")]
impl Action {
    pub fn id(self) -> String {
        match self {
            Self::Tool(tool) => match tool {
                Tool::Cursor => "cursor",
                Tool::Pen => "pen",
                Tool::Highlighter => "highlight",
                Tool::Eraser => "eraser",
                Tool::Line => "line",
                Tool::Arrow => "arrow",
                Tool::Rectangle => "rectangle",
                Tool::Ellipse => "ellipse",
                Tool::Text => "text",
                Tool::Select => "select",
                Tool::Diamond => "diamond",
                Tool::Hand => "hand",
                Tool::Frame => "frame",
                Tool::Laser => "laser",
                Tool::Lasso => "lasso",
                Tool::Image => "image",
                Tool::AutoShape => "draw-shape",
                Tool::StickyNote => "sticky-note",
                Tool::BucketFill => "bucket-fill",
            }
            .into(),
            Self::Visibility => "visibility".into(),
            Self::Undo => "undo".into(),
            Self::Clear => "clear".into(),
            Self::Screenshot => "screenshot".into(),
            Self::SizeUp => "size-up".into(),
            Self::SizeDown => "size-down".into(),
            Self::Fade => "fade".into(),
            Self::Whiteboard => "whiteboard".into(),
            Self::Blackboard => "blackboard".into(),
            Self::Ghost => "ghost".into(),
            Self::LastColor => "last-color".into(),
            Self::QuickColor(i) => format!("color-{}", i + 1),
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        bindings()
            .into_iter()
            .map(|b| b.action)
            .find(|action| action.id() == id)
    }
}

pub struct NativeHotkeys {
    _manager: GlobalHotKeyManager,
    actions: Vec<(u32, Action)>,
    receiver: std::sync::mpsc::Receiver<GlobalHotKeyEvent>,
}
impl NativeHotkeys {
    pub fn new(ctx: crate::wake::Wake) -> Result<(Self, Vec<String>), String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let (sender, receiver) = std::sync::mpsc::channel();
        GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        }));
        let mut actions = Vec::new();
        let mut errors = Vec::new();
        for binding in bindings() {
            match manager.register(binding.hotkey) {
                Ok(()) => actions.push((binding.hotkey.id(), binding.action)),
                Err(e) => errors.push(format!("{}: {e}", binding.accelerator)),
            }
        }
        Ok((
            Self {
                _manager: manager,
                actions,
                receiver,
            },
            errors,
        ))
    }
    pub fn drain(&self) -> Vec<Action> {
        let mut result = Vec::new();
        while let Ok(event) = self.receiver.try_recv() {
            if event.state == HotKeyState::Pressed
                && let Some((_, action)) = self.actions.iter().find(|(id, _)| *id == event.id)
            {
                result.push(*action);
            }
        }
        result
    }
    pub fn can_restore_toolbar(&self) -> bool {
        let wayland = cfg!(target_os = "linux")
            && (std::env::var_os("WAYLAND_DISPLAY").is_some()
                || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland"));
        !wayland
            && self
                .actions
                .iter()
                .any(|(_, action)| *action == Action::Ghost)
    }
}

pub struct Binding {
    pub hotkey: HotKey,
    pub action: Action,
    pub accelerator: String,
}
pub fn bindings() -> Vec<Binding> {
    let mods = Modifiers::CONTROL | Modifiers::SHIFT;
    let bindings = [
        (Code::Digit1, Action::Visibility),
        (Code::Digit2, Action::Tool(Tool::Cursor)),
        (Code::Digit3, Action::Tool(Tool::Pen)),
        (Code::Digit4, Action::Tool(Tool::Highlighter)),
        (Code::Digit5, Action::Tool(Tool::Eraser)),
        (Code::Digit6, Action::Undo),
        (Code::Digit7, Action::Clear),
        (Code::PrintScreen, Action::Screenshot),
        (Code::BracketRight, Action::SizeUp),
        (Code::BracketLeft, Action::SizeDown),
        (Code::KeyF, Action::Fade),
        (Code::KeyL, Action::Tool(Tool::Line)),
        (Code::KeyE, Action::Tool(Tool::Ellipse)),
        (Code::KeyR, Action::Tool(Tool::Rectangle)),
        (Code::KeyA, Action::Tool(Tool::Arrow)),
        (Code::KeyT, Action::Tool(Tool::Text)),
        (Code::KeyV, Action::Tool(Tool::Select)),
        (Code::KeyD, Action::Tool(Tool::Diamond)),
        (Code::KeyH, Action::Tool(Tool::Hand)),
        (Code::KeyM, Action::Tool(Tool::Frame)),
        (Code::KeyK, Action::Tool(Tool::Laser)),
        (Code::KeyJ, Action::Tool(Tool::Lasso)),
        (Code::KeyX, Action::Tool(Tool::AutoShape)),
        (Code::KeyN, Action::Tool(Tool::StickyNote)),
        (Code::KeyG, Action::Tool(Tool::BucketFill)),
        (Code::KeyW, Action::Whiteboard),
        (Code::KeyB, Action::Blackboard),
        (Code::Digit0, Action::Ghost),
        (Code::Digit9, Action::LastColor),
    ];

    let mut result: Vec<_> = bindings
        .into_iter()
        .map(|(code, action)| Binding {
            hotkey: HotKey::new((action != Action::Screenshot).then_some(mods), code),
            action,
            accelerator: if action == Action::Screenshot {
                "Print".into()
            } else {
                format!("<Control><Shift>{}", key_name(code))
            },
        })
        .collect();
    for (i, code) in [
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
    ]
    .into_iter()
    .enumerate()
    {
        result.push(Binding {
            hotkey: HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), code),
            action: Action::QuickColor(i),
            accelerator: format!("<Alt><Shift>{}", key_name(code)),
        });
    }
    result
}
fn key_name(code: Code) -> &'static str {
    match code {
        Code::Digit0 => "0",
        Code::Digit1 => "1",
        Code::Digit2 => "2",
        Code::Digit3 => "3",
        Code::Digit4 => "4",
        Code::Digit5 => "5",
        Code::Digit6 => "6",
        Code::Digit7 => "7",
        Code::Digit9 => "9",
        Code::PrintScreen => "Print",
        Code::BracketLeft => "bracketleft",
        Code::BracketRight => "bracketright",
        Code::KeyF => "f",
        Code::KeyL => "l",
        Code::KeyE => "e",
        Code::KeyR => "r",
        Code::KeyA => "a",
        Code::KeyT => "t",
        Code::KeyV => "v",
        Code::KeyD => "d",
        Code::KeyH => "h",
        Code::KeyM => "m",
        Code::KeyK => "k",
        Code::KeyJ => "j",
        Code::KeyX => "x",
        Code::KeyN => "n",
        Code::KeyG => "g",
        Code::KeyW => "w",
        Code::KeyB => "b",
        _ => unreachable!("all bindings have a GNOME key name"),
    }
}
