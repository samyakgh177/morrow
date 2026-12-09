# M9 — Import, History, Journal & Backups

**Status:** Completed (All 4 Phases Implemented & Verified)  
**Prerequisite Milestones:** M1–M8 Completed  
**Next Milestone:** M10 — Polish & macOS Release Preparation

> **Delivery Principle:** M9 delivers data safety (online SQLite backup & integrity-verified restore), structured learning-plan portability (CSV & JSON import/export), personal daily reflection (`Journal`), and the read-only cross-entity operational archive (`History`) across four cleanly separated implementation phases.

---

## 1. Milestone Objective

Provide users with dependable local data protection, portable structured learning plans, a focused daily reflection workspace, and a complete read-only operational audit archive—while preserving Morrow's local-first SQLite architecture, historical snapshots, and strict domain boundaries.

---

## 2. Product Scope

1. **M9.1 — Backup and Restore:**
   - Manual SQLite online backup creation, listing, metadata inspection, and integrity verification (`PRAGMA integrity_check`).
   - Safe in-place restore from a selected backup with validation, automatic `pre-restore` safety backup, active-timer warning, WAL-compatible replacement, post-restore migration & integrity check, and full frontend cache invalidation.
   - Automatic backups: `pre-migration`, `pre-import`, `pre-restore`, and once-per-logical-day `scheduled` (`auto-*`) check on app launch respecting `auto_backup_enabled`.
   - Category-scoped retention pruning respecting `backup_retention_count` for `auto-*` while never auto-deleting `manual-*` backups.
   - Backup & Restore management UI in `SettingsPage`.
2. **M9.2 — Plan Import and Export:**
   - Versioned JSON (`schemaVersion: 1`) and flat row-per-task CSV (with JSON-array `resources` cells) plan import and export.
   - Shared authoritative Rust validation for both preview and commit, reporting line-numbered CSV errors and actionable JSON validation errors.
   - Duplicate-title conflict detection (normalized, case-insensitive) with explicit user resolution (**Create new copy with editable title** or **Cancel/Skip**).
   - Transactional import defaulting to `draft` status, preceded by an automatic verified `pre-import` backup.
   - Import/Export workflow integrated into the Plans area.
3. **M9.3 — Journal:**
   - Daily reflection CRUD backed by `daily_reviews` (`review_date` local `YYYY-MM-DD`, `went_well`, `to_improve`, `notes`, optimistic concurrency `version`, soft deletion).
   - Linking, creating, and unlinking Markdown `notes` to/from a `daily_review` (`0012_journal_note_links.sql`), preserving notes if a review is deleted.
   - Dedicated `JournalPage` replacing the `"journal"` placeholder, defaulting to `logicalToday` with date navigation, date picker, recent entries list, reflection prompts, and Markdown editor/preview.
4. **M9.4 — History:**
   - Read-only chronological operational archive aggregating tasks/task events, recurring occurrences (including missed/skipped), habit logs, plan enrollments & day sessions (preserving snapshots), calendar events, time logs, daily reviews, and `activity_events`.
   - Stable event identities and explicit deduplication so a single logical event is never shown twice.
   - Bounded date-range queries, domain/entity and status filters, pagination, and navigation to source entities/pages/drawers.
   - Dedicated `HistoryPage` replacing the `"history"` placeholder.

---

## 3. Explicit Exclusions

Do **not** implement in M9:
1. Cloud synchronization, multi-device sync, or merge (`sync_outbox` remains unused).
2. Arbitrary third-party imports (Todoist, Notion, ICS, etc.).
3. Full-workspace JSON overwrite/import.
4. Full-workspace portable JSON export (full-state recovery is handled by SQLite backup/restore).
5. Merge or update-in-place plan import.
6. Custom per-project weighting UI or weight column for `project_based` goal progress.
7. Background OS-level backup daemon or `launchd` scheduler.
8. A generalized multi-entity import/export framework.

---

## 4. Existing Implementation Findings

