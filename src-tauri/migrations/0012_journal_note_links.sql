ALTER TABLE notes
    ADD COLUMN daily_review_id TEXT REFERENCES daily_reviews(id) ON DELETE SET NULL;

CREATE INDEX idx_notes_daily_review
    ON notes(daily_review_id)
    WHERE deleted_at IS NULL AND daily_review_id IS NOT NULL;
