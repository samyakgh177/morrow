CREATE TABLE plan_execution_resources (
    id TEXT PRIMARY KEY,
    task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT,
    source_resource_id TEXT REFERENCES plan_task_resources(id) ON DELETE SET NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    url TEXT NOT NULL CHECK (length(trim(url)) > 0),
    resource_type TEXT NOT NULL DEFAULT 'link'
        CHECK (resource_type IN ('link', 'video', 'article', 'doc', 'book', 'exercise', 'other')),
    notes TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_plan_execution_resources_exec_sort
    ON plan_execution_resources(task_execution_id, sort_order);

ALTER TABLE plan_day_sessions
    ADD COLUMN session_kind TEXT NOT NULL DEFAULT 'progression'
        CHECK (session_kind IN ('progression', 'revisit'));

ALTER TABLE plan_day_sessions
    ADD COLUMN snapshot_plan_title TEXT;

ALTER TABLE plan_day_sessions
    ADD COLUMN snapshot_day_title TEXT;

ALTER TABLE plan_day_sessions
    ADD COLUMN snapshot_phase_title TEXT;

ALTER TABLE plan_day_sessions
    ADD COLUMN snapshot_phase_order INTEGER;
