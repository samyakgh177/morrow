use std::collections::HashSet;
use std::sync::Arc;

use crate::application::backup_service::BackupService;
use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::plan::{
    CreatePlanDayInput, CreatePlanInput, CreatePlanTaskInput, CreatePlanTaskResourceInput, Plan,
    PlanDay, PlanDayWithTasks, PlanFilter, PlanStatus, PlanTask, PlanTaskResource,
    PlanTaskWithResources, PlanWithCurriculum,
};
use crate::domain::plan_import::{
    ImportPlanInput, PlanImportFormat, PlanImportPreview, PortablePlan, count_plan_summary,
    normalize_plan_title, parse_and_validate_import, serialize_plan_csv, serialize_plan_json,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{activity_event_repo, plan_repo};

pub struct PlanImportService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
    backup_service: Arc<BackupService>,
}

impl PlanImportService {
    pub fn new(
        db: Arc<Database>,
        clock: Arc<dyn Clock>,
        ids: Arc<dyn IdGenerator>,
        backup_service: Arc<BackupService>,
    ) -> Self {
        Self {
            db,
            clock,
            ids,
            backup_service,
        }
    }

    /// Parses, validates, and checks duplicate titles using the authoritative Rust validator.
    pub fn preview_plan_import(
        &self,
        format: PlanImportFormat,
        content: &str,
        override_title: Option<&str>,
    ) -> AppResult<PlanImportPreview> {
        let parsed = match parse_and_validate_import(format, content, override_title) {
            Ok(plan) => plan,
            Err(errors) => {
                return Ok(PlanImportPreview {
                    is_valid: false,
                    errors,
                    plan: None,
                    duplicate_plan_id: None,
                    duplicate_plan_title: None,
                    suggested_title: None,
                    total_phases: 0,
                    total_days: 0,
                    total_tasks: 0,
                    total_resources: 0,
                });
            }
        };

        let existing_plans = self.db.read(|tx| {
            plan_repo::list_plans(
                tx,
                &PlanFilter {
                    status: None,
                    area_id: None,
                    include_deleted: Some(false),
                },
            )
        })?;

        let (duplicate_plan_id, duplicate_plan_title, suggested_title) =
            detect_duplicate_title(&parsed.title, &existing_plans);
        let (total_phases, total_days, total_tasks, total_resources) = count_plan_summary(&parsed);

        Ok(PlanImportPreview {
            is_valid: true,
            errors: Vec::new(),
            plan: Some(parsed),
            duplicate_plan_id,
            duplicate_plan_title,
            suggested_title,
            total_phases,
            total_days,
            total_tasks,
            total_resources,
        })
    }

    /// Validates, creates a verified `pre-import-*` backup, and imports the entire plan
    /// curriculum atomically inside a single SQLite transaction as `draft`.
    pub fn import_plan(&self, input: ImportPlanInput) -> AppResult<PlanWithCurriculum> {
        self.import_plan_internal(input, false)
    }

    pub fn import_plan_internal(
        &self,
        input: ImportPlanInput,
        simulate_mid_import_failure: bool,
    ) -> AppResult<PlanWithCurriculum> {
        self.import_plan_with_pre_insert_hook(input, simulate_mid_import_failure, || {})
    }

    pub fn import_plan_with_pre_insert_hook<F>(
        &self,
        input: ImportPlanInput,
        simulate_mid_import_failure: bool,
        before_write_tx: F,
    ) -> AppResult<PlanWithCurriculum>
    where
        F: FnOnce(),
    {
        let preview = self.preview_plan_import(
            input.format,
            &input.content,
            input.override_title.as_deref(),
        )?;

        if !preview.is_valid {
            let summary = preview
                .errors
                .first()
                .map(|e| format!("{}: {}", e.location, e.message))
                .unwrap_or_else(|| "Invalid plan import payload.".into());
            return Err(AppError::Validation(summary));
        }

        if preview.duplicate_plan_id.is_some() && !input.allow_duplicate_copy {
            return Err(AppError::Validation(
                "A plan with this title already exists. Choose a new title or confirm creating a copy."
                    .into(),
            ));
        }

        let portable = preview
            .plan
            .ok_or_else(|| AppError::Validation("Missing validated plan data.".into()))?;

        // Create and verify pre-import backup before mutating the database.
        self.backup_service.create_pre_import_backup()?;

        before_write_tx();

        self.insert_portable_plan(
            portable,
            input.allow_duplicate_copy,
            simulate_mid_import_failure,
        )
    }

