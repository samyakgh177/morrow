use std::sync::RwLock;

use chrono::{DateTime, NaiveTime, Utc};
use chrono_tz::Tz;

use crate::domain::clock::{Clock, ClockConfigSink};

/// Production clock backed by UTC system time and dynamic settings configuration.
pub struct SystemClock {
    timezone: RwLock<Tz>,
    day_start: RwLock<NaiveTime>,
}

impl SystemClock {
    pub fn new(timezone: Tz, day_start: NaiveTime) -> Self {
        Self {
            timezone: RwLock::new(timezone),
            day_start: RwLock::new(day_start),
        }
    }

    pub fn update_config(&self, timezone: Tz, day_start: NaiveTime) {
        if let Ok(mut tz_guard) = self.timezone.write() {
            *tz_guard = timezone;
        }
        if let Ok(mut ds_guard) = self.day_start.write() {
            *ds_guard = day_start;
        }
    }
}

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }

    fn timezone(&self) -> Tz {
        self.timezone.read().map(|g| *g).unwrap_or(chrono_tz::UTC)
    }

    fn day_start_time(&self) -> NaiveTime {
        self.day_start
            .read()
            .map(|g| *g)
            .unwrap_or_else(|_| NaiveTime::from_hms_opt(4, 0, 0).expect("valid 04:00"))
    }
}

impl ClockConfigSink for SystemClock {
    fn update_config(&self, timezone: Tz, day_start: NaiveTime) {
        SystemClock::update_config(self, timezone, day_start);
    }
}
