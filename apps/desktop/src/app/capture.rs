use crate::{editor::Phase, geometry::capture_region, model::Point};
use crate::{
    platform::{CaptureSource, Desktop, Display},
    wake::Wake,
};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Selecting {
        selection: Option<(String, Point, Point)>,
    },
    Settling {
        index: usize,
        region: Option<[u32; 4]>,
        ready: Instant,
    },
    Capturing(mpsc::Receiver<Result<PathBuf, String>>),
}
#[derive(Default)]
pub(super) struct Capture {
    state: State,
}
impl Capture {
    pub fn selecting(&self) -> bool {
        matches!(self.state, State::Selecting { .. })
    }
    pub fn busy(&self) -> bool {
        matches!(self.state, State::Settling { .. } | State::Capturing(_))
    }
    pub fn selection(&self) -> Option<&(String, Point, Point)> {
        if let State::Selecting {
            selection,
        } = &self.state
        {
            selection.as_ref()
        } else {
            None
        }
    }
    pub fn next_repaint(&self, now: Instant) -> Option<Duration> {
        if let State::Settling {
            ready,
            ..
        } = self.state
        {
            Some(ready.saturating_duration_since(now))
        } else {
            None
        }
    }
    pub fn begin(&mut self, index: usize, portal: bool, now: Instant) -> bool {
        if self.busy() {
            return false;
        }
        self.state = if portal {
            State::Settling {
                index,
                region: None,
                ready: now + Duration::from_millis(200),
            }
        } else {
            State::Selecting {
                selection: None,
            }
        };
        true
    }
    pub fn cancel_selection(&mut self) {
        if self.selecting() {
            self.reset();
        }
    }
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }
    pub fn displays_changed(&mut self) {
        if !matches!(self.state, State::Capturing(_)) {
            self.reset();
        }
    }
    pub fn pointer(
        &mut self,
        display: &Display,
        phase: Phase,
        point: Point,
        index: Option<usize>,
        now: Instant,
    ) {
        let State::Selecting {
            selection,
        } = &mut self.state
        else {
            return;
        };
        match phase {
            Phase::Start => {
                *selection = Some((display.key.clone(), point, point))
            }
            Phase::Move => {
                if let Some((key, _, end)) = selection
                    && key == &display.key
                {
                    *end = point;
                }
            }
            Phase::End => {
                if let Some((key, start, _)) = selection.take()
                    && key == display.key
                    && let Some(region) = capture_region(
                        start,
                        point,
                        display.scale,
                        display.width,
                        display.height,
                    )
                    && let Some(index) = index
                {
                    self.state = State::Settling {
                        index,
                        region: Some(region),
                        ready: now + Duration::from_millis(200),
                    };
                }
            }
            Phase::Cancel => *selection = None,
        }
    }
    pub fn tick(
        &mut self,
        displays: &[Display],
        desktop: Option<&Desktop>,
        folder: &str,
        wake: &Wake,
        now: Instant,
    ) -> Option<String> {
        let mut status = None;
        if let State::Capturing(receiver) = &self.state
            && let Some(result) = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Capture worker stopped unexpectedly.".into()))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            }
        {
            self.state = State::Idle;
            status = Some(match result {
                Ok(path) => format!("Saved {}", path.display()),
                Err(error) => format!("Screenshot failed: {error}"),
            });
        }
        if let State::Settling {
            index,
            region,
            ready,
        } = self.state
            && now >= ready
        {
            let display = &displays[index];
            let source = desktop
                .map_or(CaptureSource::Monitor(display.id), |desktop| {
                    desktop.capture_source(display)
                });
            let folder = PathBuf::from(folder);
            let ctx = wake.clone();
            let (sender, receiver) = mpsc::channel();
            self.state = State::Capturing(receiver);
            std::thread::spawn(move || {
                let result = (|| {
                    let image = source.capture(region)?;
                    std::fs::create_dir_all(&folder)
                        .map_err(|e| e.to_string())?;
                    let stamp = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_err(|e| e.to_string())?
                        .as_nanos();
                    let path = folder.join(format!("velx-{stamp}.png"));
                    image.save(&path).map_err(|e| e.to_string())?;
                    Ok(path)
                })();
                let _ = sender.send(result);
                ctx.request_repaint();
            });
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn display() -> Display {
        Display {
            id: 1,
            primary: true,
            key: "test-display".into(),
            title: "test-overlay".into(),
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 2.0,
        }
    }
    #[test]
    fn region_capture_uses_dpi_scale_and_reverse_drag() {
        let mut capture = Capture::default();
        let now = Instant::now();
        capture.begin(0, false, now);
        capture.pointer(
            &display(),
            Phase::Start,
            Point::new(200.0, 150.0),
            Some(0),
            now,
        );
        capture.pointer(
            &display(),
            Phase::End,
            Point::new(50.0, 20.0),
            Some(0),
            now,
        );
        assert!(matches!(
            capture.state,
            State::Settling {
                region: Some([100, 40, 300, 260]),
                ..
            }
        ));
        assert!(!capture.selecting());
        assert!(capture.selection().is_none());
        assert_eq!(capture.next_repaint(now), Some(Duration::from_millis(200)));
    }
    #[test]
    fn screenshot_worker_failure_restores_toolbar_state() {
        let (sender, receiver) = mpsc::channel();
        let mut capture = Capture {
            state: State::Capturing(receiver),
        };
        drop(sender);
        let status = capture
            .tick(&[], None, "screenshots", &Wake::default(), Instant::now())
            .unwrap();
        assert!(!capture.busy());
        assert!(status.contains("stopped"));
    }
    #[test]
    fn selection_cancellation_and_display_changes_respect_running_workers() {
        let mut capture = Capture::default();
        let now = Instant::now();
        capture.begin(0, false, now);
        capture.pointer(
            &display(),
            Phase::Start,
            Point::new(10.0, 10.0),
            Some(0),
            now,
        );
        capture.cancel_selection();
        assert!(capture.selection().is_none());
        assert!(!capture.selecting());
        capture.begin(0, true, now);
        capture.cancel_selection();
        assert!(capture.busy());
        assert!(!capture.begin(0, false, now));
        capture.displays_changed();
        assert!(!capture.busy());
        let (_sender, receiver) = mpsc::channel();
        capture.state = State::Capturing(receiver);
        capture.displays_changed();
        assert!(capture.busy());
        capture.reset();
        assert!(!capture.busy());
    }
}