    fn insert_portable_plan(
        &self,
        portable: PortablePlan,
        allow_duplicate_copy: bool,
        simulate_mid_import_failure: bool,
    ) -> AppResult<PlanWithCurriculum> {
        let plan_id = self.ids.next_id().to_string();
        let now_iso = self.clock.now_utc_iso();

        self.db.transaction(|tx| {
            // Re-check normalized case-insensitive duplicate-title policy inside the
            // BEGIN IMMEDIATE write transaction to prevent concurrent-import races.
            let existing_plans = plan_repo::list_plans(
                tx,
                &PlanFilter {
                    status: None,
                    area_id: None,
                    include_deleted: Some(false),
                },
            )?;
            let (dup_id, _, _) = detect_duplicate_title(&portable.title, &existing_plans);
            if dup_id.is_some() && !allow_duplicate_copy {
                return Err(AppError::Validation(
                    "A plan with this title already exists. Choose a new title or confirm creating a copy."
                        .into(),
                ));
            }

            let plan = Plan::new(
                plan_id.clone(),
                CreatePlanInput {
                    title: portable.title,
                    description: portable.description,
                    area_id: None,
                    project_id: None,
                    goal_id: None,
                    status: Some(PlanStatus::Draft),
                },
                now_iso.clone(),
            )?;
            let saved_plan = plan_repo::insert_plan(tx, &plan)?;

            let mut day_views = Vec::with_capacity(portable.days.len());
            for day_in in portable.days {
                let day_id = self.ids.next_id().to_string();
                let day = PlanDay::new(
                    day_id.clone(),
                    CreatePlanDayInput {
                        plan_id: saved_plan.id.clone(),
                        day_number: Some(day_in.day_number),
                        title: day_in.title,
                        description: day_in.description,
                        phase_title: day_in.phase_title,
                        phase_order: Some(day_in.phase_order),
                    },
                    day_in.day_number,
                    now_iso.clone(),
                )?;
                let saved_day = plan_repo::insert_plan_day(tx, &day)?;

                let mut task_views = Vec::with_capacity(day_in.tasks.len());
                for (t_idx, task_in) in day_in.tasks.into_iter().enumerate() {
                    let task_id = self.ids.next_id().to_string();
                    let task = PlanTask::new(
                        task_id.clone(),
                        CreatePlanTaskInput {
                            plan_day_id: saved_day.id.clone(),
                            title: task_in.title,
                            description: task_in.description,
                            priority: Some(task_in.priority),
                            planned_start: None,
                            planned_end: None,
                            estimated_minutes: task_in.estimated_minutes,
                            notes: task_in.notes,
                            sort_order: Some(t_idx as i32),
                        },
                        t_idx as i32,
                        now_iso.clone(),
                    )?;
                    let saved_task = plan_repo::insert_plan_task(tx, &task)?;

                    let mut res_views = Vec::with_capacity(task_in.resources.len());
                    for (r_idx, res_in) in task_in.resources.into_iter().enumerate() {
                        let res_id = self.ids.next_id().to_string();
                        let res = PlanTaskResource::new(
                            res_id,
                            CreatePlanTaskResourceInput {
                                plan_task_id: saved_task.id.clone(),
                                title: res_in.title,
                                url: res_in.url,
                                resource_type: Some(res_in.resource_type),
                                notes: res_in.notes,
                                sort_order: Some(r_idx as i32),
                            },
                            r_idx as i32,
                            now_iso.clone(),
                        )?;
                        let saved_res = plan_repo::insert_resource(tx, &res)?;
                        res_views.push(saved_res);
                    }

                    task_views.push(PlanTaskWithResources {
                        task: saved_task,
                        resources: res_views,
                    });
                }

                day_views.push(PlanDayWithTasks {
                    day: saved_day,
                    tasks: task_views,
                });
            }

            if simulate_mid_import_failure {
                return Err(AppError::DbError(None));
            }

            let device_id: String = tx
                .query_row("SELECT device_id FROM app_settings WHERE id = 1", [], |r| {
                    r.get(0)
                })
                .unwrap_or_else(|_| "local".to_string());
            let event = ActivityEvent {
                id: self.ids.next_id().to_string(),
                entity_type: ActivityEntityType::Plan.as_str().to_string(),
                entity_id: saved_plan.id.clone(),
                event_type: "created".to_string(),
                old_value: None,
                new_value: Some(
                    serde_json::json!({ "source": "import", "title": saved_plan.title })
                        .to_string(),
                ),
                occurred_at: now_iso.clone(),
                device_id,
            };
            activity_event_repo::insert(tx, &event)?;

            Ok(PlanWithCurriculum {
                plan: saved_plan,
                days: day_views,
            })
        })
    }

    pub fn export_plan_json(&self, plan_id: &str) -> AppResult<String> {
        let curriculum = self.load_curriculum(plan_id)?;
        serialize_plan_json(&curriculum, self.clock.now_utc_iso())
    }

    pub fn export_plan_csv(&self, plan_id: &str) -> AppResult<String> {
        let curriculum = self.load_curriculum(plan_id)?;
        serialize_plan_csv(&curriculum)
    }

    fn load_curriculum(&self, plan_id: &str) -> AppResult<PlanWithCurriculum> {
        self.db.read(|conn| {
            let plan = plan_repo::get_plan(conn, plan_id, false)?;
            let days = plan_repo::list_plan_days(conn, &plan.id, false)?;
            let mut day_views = Vec::with_capacity(days.len());
            for day in days {
                let tasks = plan_repo::list_plan_tasks(conn, &day.id, false)?;
                let mut task_views = Vec::with_capacity(tasks.len());
                for task in tasks {
                    let resources = plan_repo::list_resources(conn, &task.id, false)?;
                    task_views.push(PlanTaskWithResources { task, resources });
                }
                day_views.push(PlanDayWithTasks {
                    day,
                    tasks: task_views,
                });
            }
            Ok(PlanWithCurriculum {
                plan,
                days: day_views,
            })
        })
    }
}

fn detect_duplicate_title(
    title: &str,
    existing: &[Plan],
) -> (Option<String>, Option<String>, Option<String>) {
    let normalized = normalize_plan_title(title);
    let Some(matched) = existing
        .iter()
        .find(|p| normalize_plan_title(&p.title) == normalized)
    else {
        return (None, None, None);
    };

    let existing_titles: HashSet<String> = existing
        .iter()
        .map(|p| normalize_plan_title(&p.title))
        .collect();

    let base = title.trim();
    let mut candidate = format!("{base} (Copy)");
    let mut counter = 2;
    while existing_titles.contains(&normalize_plan_title(&candidate)) {
        candidate = format!("{base} (Copy {counter})");
        counter += 1;
    }

    (
        Some(matched.id.clone()),
        Some(matched.title.clone()),
        Some(candidate),
    )
}
