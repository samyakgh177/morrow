CREATE TABLE plans (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    area_id TEXT REFERENCES areas(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'ready', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE INDEX idx_plans_status
    ON plans(status)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_plans_project
    ON plans(project_id)
    WHERE deleted_at IS NULL;

CREATE TABLE plan_days (
    id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL REFERENCES plans(id) ON DELETE RESTRICT,
    day_number INTEGER NOT NULL CHECK (day_number >= 1),
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    phase_title TEXT,
    phase_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    UNIQUE (id, plan_id)
);

CREATE UNIQUE INDEX ux_plan_days_plan_day_number
    ON plan_days(plan_id, day_number)
    WHERE deleted_at IS NULL;

CREATE TABLE plan_tasks (
    id TEXT PRIMARY KEY,
    plan_day_id TEXT NOT NULL REFERENCES plan_days(id) ON DELETE RESTRICT,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    priority TEXT NOT NULL DEFAULT 'medium'
        CHECK (priority IN ('low', 'medium', 'high', 'urgent')),
    planned_start TEXT,
    planned_end TEXT,
    estimated_minutes INTEGER CHECK (estimated_minutes IS NULL OR estimated_minutes > 0),
    notes TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE INDEX idx_plan_tasks_day_sort
    ON plan_tasks(plan_day_id, sort_order)
    WHERE deleted_at IS NULL;

CREATE TABLE plan_task_resources (
    id TEXT PRIMARY KEY,
    plan_task_id TEXT NOT NULL REFERENCES plan_tasks(id) ON DELETE RESTRICT,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    url TEXT NOT NULL CHECK (length(trim(url)) > 0),
    resource_type TEXT NOT NULL DEFAULT 'link'
        CHECK (resource_type IN ('link', 'video', 'article', 'doc', 'book', 'exercise', 'other')),
    notes TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)
);

CREATE INDEX idx_plan_task_resources_task_sort
    ON plan_task_resources(plan_task_id, sort_order)
    WHERE deleted_at IS NULL;

CREATE TABLE plan_enrollments (
    id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL REFERENCES plans(id) ON DELETE RESTRICT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'paused', 'completed', 'abandoned')),
    current_day_number INTEGER NOT NULL DEFAULT 1 CHECK (current_day_number >= 1),
    started_at TEXT NOT NULL,
    paused_at TEXT,
    completed_at TEXT,
    abandoned_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    UNIQUE (id, plan_id)
);

CREATE UNIQUE INDEX ux_plan_enrollments_one_live_per_plan
    ON plan_enrollments(plan_id)
    WHERE status IN ('active', 'paused') AND deleted_at IS NULL;

CREATE TABLE plan_day_sessions (
    id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    enrollment_id TEXT NOT NULL,
    plan_day_id TEXT NOT NULL,
    day_number INTEGER NOT NULL CHECK (day_number >= 1),
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'closed')),
    opened_date TEXT NOT NULL,
    closed_at TEXT,
    notes TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    FOREIGN KEY (enrollment_id, plan_id) REFERENCES plan_enrollments(id, plan_id) ON DELETE RESTRICT,
    FOREIGN KEY (plan_day_id, plan_id) REFERENCES plan_days(id, plan_id) ON DELETE RESTRICT
);

CREATE UNIQUE INDEX ux_plan_day_sessions_one_active_per_enrollment
    ON plan_day_sessions(enrollment_id)
    WHERE status = 'active' AND deleted_at IS NULL;

CREATE INDEX idx_plan_day_sessions_enrollment
    ON plan_day_sessions(enrollment_id, day_number)
    WHERE deleted_at IS NULL;
