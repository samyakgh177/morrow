CREATE TABLE habits (
    id TEXT PRIMARY KEY,
    area_id TEXT REFERENCES areas(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT,
    tracking_type TEXT NOT NULL DEFAULT 'boolean'
        CHECK (tracking_type IN ('boolean', 'numeric', 'duration')),
    frequency TEXT NOT NULL
        CHECK (frequency IN ('daily', 'weekly', 'monthly', 'custom')),
    target_count INTEGER CHECK (target_count IS NULL OR target_count >= 1),
    target_value REAL CHECK (target_value IS NULL OR target_value > 0),
    min_threshold REAL CHECK (min_threshold IS NULL OR min_threshold > 0),
    unit TEXT,
    weekdays_json TEXT,
    rest_days_json TEXT,
    interval_value INTEGER NOT NULL DEFAULT 1 CHECK (interval_value >= 1),
    start_date TEXT NOT NULL,
    end_date TEXT,
    reminder_time TEXT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'paused', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (end_date IS NULL OR end_date >= start_date),
    CHECK (min_threshold IS NULL OR target_value IS NULL OR min_threshold <= target_value)
);

CREATE INDEX idx_habits_status
    ON habits(status)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_habits_project
    ON habits(project_id)
    WHERE deleted_at IS NULL;

CREATE TABLE habit_logs (
    id TEXT PRIMARY KEY,
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE RESTRICT,
    log_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'completed'
        CHECK (status IN ('completed', 'skipped', 'rest')),
    numeric_value REAL CHECK (numeric_value IS NULL OR numeric_value >= 0),
    duration_seconds INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0),
    note TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE UNIQUE INDEX ux_habit_logs_single_skip_or_rest
    ON habit_logs(habit_id, log_date)
    WHERE status IN ('skipped', 'rest') AND deleted_at IS NULL;

CREATE INDEX idx_habit_logs_habit_date
    ON habit_logs(habit_id, log_date)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_habit_logs_date
    ON habit_logs(log_date)
    WHERE deleted_at IS NULL;

CREATE TABLE calendar_events (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    all_day INTEGER NOT NULL DEFAULT 0 CHECK (all_day IN (0, 1)),
    start_at TEXT,
    end_at TEXT,
    start_date TEXT,
    end_date TEXT,
    location TEXT,
    color TEXT,
    reminder_minutes INTEGER CHECK (reminder_minutes IS NULL OR reminder_minutes >= 0),
    area_id TEXT REFERENCES areas(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (
        (all_day = 0 AND start_at IS NOT NULL AND end_at IS NOT NULL AND end_at >= start_at AND start_date IS NULL AND end_date IS NULL)
        OR
        (all_day = 1 AND start_date IS NOT NULL AND end_date IS NOT NULL AND end_date >= start_date AND start_at IS NULL AND end_at IS NULL)
    )
);

CREATE INDEX idx_calendar_events_timed
    ON calendar_events(start_at, end_at)
    WHERE all_day = 0 AND deleted_at IS NULL;

CREATE INDEX idx_calendar_events_all_day
    ON calendar_events(start_date, end_date)
    WHERE all_day = 1 AND deleted_at IS NULL;

CREATE TABLE inbox_items (
    id TEXT PRIMARY KEY,
    item_type TEXT NOT NULL CHECK (item_type IN ('task', 'idea', 'note', 'reminder')),
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    body TEXT,
    status TEXT NOT NULL DEFAULT 'inbox'
        CHECK (status IN ('inbox', 'processed', 'archived')),
    converted_entity_type TEXT
        CHECK (converted_entity_type IS NULL OR converted_entity_type IN ('task', 'project', 'goal', 'note', 'calendar_event')),
    converted_entity_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (
        (converted_entity_type IS NULL AND converted_entity_id IS NULL)
        OR (converted_entity_type IS NOT NULL AND converted_entity_id IS NOT NULL)
    )
);

CREATE INDEX idx_inbox_items_status_created
    ON inbox_items(status, created_at)
    WHERE deleted_at IS NULL;

CREATE TABLE notes (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    body TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'archived')),
    is_pinned INTEGER NOT NULL DEFAULT 0 CHECK (is_pinned IN (0, 1)),
    area_id TEXT REFERENCES areas(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    inbox_item_id TEXT REFERENCES inbox_items(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE INDEX idx_notes_status_pinned
    ON notes(status, is_pinned, updated_at)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_notes_area
    ON notes(area_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_notes_project
    ON notes(project_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_notes_goal
    ON notes(goal_id)
    WHERE deleted_at IS NULL;
