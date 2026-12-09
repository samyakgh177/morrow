use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DataDomain {
    Tasks,
    Recurrence,
    Habits,
    Calendar,
    Inbox,
    Notes,
    Areas,
    Goals,
    Milestones,
    Projects,
    Plans,
    Timer,
    Journal,
    History,
    Settings,
}

impl DataDomain {
    pub fn all() -> Vec<Self> {
        vec![
            Self::Tasks,
            Self::Recurrence,
            Self::Habits,
            Self::Calendar,
            Self::Inbox,
            Self::Notes,
            Self::Areas,
            Self::Goals,
            Self::Milestones,
            Self::Projects,
            Self::Plans,
            Self::Timer,
            Self::Journal,
            Self::History,
            Self::Settings,
        ]
    }
}

/// Emitted after every committed backend mutation so frontend queries invalidate cleanly.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct DataChanged {
    pub domains: Vec<DataDomain>,
}
