-- Add persisted historical catch-up cursor to recurrence_rules.
ALTER TABLE recurrence_rules
    ADD COLUMN catchup_cursor_date TEXT;
