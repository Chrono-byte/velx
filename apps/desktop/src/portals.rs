use crate::hotkeys::{self, Action};
use crate::wake::Wake as Context;
use ashpd::desktop::{
    global_shortcuts::{GlobalShortcuts, NewShortcut},
    screenshot::Screenshot,
};
use futures_lite::{StreamExt, future};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
};

pub const APP_ID: &str = "org.epicpen.EpicPen";
const ACTION_PATH: &str = "/org/epicpen/EpicPen";

enum Event {
    Action(Action),
    External(Action),
    Bound(Vec<String>),
    Error(String),
}
#[derive(Default, serde::Serialize)]
struct Status {
    bound: Vec<String>,
    errors: Vec<String>,
}

struct Control {
    status: Arc<Mutex<Status>>,
    sender: mpsc::Sender<Event>,
    ctx: Context,
}
#[zbus::interface(name = "org.epicpen.EpicPen")]
impl Control {
    fn status(&self) -> String {
        serde_json::to_string(&*self.status.lock().unwrap()).unwrap()
    }
    fn activate(&self, action: &str) -> zbus::fdo::Result<()> {
        let action = Action::from_id(action)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("Unknown action".into()))?;
        self.sender
            .send(Event::External(action))
            .map_err(|_| zbus::fdo::Error::Failed("Application is closing".into()))?;
        self.ctx.request_repaint();
        Ok(())
    }
}

pub fn activate(action: &str) -> Result<(), String> {
    if Action::from_id(action).is_none() {
        return Err(format!("Unknown action: {action}"));
    }
    let connection = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let proxy = zbus::blocking::Proxy::new(&connection, APP_ID, ACTION_PATH, APP_ID)
        .map_err(|e| e.to_string())?;
    proxy
        .call("Activate", &(action,))
        .map_err(|e| format!("Could not send action to the running app: {e}"))
}

pub struct PortalHotkeys {
    _connection: zbus::blocking::Connection,
    events: mpsc::Receiver<Event>,
    stop: async_channel::Sender<()>,
    bound: Vec<String>,
    external_ghost: bool,
    errors: Vec<String>,
}
impl PortalHotkeys {
    pub fn new(ctx: Context) -> Result<Self, String> {
        Self::with_builder(
            ctx,
            zbus::blocking::connection::Builder::session().map_err(|e| e.to_string())?,
        )
    }
    fn with_builder(
        ctx: Context,
        builder: zbus::blocking::connection::Builder<'_>,
    ) -> Result<Self, String> {
        let (sender, events) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let connection = builder
            .name(APP_ID)
            .map_err(|e| e.to_string())?
            .serve_at(
                ACTION_PATH,
                Control {
                    status: status.clone(),
                    sender: sender.clone(),
                    ctx: ctx.clone(),
                },
            )
            .map_err(|e| e.to_string())?
            .build()
            .map_err(|e| e.to_string())?;
        let worker_connection = connection.inner().clone();
        let (stop, stop_rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let notify = |event| {
                match &event {
                    Event::Bound(bound) => {
                        let mut status = status.lock().unwrap();
                        status.bound = bound.clone();
                        status.errors.clear();
                    }
                    Event::Error(error) => {
                        let mut status = status.lock().unwrap();
                        status.bound.clear();
                        status.errors = vec![error.clone()];
                    }
                    _ => {}
                }
                let _ = sender.send(event);
                ctx.request_repaint();
            };
            future::block_on(async {
                let result = shortcut_session(worker_connection, &stop_rx, &notify).await;
                if let Err(error) = result {
                    notify(Event::Error(format!(
                        "Global shortcuts unavailable: {error}. Configure compositor bindings with --action; see README.md."
                    )));
                }
            });
        });
        Ok(Self {
            _connection: connection,
            events,
            stop,
            bound: Vec::new(),
            external_ghost: false,
            errors: Vec::new(),
        })
    }
    pub fn drain(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Action(action) => actions.push(action),
                Event::External(action) => {
                    if action == Action::Ghost {
                        self.external_ghost = true;
                    }
                    actions.push(action);
                }
                Event::Bound(bound) => {
                    self.bound = bound;
                    self.errors.clear();
                }
                Event::Error(error) => {
                    self.bound.clear();
                    self.errors = vec![error];
                }
            }
        }
        actions
    }
    pub fn can_restore_toolbar(&self) -> bool {
        self.external_ghost || self.bound.iter().any(|id| id == "ghost")
    }
    pub fn errors(&self) -> Vec<String> {
        self.errors.clone()
    }
}
impl Drop for PortalHotkeys {
    fn drop(&mut self) {
        let _ = self.stop.try_send(());
    }
}

