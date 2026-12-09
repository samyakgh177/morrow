CREATE TABLE recurring_tasks (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    priority TEXT NOT NULL DEFAULT 'medium'
        CHECK (priority IN ('low', 'medium', 'high', 'urgent')),
    planned_start TEXT,
    planned_end TEXT,
    estimated_minutes INTEGER CHECK (estimated_minutes IS NULL OR estimated_minutes > 0),
    notes TEXT,
    area_id TEXT REFERENCES areas(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'paused', 'ended')),
    missed_policy TEXT NOT NULL DEFAULT 'keep_as_missed'
        CHECK (missed_policy IN ('keep_as_missed', 'skip', 'ask')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE INDEX idx_recurring_tasks_status
    ON recurring_tasks(status)
    WHERE deleted_at IS NULL;

CREATE TABLE recurrence_rules (
    id TEXT PRIMARY KEY,
    recurring_task_id TEXT NOT NULL UNIQUE
        REFERENCES recurring_tasks(id) ON DELETE CASCADE,
    frequency TEXT NOT NULL
        CHECK (frequency IN ('daily', 'weekly', 'monthly', 'yearly', 'interval')),
    interval_value INTEGER NOT NULL DEFAULT 1 CHECK (interval_value >= 1),
    weekdays_json TEXT,
    month_day INTEGER CHECK (month_day IS NULL OR (month_day BETWEEN 1 AND 31)),
    month_last_day INTEGER NOT NULL DEFAULT 0 CHECK (month_last_day IN (0, 1)),
    timezone TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT,
    max_occurrences INTEGER CHECK (max_occurrences IS NULL OR max_occurrences >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (NOT (month_day IS NOT NULL AND month_last_day = 1)),
    CHECK (end_date IS NULL OR end_date >= start_date)
);

CREATE TABLE task_executions (
    id TEXT PRIMARY KEY,
    source TEXT NOT NULL CHECK (source IN ('manual', 'plan', 'recurring')),
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    status TEXT NOT NULL DEFAULT 'todo'
        CHECK (status IN ('todo', 'in_progress', 'done', 'cancelled', 'missed', 'skipped')),
    priority TEXT NOT NULL DEFAULT 'medium'
        CHECK (priority IN ('low', 'medium', 'high', 'urgent')),
    scheduled_date TEXT,
    original_date TEXT,
    planned_start TEXT,
    planned_end TEXT,
    estimated_minutes INTEGER CHECK (estimated_minutes IS NULL OR estimated_minutes > 0),
    notes TEXT,
    rollover_policy TEXT NOT NULL DEFAULT 'carry_forward'
        CHECK (rollover_policy IN ('carry_forward', 'ask', 'never')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT,
    cancelled_at TEXT,
    recurring_task_id TEXT REFERENCES recurring_tasks(id) ON DELETE RESTRICT,
    plan_task_id TEXT REFERENCES plan_tasks(id) ON DELETE RESTRICT,
    plan_day_session_id TEXT REFERENCES plan_day_sessions(id) ON DELETE RESTRICT,
    area_id TEXT REFERENCES areas(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    snapshot_plan_name TEXT,
    snapshot_day_number INTEGER,
    snapshot_phase_title TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (
        (source = 'manual' AND recurring_task_id IS NULL AND plan_task_id IS NULL AND plan_day_session_id IS NULL)
        OR (source = 'plan' AND plan_task_id IS NOT NULL AND plan_day_session_id IS NOT NULL AND recurring_task_id IS NULL)
        OR (source = 'recurring' AND recurring_task_id IS NOT NULL AND original_date IS NOT NULL AND plan_task_id IS NULL AND plan_day_session_id IS NULL)
    ),
    CHECK (source = 'recurring' OR status NOT IN ('missed', 'skipped')),
    CHECK (source != 'recurring' OR rollover_policy = 'never')
);

CREATE UNIQUE INDEX ux_task_executions_recurring_origin
    ON task_executions(recurring_task_id, original_date)
    WHERE source = 'recurring' AND recurring_task_id IS NOT NULL;

CREATE UNIQUE INDEX ux_task_executions_plan_session_task
    ON task_executions(plan_day_session_id, plan_task_id)
    WHERE source = 'plan' AND plan_day_session_id IS NOT NULL;

CREATE INDEX idx_task_executions_date_sort
    ON task_executions(scheduled_date, sort_order)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_task_executions_status_date
    ON task_executions(status, scheduled_date)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_task_executions_plan_session
    ON task_executions(plan_day_session_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_task_executions_recurring
    ON task_executions(recurring_task_id, original_date)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_task_executions_project
    ON task_executions(project_id)
    WHERE deleted_at IS NULL;

CREATE TABLE task_time_logs (
    id TEXT PRIMARY KEY,
    task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT,
    entry_type TEXT NOT NULL CHECK (entry_type IN ('timer', 'manual')),
    start_at TEXT NOT NULL,
    end_at TEXT,
    duration_seconds INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0),
    note TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CHECK (end_at IS NULL OR end_at >= start_at),
    CHECK (entry_type = 'timer' OR (end_at IS NOT NULL AND end_at > start_at AND duration_seconds > 0))
);

CREATE UNIQUE INDEX ux_task_time_logs_single_active_timer
    ON task_time_logs((1))
    WHERE end_at IS NULL AND deleted_at IS NULL;

CREATE INDEX idx_task_time_logs_task
    ON task_time_logs(task_execution_id, start_at)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_task_time_logs_range
    ON task_time_logs(start_at, end_at)
    WHERE deleted_at IS NULL;

CREATE TABLE task_events (
    id TEXT PRIMARY KEY,
    task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT,
    event_type TEXT NOT NULL CHECK (
        event_type IN (
            'created', 'updated', 'status_changed', 'rescheduled',
            'carried_over', 'carry_dismissed', 'missed', 'skipped',
            'timer_started', 'timer_stopped', 'manual_time_logged',
            'linked_to_project', 'linked_to_goal', 'deleted', 'restored'
        )
    ),
    old_value TEXT,
    new_value TEXT,
    occurred_at TEXT NOT NULL,
    device_id TEXT NOT NULL
);

CREATE INDEX idx_task_events_task_time
    ON task_events(task_execution_id, occurred_at);
