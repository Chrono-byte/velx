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