- **Database & Backup (`src-tauri/src/infrastructure/db.rs`, `backup.rs`):**
  - `Database` owns a single WAL-configured `Mutex<Connection>`.
  - `Database::create_online_backup(dest_path)` already runs `rusqlite::backup::Backup` + `PRAGMA integrity_check`.
  - `app_settings` (`0001_core_settings.sql`) already has `auto_backup_enabled` (default `1`) and `backup_retention_count` (default `10`).
  - **Missing:** `pre-migration` backup hook in `Database::open_with_timezone_detector`, `BackupService`, `restore_from_backup`, scheduled launch check, retention pruning, and Settings backup UI.
- **Plans (`src-tauri/src/domain/plan.rs`, `application/plan_service.rs`, `src/features/plans/`):**
  - Full curriculum, enrollment, session, and snapshot model exists (`plans`, `plan_days`, `plan_tasks`, `plan_task_resources`, `plan_enrollments`, `plan_day_sessions`, `plan_execution_resources`).
  - **Missing:** CSV/JSON import/export domain parser/validator, `PlanImportService`, Tauri commands, and Plans import/export UI.
- **Journal (`0006_reviews_audit_sync.sql`, `0005_habits_calendar_inbox.sql`, `src/features/notes/`):**
  - `daily_reviews` table exists (`id`, `review_date` unique active index, `went_well`, `to_improve`, `notes`, timestamps, `version`).
  - `notes` table already supports Markdown rendering (`react-markdown`) and links to `area_id`, `project_id`, `goal_id`, `inbox_item_id`, but lacks `daily_review_id`.
  - `ActivityEntityType` lacks `DailyReview`.
- **History (`0006_reviews_audit_sync.sql`, `0007_immutable_task_events.sql`, `0008_...sql`):**
  - `activity_events` and `task_events` are immutable and indexed (`idx_activity_events_occurred`, `idx_activity_events_entity_time`).
  - `NAV_ITEMS` (`src/app/navigation/nav-items.ts`) already defines `"history"` and `"journal"` routes rendered as `ModulePlaceholder` in `src/App.tsx`.
- **Dependencies (`Cargo.toml`, `package.json`, `capabilities/default.json`):**
  - Neither `csv` (Rust) / `papaparse` (frontend) nor `tauri-plugin-dialog` / `tauri-plugin-fs` is installed yet. Any new dependency requires explicit user approval per `AGENTS.md` §9.

---

## 5. Product Decisions

- **D-029 — Versioned Plan JSON Format:** Use `{ schemaVersion: 1, exportedAt, plan: { title, description, days: [{ dayNumber, title, description, phaseTitle, phaseOrder, tasks: [{ title, description, priority, estimatedMinutes, notes, resources: [{ resourceType, title, url, notes }] }] }] } }`. Reject unsupported `schemaVersion` values with actionable errors.
- **D-030 — Flat CSV Plan Format with JSON Resources:** Row-per-task CSV with columns `plan_title`, `plan_description`, `day_number`, `phase_title`, `phase_order`, `day_title`, `day_description`, `task_title`, `task_description`, `priority`, `estimated_minutes`, `task_notes`, `resources`. The `resources` cell must be a JSON array (empty day rows have blank `task_title` so empty days round-trip). Do not invent pipe/semicolon encodings.
- **D-031 — Draft-Only Safe Imports & Duplicate Handling:** Imported plans always start as `draft`. Potential duplicates are detected by normalized, case-insensitive `title`. Never silently overwrite existing plans; user chooses **Create new copy (with editable title)** or **Cancel/Skip**. All imports execute transactionally after an automatic verified `pre-import` backup.
- **D-032 — Equal-Weight `project_based` Goal Progress:** Retain the M7 formula (`completed_linked_projects / eligible_linked_projects * 100`, excluding archived and soft-deleted projects; `0%` when empty). No per-project weights or weight UI.
- **D-033 — Once-Per-Logical-Day Scheduled Backups & Retention:** On app launch, if `auto_backup_enabled` is `true` and no `auto-*` backup exists for `logicalToday`, create one in `app_data_dir/backups/`. No OS background daemon. Category prefixes: `manual-*`, `auto-*`, `pre-migration-*`, `pre-import-*`, `pre-restore-*`. Retention: `manual-*` never auto-deleted; `auto-*` pruned to `backup_retention_count`; `pre-migration-*` and `pre-import-*` each retain a bounded count (e.g. 5); `pre-restore-*` retains a bounded count (e.g. 5) and always protects the newest safety backup.
- **D-034 — Restore Safety & In-Place WAL Replacement:** Validate candidate backup (`PRAGMA integrity_check == 'ok'`, core tables present, schema version `<=` supported app migrations), create verified `pre-restore` backup, warn if an active timer or in-progress work exists, replace the live DB in-place via `rusqlite::backup::Backup` while holding `Database`'s `Mutex<Connection>`, reconfigure pragmas, run migrations if older supported version, verify post-restore integrity, and emit `data-changed` across all domains.
- **D-035 — History vs. Journal Boundaries & Deferred Full-Workspace Export:** **History** answers *"What happened in Morrow?"* (read-only operational archive); **Journal** answers *"What did I think, reflect on, and write about?"* (`daily_reviews` + linked Markdown notes). Full-workspace JSON export/import is deferred; SQLite backup/restore handles workspace recovery.

