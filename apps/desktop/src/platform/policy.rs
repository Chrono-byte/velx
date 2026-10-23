use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    Toolbar,
    MonitorOverlay,
    Panel,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    PrimaryToolbar,
    MonitorBounds,
    ToolbarAdjacent,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stacking {
    Above,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Workspace {
    All,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tasklist {
    Hidden,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WindowPolicy {
    pub token: String,
    pub role: WindowRole,
    pub placement: Placement,
    pub monitor: Option<u32>,
    pub anchor: Option<String>,
    pub offset_y: Option<i32>,
    pub stacking: Stacking,
    pub workspace: Workspace,
    pub tasklist: Tasklist,
}

impl WindowPolicy {
    pub fn toolbar(token: String) -> Self {
        Self::new(
            token,
            WindowRole::Toolbar,
            Placement::PrimaryToolbar,
            None,
            None,
            None,
        )
    }

    pub fn panel(token: String, monitor: u32, toolbar: String) -> Self {
        Self::new(
            token,
            WindowRole::Panel,
            Placement::ToolbarAdjacent,
            Some(monitor),
            Some(toolbar),
            Some(monitor as i32),
        )
    }

    pub fn monitor_overlay(token: String, monitor: u32) -> Self {
        Self::new(
            token,
            WindowRole::MonitorOverlay,
            Placement::MonitorBounds,
            Some(monitor),
            None,
            None,
        )
    }

    fn new(
        token: String,
        role: WindowRole,
        placement: Placement,
        monitor: Option<u32>,
        anchor: Option<String>,
        offset_y: Option<i32>,
    ) -> Self {
        Self {
            token,
            role,
            placement,
            monitor,
            anchor,
            offset_y,
            stacking: Stacking::Above,
            workspace: Workspace::All,
            tasklist: Tasklist::Hidden,
        }
    }
}
