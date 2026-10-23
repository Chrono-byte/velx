use crate::hotkeys::Action;
use ashpd::desktop::screenshot::Screenshot;
use futures_lite::future;
use std::path::PathBuf;

mod control;
mod hotkeys;

pub use hotkeys::PortalHotkeys;

pub const APP_ID: &str = "org.epicpen.EpicPen";
const ACTION_PATH: &str = "/org/epicpen/EpicPen";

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

#[cfg(test)]
mod tests {
    use super::*;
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
