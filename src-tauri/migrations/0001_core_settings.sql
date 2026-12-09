CREATE TABLE app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    device_id TEXT NOT NULL,
    theme TEXT NOT NULL DEFAULT 'system'
        CHECK (theme IN ('dark', 'light', 'system')),
    time_format TEXT NOT NULL DEFAULT '24h'
        CHECK (time_format IN ('12h', '24h')),
    week_starts_on TEXT NOT NULL DEFAULT 'monday'
        CHECK (week_starts_on IN ('monday', 'sunday', 'saturday')),
    timezone TEXT NOT NULL DEFAULT 'UTC',
    day_start_time TEXT NOT NULL DEFAULT '04:00',
    default_priority TEXT NOT NULL DEFAULT 'medium'
        CHECK (default_priority IN ('low', 'medium', 'high', 'urgent')),
    default_rollover_policy TEXT NOT NULL DEFAULT 'carry_forward'
        CHECK (default_rollover_policy IN ('carry_forward', 'ask', 'never')),
    auto_rollover_enabled INTEGER NOT NULL DEFAULT 1
        CHECK (auto_rollover_enabled IN (0, 1)),
    ask_before_carry_forward INTEGER NOT NULL DEFAULT 0
        CHECK (ask_before_carry_forward IN (0, 1)),
    show_completed_tasks INTEGER NOT NULL DEFAULT 1
        CHECK (show_completed_tasks IN (0, 1)),
    show_cancelled_tasks INTEGER NOT NULL DEFAULT 0
        CHECK (show_cancelled_tasks IN (0, 1)),
    show_missed_in_history INTEGER NOT NULL DEFAULT 1
        CHECK (show_missed_in_history IN (0, 1)),
    today_layout TEXT NOT NULL DEFAULT 'timeline'
        CHECK (today_layout IN ('timeline', 'grouped_by_plan')),
    default_missed_policy TEXT NOT NULL DEFAULT 'keep_as_missed'
        CHECK (default_missed_policy IN ('keep_as_missed', 'skip', 'ask')),
    recurrence_horizon_days INTEGER NOT NULL DEFAULT 30
        CHECK (recurrence_horizon_days BETWEEN 7 AND 365),
    default_calendar_view TEXT NOT NULL DEFAULT 'week'
        CHECK (default_calendar_view IN ('day', 'week', 'month')),
    default_event_duration_minutes INTEGER NOT NULL DEFAULT 60
        CHECK (default_event_duration_minutes > 0),
    auto_backup_enabled INTEGER NOT NULL DEFAULT 1
        CHECK (auto_backup_enabled IN (0, 1)),
    backup_retention_count INTEGER NOT NULL DEFAULT 10
        CHECK (backup_retention_count >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
        CHECK (version >= 1)
);

INSERT INTO app_settings (
    id,
    device_id,
    created_at,
    updated_at
) VALUES (
    1,
    '__PENDING_DEVICE_ID__',
    '1970-01-01T00:00:00.000Z',
    '1970-01-01T00:00:00.000Z'
);