---

## 6. Architecture

- **Rust Backend (`src-tauri/src/`):**
  - `domain/backup.rs` — Backup category, metadata, validation, and retention pruning pure rules.
  - `domain/plan_import.rs` — CSV/JSON parsing, `schemaVersion: 1` validation, line-numbered error formatting, and normalized curriculum representation.
  - `domain/journal.rs` — `DailyReview` entity and input validation (`went_well`, `to_improve`, `notes`, `review_date`).
  - `domain/history.rs` — Read-only `HistoryFilter`, `HistoryItem`, `HistoryPageResult`, and deterministic deduplication rules.
  - `application/backup_service.rs`, `application/plan_import_service.rs`, `application/journal_service.rs`, `application/history_service.rs`.
  - `infrastructure/sqlite_repos/daily_review_repo.rs`, `infrastructure/sqlite_repos/history_repo.rs`, plus `infrastructure/backup.rs` extensions.
  - Thin Tauri commands in `commands/backup.rs`, `commands/plan_import.rs`, `commands/journal.rs`, `commands/history.rs`, registered in `lib.rs` / `app_state.rs` with generated `src/lib/bindings.ts`.
- **Frontend (`src/`):**
  - `src/features/settings/` — Backup & Restore panel inside `SettingsPage.tsx`.
  - `src/features/plans/` — `PlanImportModal.tsx` and export actions in `PlansPage.tsx`.
  - `src/features/journal/` — `JournalPage.tsx` + `journal-queries.ts`.
  - `src/features/history/` — `HistoryPage.tsx` + `history-queries.ts`.
  - `src/lib/query-keys.ts` — Query keys for `backups`, `journal`, `history`, plus full-domain invalidation on restore.

---

## 7. Database & Migration Changes

**Migration `0012_journal_note_links.sql`:**
```sql
ALTER TABLE notes
    ADD COLUMN daily_review_id TEXT REFERENCES daily_reviews(id) ON DELETE SET NULL;

CREATE INDEX idx_notes_daily_review
    ON notes(daily_review_id)
    WHERE deleted_at IS NULL AND daily_review_id IS NOT NULL;
```
- **No backup metadata table** is needed: backup files live in `app_data_dir/backups/` with deterministic category-prefixed filenames and filesystem metadata (`size_bytes`, `created_at`, `category`).
- **History indexes:** Existing indexes `idx_activity_events_occurred`, `idx_activity_events_entity_time`, `idx_task_executions_scheduled`, `idx_habit_logs_habit_date`, `idx_calendar_events_date`, and `idx_task_time_logs_task` support bounded date-range queries.

---

## 8. Phase-by-Phase Implementation Plan

### Phase 1 — M9.1: Backup & Restore + Pre-Migration Safety + Settings UI
- Add `pre-migration` backup in `Database::open_with_timezone_detector` before `run_migrations` when an existing DB has pending migrations.
- Implement `BackupService` (create manual backup, list backups, verify backup, restore backup, scheduled launch check, category retention pruning).
- Implement `BackupSection` in `SettingsPage.tsx` (create manual backup, list backups with category/date/size, restore confirmation with active-timer warning, error/success states).

