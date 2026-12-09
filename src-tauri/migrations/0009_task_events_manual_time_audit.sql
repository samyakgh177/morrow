-- Rebuild task_events to allow manual_time_updated and manual_time_deleted
-- while preserving existing rows, original rowid ordering, indexes, foreign keys,
-- and 0007 immutability triggers.

DROP TRIGGER IF EXISTS trg_task_events_no_update;
DROP TRIGGER IF EXISTS trg_task_events_no_delete;

CREATE TABLE task_events_new (
    id TEXT PRIMARY KEY,
    task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'created',
        'updated',
        'status_changed',
        'rescheduled',
        'carried_over',
        'carry_dismissed',
        'missed',
        'skipped',
        'timer_started',
        'timer_stopped',
        'manual_time_logged',
        'manual_time_updated',
        'manual_time_deleted',
        'linked_to_project',
        'linked_to_goal',
        'deleted',
        'restored'
    )),
    old_value TEXT,
    new_value TEXT,
    occurred_at TEXT NOT NULL,
    device_id TEXT NOT NULL
);

INSERT INTO task_events_new (
    rowid,
    id,
    task_execution_id,
    event_type,
    old_value,
    new_value,
    occurred_at,
    device_id
)
SELECT
    rowid,
    id,
    task_execution_id,
    event_type,
    old_value,
    new_value,
    occurred_at,
    device_id
FROM task_events
ORDER BY rowid ASC;

DROP TABLE task_events;

ALTER TABLE task_events_new RENAME TO task_events;

CREATE INDEX idx_task_events_task_time ON task_events(task_execution_id, occurred_at);

CREATE TRIGGER trg_task_events_no_update
BEFORE UPDATE ON task_events
BEGIN
    SELECT RAISE(ABORT, 'task_events is immutable and cannot be updated');
END;

CREATE TRIGGER trg_task_events_no_delete
BEFORE DELETE ON task_events
BEGIN
    SELECT RAISE(ABORT, 'task_events is immutable and cannot be deleted');
END;
