CREATE TABLE daily_reviews (
    id TEXT PRIMARY KEY,
    review_date TEXT NOT NULL,
    went_well TEXT,
    to_improve TEXT,
    notes TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE UNIQUE INDEX ux_daily_reviews_date
    ON daily_reviews(review_date)
    WHERE deleted_at IS NULL;

CREATE TABLE activity_events (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    old_value TEXT,
    new_value TEXT,
    occurred_at TEXT NOT NULL,
    device_id TEXT NOT NULL
);

CREATE INDEX idx_activity_events_entity_time
    ON activity_events(entity_type, entity_id, occurred_at);

CREATE INDEX idx_activity_events_occurred
    ON activity_events(occurred_at);

CREATE TABLE sync_outbox (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL CHECK (operation IN ('insert', 'update', 'delete')),
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    synced_at TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT
);

CREATE TABLE sync_metadata (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