### Phase 2 — M9.2: Plan Import & Export
- Implement `domain/plan_import.rs` (JSON `schemaVersion: 1` + flat CSV parser/serializer with JSON `resources` column and line-numbered error reporting).
- Implement `PlanImportService` (`preview_plan_import`, `import_plan` with `pre-import` backup + single transaction + `draft` default, `export_plan_json`, `export_plan_csv`).
- Add Import/Export workflow to `PlansPage.tsx`.

### Phase 3 — M9.3: Journal (`0012_journal_note_links.sql` + JournalPage)
- Author and register migration `0012_journal_note_links.sql`.
- Implement `daily_review_repo`, `JournalService`, `ActivityEntityType::DailyReview`, and thin commands.
- Implement `JournalPage.tsx` (logical day default, date navigation/picker, recent reviews list, reflection prompts, linked Markdown notes create/link/unlink/preview) and wire `"journal"` in `App.tsx`.

### Phase 4 — M9.4: History + Full Verification
- Implement `history_repo` and `HistoryService` (bounded date-range aggregation with stable IDs and deduplication).
- Implement `HistoryPage.tsx` (chronological timeline, date range / domain / status filters, pagination, source navigation) and wire `"history"` in `App.tsx`.
- Run full Rust (`cargo fmt --check`, `cargo test`, `cargo clippy --all-targets -- -D warnings`) and frontend (`pnpm test`, `pnpm build`) verification.

---

## 9. Commands & Frontend Responsibilities

- **Backup commands:** `list_backups`, `create_manual_backup`, `verify_backup`, `restore_backup`, `run_scheduled_backup_if_due`.
- **Plan Import/Export commands:** `preview_plan_import`, `import_plan`, `export_plan_json`, `export_plan_csv`.
- **Journal commands:** `get_daily_review(date)`, `upsert_daily_review(input)`, `list_daily_reviews(limit, offset)`, `delete_daily_review(id, expected_version)`, `list_review_notes(review_id)`, `link_note_to_review(note_id, review_id, note_version)`, `unlink_note_from_review(note_id, note_version)`.
- **History commands:** `list_history_entries(filter)` returning paginated items with stable `(kind, entity_id, occurred_at)` keys and total/has-more metadata.
- **Frontend:** Presentation, form feedback, confirmation dialogs, and TanStack Query cache invalidation on `data-changed` only; zero SQL or validation authority.

---

## 10. Backup & Restore Safety Requirements

1. Validate candidate backup file on an isolated read-only connection before touching the live DB (`PRAGMA integrity_check == 'ok'`, required core tables present, schema version `<=` current app migration count).
2. Warn user if an active timer or in-progress work exists before restore.
3. Create a verified `pre-restore-*` backup of the live DB before replacement.
4. Hold `Database`'s `Mutex<Connection>` exclusively for the entire restore so no concurrent query or write can interleave.
5. Replace live DB using `rusqlite::backup::Backup` from the validated backup connection into the live `Connection`, reconfigure WAL/FK pragmas, run any forward migrations if restoring an older supported schema, and re-run `PRAGMA integrity_check`.
6. On any failure before replacement completes, live DB remains untouched; on failure during replacement, `pre-restore-*` backup guarantees full recoverability.
7. Emit `DataChanged` for all domains so all React Query caches (including `activeTimer`, `settings`, `tasks`, `plans`, `journal`, `history`) refresh immediately.

---

## 11. Import/Export Schemas & Behavior

- **JSON:** `schemaVersion: 1`, `exportedAt`, `plan` object (see Part 2 structure). Reject unsupported versions.
- **CSV:** Exact headers: `plan_title,plan_description,day_number,phase_title,phase_order,day_title,day_description,task_title,task_description,priority,estimated_minutes,task_notes,resources`. `resources` cell is a JSON array string (`[]` when none). Empty days export one row with blank `task_title`.
- **Validation:** Same Rust validator used for preview and import; errors include CSV 1-based line numbers or JSON paths.
- **Conflict & Commit:** Case-insensitive trimmed title match surfaces conflict; user chooses new copy (editable title) or cancel. Imported plan is `draft` and created atomically after `pre-import` backup.

