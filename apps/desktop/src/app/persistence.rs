use epic_pen_rs::{engine::Board, model::Settings};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Persisted {
    pub settings: Settings,
    pub boards: BTreeMap<String, Board>,
    pub screenshot_folder: String,
}

pub(super) fn state_path() -> PathBuf {
    directories::ProjectDirs::from("", "", "org.epicpen.EpicPen")
        .map(|d| d.data_dir().join("state.json"))
        .unwrap_or_else(|| PathBuf::from("drawbeam-state.json"))
}
pub(super) fn load_state() -> Persisted {
    let path = state_path();
    load_state_from(&path, &path.with_file_name("app.ron"))
}
pub(super) fn load_state_from(path: &std::path::Path, legacy: &std::path::Path) -> Persisted {
    if let Ok(bytes) = std::fs::read(path) {
        match serde_json::from_slice(&bytes) {
            Ok(state) => return state,
            Err(error) => eprintln!("Could not read saved Velx state: {error}"),
        }
    }
    if let Ok(bytes) = std::fs::read(legacy)
        && let Ok(map) = ron::de::from_bytes::<HashMap<String, String>>(&bytes)
        && let Some(json) = map.get("epic-pen-rust-v1")
        && let Ok(state) = serde_json::from_str(json)
    {
        return state;
    }
    Persisted::default()
}
pub(super) fn save_state(path: &std::path::Path, state: &Persisted) -> Result<(), String> {
    use std::io::Write;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    serde_json::to_writer(file.as_file_mut(), state).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use epic_pen_rs::{
        editor::{Edit, Editor, InkStyle, Phase, PointerEvent},
        model::{Point, Tool},
    };
    #[test]
    fn legacy_settings_and_marks_migrate_without_changing_the_legacy_file() {
        let folder = tempfile::tempdir().unwrap();
        let legacy = folder.path().join("app.ron");
        let path = folder.path().join("state.json");
        let settings = Settings {
            save_ink: true,
            ..Default::default()
        };
        let mut editor = Editor::new(InkStyle::from(&settings), BTreeMap::new());
        editor.edit(Edit::Tool(Tool::Pen), 0.0);
        for (phase, y) in [
            (Phase::Start, 10.0),
            (Phase::Move, 60.0),
            (Phase::End, 100.0),
        ] {
            editor.pointer(
                "test-display",
                PointerEvent {
                    id: 1,
                    phase,
                    point: Point::new(50.0, y),
                    force: Some(0.5),
                },
                0.0,
            );
        }
        let saved = Persisted {
            settings,
            boards: editor.persisted_boards(),
            screenshot_folder: "my-captures".into(),
        };
        let map = HashMap::from([("epic-pen-rust-v1", serde_json::to_string(&saved).unwrap())]);
        let bytes = ron::to_string(&map).unwrap();
        std::fs::write(&legacy, &bytes).unwrap();
        let migrated = load_state_from(&path, &legacy);
        assert_eq!(migrated.screenshot_folder, "my-captures");
        assert_eq!(migrated.boards["test-display"].elements.len(), 1);
        save_state(&path, &migrated).unwrap();
        let mut changed = migrated;
        changed.screenshot_folder = "new-captures".into();
        save_state(&path, &changed).unwrap();
        assert_eq!(
            load_state_from(&path, &legacy).screenshot_folder,
            "new-captures"
        );
        assert_eq!(std::fs::read_to_string(legacy).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
    }
}
