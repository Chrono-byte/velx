use crate::{engine::Board, model::Settings};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Persisted {
    pub settings: Settings,
    pub boards: BTreeMap<String, Board>,
    pub screenshot_folder: String,
}

pub(super) fn state_path() -> PathBuf {
    directories::ProjectDirs::from("", "", "org.epicpen.EpicPen").map_or_else(
        || PathBuf::from("drawbeam-state.json"),
        |d| d.data_dir().join("state.json"),
    )
}
pub(super) fn load_state() -> Persisted {
    let path = state_path();
    load_state_from(&path)
}
pub(super) fn load_state_from(path: &std::path::Path) -> Persisted {
    if let Ok(bytes) = std::fs::read(path) {
        match serde_json::from_slice(&bytes) {
            Ok(state) => return state,
            Err(error) => eprintln!("Could not read saved Velx state: {error}"),
        }
    }
    Persisted::default()
}
pub(super) fn save_state(
    path: &std::path::Path,
    state: &Persisted,
) -> Result<(), String> {
    use std::io::Write;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut file =
        tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    serde_json::to_writer(file.as_file_mut(), state)
        .map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editor::{Edit, Editor, InkStyle, Phase, PointerEvent},
        model::{Content, Point, Tool},
    };
    #[test]
    fn settings_and_marks_survive_saving_and_replacing_state() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.json");
        let settings = Settings {
            save_ink: true,
            ..Default::default()
        };
        let mut editor =
            Editor::new(InkStyle::from(&settings), BTreeMap::new());
        editor.edit(Edit::Tool(Tool::Highlighter), 0.0);
        for (phase, y, pressure) in [
            (Phase::Start, 10.0, 0.2),
            (Phase::Move, 60.0, 0.8),
            (Phase::End, 100.0, 0.5),
        ] {
            editor.pointer(
                "test-display",
                PointerEvent {
                    id: 1,
                    phase,
                    point: Point::new(50.0, y),
                    force: Some(pressure),
                },
                0.0,
            );
        }
        let saved = Persisted {
            settings,
            boards: editor.persisted_boards(),
            screenshot_folder: "my-captures".into(),
        };
        save_state(&path, &saved).unwrap();
        let loaded = load_state_from(&path);
        assert_eq!(loaded.screenshot_folder, "my-captures");
        assert!(loaded.settings.save_ink);
        assert_eq!(
            loaded.boards["test-display"].elements,
            saved.boards["test-display"].elements
        );
        let Content::Stroke {
            tool,
            points,
            ..
        } = &loaded.boards["test-display"].elements[0].content
        else {
            panic!("expected the saved highlighter stroke");
        };
        assert_eq!(*tool, Tool::Highlighter);
        assert_eq!(
            points.iter().map(|sample| sample.pressure).collect::<Vec<_>>(),
            [0.2, 0.8, 0.5]
        );
        let mut changed = loaded;
        changed.screenshot_folder = "new-captures".into();
        save_state(&path, &changed).unwrap();
        let replaced = load_state_from(&path);
        assert_eq!(replaced.screenshot_folder, "new-captures");
        assert_eq!(
            replaced.boards["test-display"].elements,
            saved.boards["test-display"].elements
        );
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