---

## 12. Journal Behavior

- Keyed by logical local calendar date (`YYYY-MM-DD`, default `logicalToday`).
- `daily_reviews` upserts/updates enforce `expected_version` optimistic concurrency.
- Linked Markdown notes reuse `notes` (`daily_review_id` via `0012`); unlinking sets `daily_review_id = NULL` without deleting the note; soft-deleting a `daily_review` preserves linked notes.

---

## 13. History Behavior

- Read-only chronological operational archive (*"What happened in Morrow?"*).
- Bounded date range (`date_from`..`date_to`) + domain filter + status filter + `limit`/`offset` pagination.
- Deduplication: domain execution rows (completed/cancelled/missed/skipped tasks, habit logs, time logs, closed plan sessions, calendar events, daily reviews) represent their own execution events, while `activity_events` supplies lifecycle/conversion/edit events not already represented as a separate execution row—keyed by stable `(source_table, source_id, event_kind)`.

---

## 14. Testing Strategy

- **Rust (`cargo test`):**
  - Pre-migration backup creation on upgrade; scheduled once-per-day backup & category retention pruning; restore validation rejecting corrupt/non-SQLite/newer-version files; restore failure recovery leaving live DB intact; end-to-end restore replacing state and upgrading older supported backup.
  - CSV & JSON round-trip with phases, empty days, and multiple resources; line-numbered CSV error reporting; JSON `schemaVersion` rejection; duplicate-title handling; rollback on mid-import error; `pre-import` backup verification.
  - `0012` migration & rollback; `daily_reviews` logical-date uniqueness & `version` concurrency; note link/unlink and review soft-delete preserving notes.
  - History bounded-date filtering, deduplication, and snapshot preservation.
- **Frontend (`pnpm test`):**
  - `SettingsPage` Backup & Restore UI (create, restore confirmation, active-timer warning, error recovery).
  - `PlansPage` Import/Export modal (preview, validation errors, duplicate-title rename/cancel).
  - `JournalPage` (date navigation, saving prompts, creating/linking/unlinking Markdown notes).
  - `HistoryPage` (filters, pagination, empty/error states, navigation to source views).

---

## 15. Acceptance Criteria

- Users can create manual backups, trigger scheduled daily backups, and safely restore a validated backup without losing data on failure.
- Users can export any plan to CSV or JSON, preview and validate imports with line-numbered errors, resolve duplicate titles without overwriting, and import into `draft`.
- Users can write daily reflections per logical day and attach/detach Markdown notes in `Journal`.
- Users can audit past operational activity in `History` with date/domain/status filters, pagination, and source navigation without duplicate events.

---

## 16. Risks & Mitigations

- **WAL restore corruption:** Mitigated by `rusqlite::backup::Backup` under `Database` mutex + `pre-restore` backup + integrity checks before and after.
- **CSV parsing drift:** Mitigated by keeping authoritative parsing and validation in Rust for both preview and commit.
- **History query slowness or duplicate rows:** Mitigated by mandatory bounded date ranges, indexed queries, and explicit stable-key deduplication.

---

## 17. Dependencies

- **Internal:** Builds on M1 (`Database`, `backup.rs`), M2 (`TaskService`, `NoteService`), M3 (`TimerService`), M4 (`RecurrenceService`), M5 (`CalendarService`), M6 (`HabitService`), M7 (`OrganizationService`), and M8 (`PlanService`).
- **External (Pending `AGENTS.md` §9 Approval before install):** `csv` crate (Rust) or `papaparse` (frontend) for CSV parsing, and `tauri-plugin-dialog` (if native file open/save dialogs are chosen over standard file inputs/downloads).

---

## 18. Definition of Done

- All 4 phases (M9.1–M9.4) implemented with migration `0012_journal_note_links.sql`.
- All Rust (`cargo test`, `cargo clippy --all-targets -- -D warnings`, `rustfmt --check`) and frontend (`pnpm test`, `pnpm build`) checks pass.
- `docs/` remains synchronized with implemented behavior.
