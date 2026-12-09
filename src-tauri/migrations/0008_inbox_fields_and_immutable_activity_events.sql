ALTER TABLE inbox_items
    ADD COLUMN scheduled_date TEXT;

ALTER TABLE inbox_items
    ADD COLUMN priority TEXT
        CHECK (priority IS NULL OR priority IN ('low', 'medium', 'high', 'urgent'));

CREATE TRIGGER trg_activity_events_no_update
BEFORE UPDATE ON activity_events
BEGIN
    SELECT RAISE(ABORT, 'activity_events records are immutable and cannot be updated');
END;

CREATE TRIGGER trg_activity_events_no_delete
BEFORE DELETE ON activity_events
BEGIN
    SELECT RAISE(ABORT, 'activity_events records are immutable and cannot be deleted');
END;
