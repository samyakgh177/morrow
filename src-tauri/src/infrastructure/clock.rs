use chrono::{DateTime, Utc};

use crate::domain::clock::Clock;

/// Stateless production clock returning current UTC system time.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }
}
