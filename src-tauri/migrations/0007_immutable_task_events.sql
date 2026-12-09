CREATE TRIGGER trg_task_events_no_update
BEFORE UPDATE ON task_events
BEGIN
    SELECT RAISE(ABORT, 'task_events records are immutable and cannot be updated');
END;

CREATE TRIGGER trg_task_events_no_delete
BEFORE DELETE ON task_events
BEGIN
    SELECT RAISE(ABORT, 'task_events records are immutable and cannot be deleted');
END;
