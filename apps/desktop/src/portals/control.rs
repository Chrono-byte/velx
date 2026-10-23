use crate::hotkeys::Action;
use crate::wake::Wake as Context;
use std::sync::{Arc, Mutex, mpsc};

pub(super) enum Event {
    Action(Action),
    External(Action),
    Bound(Vec<String>),
    Error(String),
}
#[derive(Default, serde::Serialize)]
pub(super) struct Status {
    pub(super) bound: Vec<String>,
    pub(super) errors: Vec<String>,
}

pub(super) struct Control {
    pub(super) status: Arc<Mutex<Status>>,
    pub(super) sender: mpsc::Sender<Event>,
    pub(super) ctx: Context,
}
#[zbus::interface(name = "org.epicpen.EpicPen")]
impl Control {
    fn status(&self) -> zbus::fdo::Result<String> {
        let status = self
            .status
            .lock()
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))?;
        serde_json::to_string(&*status)
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }
    fn activate(&self, action: &str) -> zbus::fdo::Result<()> {
        let action = Action::from_id(action).ok_or_else(|| {
            zbus::fdo::Error::InvalidArgs("Unknown action".into())
        })?;
        self.sender.send(Event::External(action)).map_err(|_| {
            zbus::fdo::Error::Failed("Application is closing".into())
        })?;
        self.ctx.request_repaint();
        Ok(())
    }
}