async fn shortcut_session(
    connection: zbus::Connection,
    stop: &async_channel::Receiver<()>,
    notify: &impl Fn(Event),
) -> Result<(), String> {
    register(&connection).await?;
    let proxy = GlobalShortcuts::with_connection(connection)
        .await
        .map_err(|e| e.to_string())?;
    let mut owners = proxy
        .receive_owner_changed()
        .await
        .map_err(|e| e.to_string())?;
    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(|e| e.to_string())?;
    let result = async {
        let session_path = serde_json::to_value(&session)
            .map_err(|e| e.to_string())?
            .as_str()
            .ok_or("Invalid portal session path")?
            .to_owned();
        let mut closed = session.receive_closed().await.map_err(|e| e.to_string())?;
        let mut activated = proxy.receive_activated().await.map_err(|e| e.to_string())?;
        let mut changed = proxy
            .receive_shortcuts_changed()
            .await
            .map_err(|e| e.to_string())?;
        let shortcuts: Vec<_> = hotkeys::bindings()
            .into_iter()
            .map(|binding| {
                NewShortcut::new(binding.action.id(), binding.action.id().replace('-', " "))
                    .preferred_trigger(Some(portal_trigger(&binding.accelerator).as_str()))
            })
            .collect();
        let bind = async {
            let response = proxy
                .bind_shortcuts(&session, &shortcuts, None, Default::default())
                .await
                .map_err(|e| e.to_string())?
                .response()
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(
                response
                    .shortcuts()
                    .iter()
                    .map(|s| s.id().to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        let result = future::race(async { bind.await.map(Some) }, async {
            let _ = stop.recv().await;
            Ok(None)
        })
        .await;
        let bound = match result {
            Ok(Some(bound)) => bound,
            result => {
                return result.map(|_| ());
            }
        };
        notify(Event::Bound(bound));
        future::race(
            async {
                loop {
                    let update = future::race(
                        async {
                            let signal = activated
                                .next()
                                .await
                                .ok_or("Shortcut portal disconnected")?;
                            if signal.session_handle().as_str() == session_path
                                && let Some(action) = Action::from_id(signal.shortcut_id())
                            {
                                notify(Event::Action(action));
                            }
                            Ok::<_, String>(())
                        },
                        future::race(
                            async {
                                let signal =
                                    changed.next().await.ok_or("Shortcut portal disconnected")?;
                                if signal.session_handle().as_str() == session_path {
                                    notify(Event::Bound(
                                        signal
                                            .shortcuts()
                                            .iter()
                                            .map(|s| s.id().to_owned())
                                            .collect(),
                                    ));
                                }
                                Ok(())
                            },
                            async {
                                future::race(
                                    async {
                                        closed.next().await;
                                    },
                                    async {
                                        owners.next().await;
                                    },
                                )
                                .await;
                                Err("Shortcut portal session closed".into())
                            },
                        ),
                    )
                    .await;
                    update?;
                }
            },
            async {
                let _ = stop.recv().await;
                Ok(())
            },
        )
        .await
    }
    .await;
    let _ = session.close().await;
    result
}

fn portal_trigger(accelerator: &str) -> String {
    accelerator
        .replace("<Control>", "CTRL+")
        .replace("<Shift>", "SHIFT+")
        .replace("<Alt>", "ALT+")
}

async fn register(connection: &zbus::Connection) -> Result<(), String> {
    let options = std::collections::HashMap::<&str, zbus::zvariant::Value<'_>>::new();
    match connection
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.host.portal.Registry"),
            "Register",
            &(APP_ID, options),
        )
        .await
    {
        Ok(_) => Ok(()),
        Err(zbus::Error::MethodError(name, _, _))
            if matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.UnknownMethod"
                    | "org.freedesktop.DBus.Error.UnknownInterface"
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(format!(
            "Desktop registration failed: {error}. Install data/{APP_ID}.desktop with a valid executable path; see README.md"
        )),
    }
}

pub fn capture() -> Result<image::RgbaImage, String> {
    let response = future::block_on(async {
        let connection = zbus::Connection::session()
            .await
            .map_err(|e| e.to_string())?;
        register(&connection).await?;
        Screenshot::request()
            .connection(Some(connection))
            .interactive(true)
            .modal(false)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .response()
            .map_err(|e| e.to_string())
    })?;
    let path = screenshot_path(response.uri().as_str())?;
    image::open(&path)
        .map(|image| image.to_rgba8())
        .map_err(|e| e.to_string())
}
fn screenshot_path(uri: &str) -> Result<PathBuf, String> {
    url::Url::parse(uri)
        .map_err(|e| e.to_string())?
        .to_file_path()
        .map_err(|_| "Screenshot portal returned a non-local file URI".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_use_xdg_trigger_syntax_and_stable_action_ids() {
        let bindings = hotkeys::bindings();
        let mut ids = std::collections::HashSet::new();
        for binding in &bindings {
            let id = binding.action.id();
            assert!(ids.insert(id.clone()));
            assert!(Action::from_id(&id) == Some(binding.action));
            assert!(!portal_trigger(&binding.accelerator).contains('<'));
        }
        assert_eq!(portal_trigger("<Control><Shift>3"), "CTRL+SHIFT+3");
        assert_eq!(portal_trigger("Print"), "Print");
    }
    #[test]
    fn screenshot_uri_decodes_paths_and_rejects_remote_sources() {
        assert_eq!(
            screenshot_path("file:///tmp/screen%20shot.png").unwrap(),
            PathBuf::from("/tmp/screen shot.png")
        );
        assert!(screenshot_path("https://example.com/image.png").is_err());
        assert!(screenshot_path("file://remote/tmp/image.png").is_err());
    }
}

#[cfg(test)]
mod protocol_tests {
    use super::*;
    use std::{
        collections::HashMap,
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    struct Bus(Child);
    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    struct Registry;
    #[zbus::interface(name = "org.freedesktop.host.portal.Registry")]
    impl Registry {
        fn register(&self, _id: &str, _options: HashMap<String, OwnedValue>) {}
    }
    struct Session {
        closed: Arc<AtomicBool>,
    }
    #[zbus::interface(name = "org.freedesktop.portal.Session")]
    impl Session {
        fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }
    struct Portal {
        denied: bool,
        closed: Arc<AtomicBool>,
        path: Arc<Mutex<String>>,
    }
    #[zbus::interface(name = "org.freedesktop.portal.GlobalShortcuts")]
    impl Portal {
        #[zbus(property)]
        fn version(&self) -> u32 {
            2
        }
        async fn create_session(
            &self,
            options: HashMap<String, OwnedValue>,
            #[zbus(connection)] connection: &zbus::Connection,
            #[zbus(header)] header: zbus::message::Header<'_>,
        ) -> OwnedObjectPath {
            let sender = header
                .sender()
                .unwrap()
                .as_str()
                .trim_start_matches(':')
                .replace('.', "_");
            let token: &str = options["session_handle_token"].downcast_ref().unwrap();
            let path = format!("/org/freedesktop/portal/desktop/session/{sender}/{token}");
            *self.path.lock().unwrap() = path.clone();
            connection
                .object_server()
                .at(
                    path.clone(),
                    Session {
                        closed: self.closed.clone(),
                    },
                )
                .await
                .unwrap();
            let results = HashMap::from([("session_handle", Value::from(path.as_str()))]);
            respond(connection, &header, &options, 0, results).await
        }
        async fn bind_shortcuts(
            &self,
            _session: OwnedObjectPath,
            shortcuts: Vec<(String, HashMap<String, OwnedValue>)>,
            _parent: &str,
            options: HashMap<String, OwnedValue>,
            #[zbus(connection)] connection: &zbus::Connection,
            #[zbus(header)] header: zbus::message::Header<'_>,
        ) -> OwnedObjectPath {
            let shortcuts: Vec<_> = shortcuts
                .into_iter()
                .map(|(id, _)| {
                    (
                        id,
                        HashMap::from([
                            ("description", Value::from("Test action")),
                            ("trigger_description", Value::from("CTRL+SHIFT+1")),
                        ]),
                    )
                })
                .collect();
            let results = HashMap::from([("shortcuts", Value::new(shortcuts))]);
            respond(
                connection,
                &header,
                &options,
                u32::from(self.denied),
                results,
            )
            .await
        }
    }
    async fn respond(
        connection: &zbus::Connection,
        header: &zbus::message::Header<'_>,
        options: &HashMap<String, OwnedValue>,
        code: u32,
        results: HashMap<&str, Value<'_>>,
    ) -> OwnedObjectPath {
        let sender = header.sender().unwrap();
        let unique = sender.as_str().trim_start_matches(':').replace('.', "_");
        let token: &str = options["handle_token"].downcast_ref().unwrap();
        let path = OwnedObjectPath::try_from(format!(
            "/org/freedesktop/portal/desktop/request/{unique}/{token}"
        ))
        .unwrap();
        connection
            .emit_signal(
                Some(sender.as_str()),
                &path,
                "org.freedesktop.portal.Request",
                "Response",
                &(code, results),
            )
            .await
            .unwrap();
        path
    }
    fn wait(mut predicate: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !predicate() {
            assert!(Instant::now() < deadline, "Portal state did not arrive");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn fixture(
        denied: bool,
    ) -> (
        Bus,
        zbus::blocking::Connection,
        PortalHotkeys,
        Arc<AtomicBool>,
        Arc<Mutex<String>>,
    ) {
        let mut bus = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut address = String::new();
        BufReader::new(bus.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let closed = Arc::new(AtomicBool::new(false));
        let path = Arc::new(Mutex::new(String::new()));
        let server = zbus::blocking::connection::Builder::address(address.trim())
            .unwrap()
            .name("org.freedesktop.portal.Desktop")
            .unwrap()
            .serve_at("/org/freedesktop/portal/desktop", Registry)
            .unwrap()
            .serve_at(
                "/org/freedesktop/portal/desktop",
                Portal {
                    denied,
                    closed: closed.clone(),
                    path: path.clone(),
                },
            )
            .unwrap()
            .build()
            .unwrap();
        let keys = PortalHotkeys::with_builder(
            Context::default(),
            zbus::blocking::connection::Builder::address(address.trim()).unwrap(),
        )
        .unwrap();
        (Bus(bus), server, keys, closed, path)
    }
    #[test]
    fn portal_events_are_session_scoped_and_revocation_disables_ghost() {
        let (_bus, server, mut keys, closed, path) = fixture(false);
        wait(|| {
            keys.drain();
            keys.can_restore_toolbar()
        });
        let control = zbus::blocking::Proxy::new(&server, APP_ID, ACTION_PATH, APP_ID).unwrap();
        control.call::<_, _, ()>("Activate", &("pen",)).unwrap();
        let mut external = Vec::new();
        wait(|| {
            external.extend(keys.drain());
            !external.is_empty()
        });
        assert!(external == vec![Action::Tool(epic_pen_rs::model::Tool::Pen)]);
        assert!(control.call::<_, _, ()>("Activate", &("unknown",)).is_err());
        let options = HashMap::<&str, Value<'_>>::new();
        server
            .emit_signal(
                None::<&str>,
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.GlobalShortcuts",
                "Activated",
                &(
                    OwnedObjectPath::try_from("/other_session").unwrap(),
                    "pen",
                    0_u64,
                    &options,
                ),
            )
            .unwrap();
        let session = OwnedObjectPath::try_from(path.lock().unwrap().clone()).unwrap();
        server
            .emit_signal(
                None::<&str>,
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.GlobalShortcuts",
                "Activated",
                &(&session, "undo", 1_u64, &options),
            )
            .unwrap();
        let mut actions = Vec::new();
        wait(|| {
            actions.extend(keys.drain());
            !actions.is_empty()
        });
        assert!(actions == vec![Action::Undo]);
        let empty: Vec<(String, HashMap<String, Value<'_>>)> = Vec::new();
        server
            .emit_signal(
                None::<&str>,
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.GlobalShortcuts",
                "ShortcutsChanged",
                &(&session, empty),
            )
            .unwrap();
        wait(|| {
            keys.drain();
            !keys.can_restore_toolbar()
        });
        server
            .emit_signal(
                None::<&str>,
                &session,
                "org.freedesktop.portal.Session",
                "Closed",
                &options,
            )
            .unwrap();
        wait(|| {
            keys.drain();
            !keys.errors().is_empty()
        });
        assert!(!keys.can_restore_toolbar());
        drop(keys);
        wait(|| closed.load(Ordering::SeqCst));
    }
    #[test]
    fn denied_binding_closes_the_session_and_reports_no_recovery_shortcut() {
        let (_bus, _server, mut keys, closed, _path) = fixture(true);
        wait(|| {
            keys.drain();
            !keys.errors().is_empty()
        });
        assert!(!keys.can_restore_toolbar());
        assert!(closed.load(Ordering::SeqCst));
    }
}
