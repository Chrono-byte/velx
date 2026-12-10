use super::{Backend, Display};
use crate::{model::Point, wake::Wake};
use gpui::{Bounds, Pixels, Window, point, px, size};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSEvent, NSPopUpMenuWindowLevel, NSScreen, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, ns_string};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub struct Desktop {
    displays: Vec<Display>,
}

impl Desktop {
    pub fn connect(backend: Backend) -> Result<(Self, Vec<Display>), String> {
        if backend != Backend::Auto {
            return Err("Backend selection is only supported on Linux.".into());
        }
        let displays = displays();
        if displays.is_empty() {
            return Err("No displays found. Start Velx from a macOS desktop session.".into());
        }
        Ok((
            Self {
                displays: displays.clone(),
            },
            displays,
        ))
    }

    pub fn refresh_displays(&mut self) {
        let updated = displays();
        if !updated.is_empty() {
            self.displays = updated;
        }
    }

    pub fn current_displays(&self) -> Option<Vec<Display>> {
        Some(self.displays.clone())
    }

    pub fn is_wayland(&self) -> bool {
        false
    }

    pub fn drain_events(&mut self) -> Result<(), String> {
        Ok(())
    }

    pub fn configure(&mut self, _: &Wake, _: bool, _: bool, _: bool) {}

    pub fn healthy(&self) -> bool {
        true
    }

    #[allow(
        clippy::cast_possible_truncation,
        reason = "The drawing model uses f32 screen coordinates."
    )]
    pub fn cursor(&self) -> Option<Point> {
        let mouse = NSEvent::mouseLocation();
        Some(Point::new(
            mouse.x as f32,
            (primary_top()? - mouse.y) as f32,
        ))
    }

    pub fn maintain(&mut self, toolbar: &Window, displays: &[Display]) {
        let Some(bounds) = window_bounds(toolbar) else {
            return;
        };
        if displays
            .iter()
            .any(|display| display.logical_bounds(false).contains(&bounds.center()))
        {
            return;
        }
        if let Some(display) = displays.iter().find(|display| display.primary) {
            let origin = display.logical_bounds(false).origin + point(px(24.), px(48.));
            place_window(toolbar, Bounds::new(origin, bounds.size));
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Display frames use integral global origins and nonnegative backing pixel sizes."
)]
fn displays() -> Vec<Display> {
    let Some(marker) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let screens = NSScreen::screens(marker);
    let Some(primary) = screens.firstObject() else {
        return Vec::new();
    };
    let top = primary.frame().max().y;
    let mut displays: Vec<_> = screens
        .iter()
        .filter_map(|screen| {
            let id = screen
                .deviceDescription()
                .objectForKey(ns_string!("NSScreenNumber"))?
                .downcast::<NSNumber>()
                .ok()?
                .unsignedIntValue();
            let frame = screen.frame();
            let scale = screen.backingScaleFactor();
            Some(Display {
                id,
                primary: screen == primary,
                key: format!("{}-{id}", screen.localizedName()),
                title: format!("Velx Ink {} {id}", std::process::id()),
                x: frame.origin.x as i32,
                y: (top - frame.max().y) as i32,
                width: (frame.size.width * scale).round() as u32,
                height: (frame.size.height * scale).round() as u32,
                scale: scale as f32,
            })
        })
        .collect();
    displays.sort_by(|a, b| a.key.cmp(&b.key));
    displays
}

fn primary_top() -> Option<f64> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    Some(screens.firstObject()?.frame().max().y)
}

fn native_window(window: &Window) -> Option<Retained<NSWindow>> {
    let _marker = MainThreadMarker::new()?;
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: GPUI owns the live NSView for the lifetime of the borrowed window handle.
    unsafe { handle.ns_view.cast::<NSView>().as_ref() }.window()
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "GPUI uses f32 logical screen coordinates."
)]
pub fn window_bounds(window: &Window) -> Option<Bounds<Pixels>> {
    let frame = native_window(window)?.frame();
    Some(Bounds::new(
        point(
            px(frame.origin.x as f32),
            px((primary_top()? - frame.max().y) as f32),
        ),
        size(px(frame.size.width as f32), px(frame.size.height as f32)),
    ))
}

pub fn place_window(window: &Window, bounds: Bounds<Pixels>) {
    if let (Some(native), Some(top)) = (native_window(window), primary_top()) {
        let frame = NSRect::new(
            NSPoint::new(
                f64::from(bounds.origin.x.as_f32()),
                top - f64::from(bounds.bottom().as_f32()),
            ),
            NSSize::new(
                f64::from(bounds.size.width.as_f32()),
                f64::from(bounds.size.height.as_f32()),
            ),
        );
        if native.frame() != frame {
            native.setFrame_display(frame, false);
        }
    }
}

pub fn prepare_window(window: &Window, bounds: Bounds<Pixels>, ink: bool) {
    if let Some(native) = native_window(window) {
        // Borderless panels have no traffic lights and can cover the menu-bar area.
        native.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        native.setHidesOnDeactivate(false);
        native.setHasShadow(false);
        // Ink can open after the toolbar, including when a screen reconnects.
        native.setLevel(NSPopUpMenuWindowLevel - isize::from(ink));
        native.setIgnoresMouseEvents(ink);
        place_window(window, bounds);
        native.orderFrontRegardless();
    }
}

pub fn set_passthrough(window: &Window, passthrough: bool) {
    if let Some(native) = native_window(window) {
        native.setIgnoresMouseEvents(passthrough);
    }
}
mod capture;

pub(super) use capture::capture;
