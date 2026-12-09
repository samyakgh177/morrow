use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::plan::{PlanResourceType, PlanWithCurriculum};
use crate::domain::settings::Priority;

pub const CURRENT_PLAN_EXPORT_SCHEMA_VERSION: i32 = 1;

pub const CSV_HEADERS: [&str; 13] = [
    "plan_title",
    "plan_description",
    "day_number",
    "phase_title",
    "phase_order",
    "day_title",
    "day_description",
    "task_title",
    "task_description",
    "priority",
    "estimated_minutes",
    "task_notes",
    "resources",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PlanImportFormat {
    Json,
    Csv,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortablePlanResource {
    pub resource_type: PlanResourceType,
    pub title: String,
    pub url: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortablePlanTask {
    pub title: String,
    pub description: Option<String>,
    pub priority: Priority,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub resources: Vec<PortablePlanResource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortablePlanDay {
    pub day_number: i32,
    pub title: String,
    pub description: Option<String>,
    pub phase_title: Option<String>,
    pub phase_order: i32,
    pub tasks: Vec<PortablePlanTask>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortablePlan {
    pub title: String,
    pub description: Option<String>,
    pub days: Vec<PortablePlanDay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanExportEnvelope {
    pub schema_version: i32,
    pub exported_at: String,
    pub plan: PortablePlan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanImportValidationError {
    pub location: String,
    pub field: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanImportPreview {
    pub is_valid: bool,
    pub errors: Vec<PlanImportValidationError>,
    pub plan: Option<PortablePlan>,
    pub duplicate_plan_id: Option<String>,
    pub duplicate_plan_title: Option<String>,
    pub suggested_title: Option<String>,
    pub total_phases: i32,
    pub total_days: i32,
    pub total_tasks: i32,
    pub total_resources: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanInput {
    pub format: PlanImportFormat,
    pub content: String,
    pub override_title: Option<String>,
    pub allow_duplicate_copy: bool,
}

pub fn normalize_plan_title(title: &str) -> String {
    title.trim().to_lowercase()
}

fn normalize_opt_str(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn validate_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.starts_with("http://") || trimmed.starts_with("https://")
}

/// Converts a persisted `PlanWithCurriculum` into a portable envelope without internal DB IDs.
pub fn to_export_envelope(
    curriculum: &PlanWithCurriculum,
    exported_at: String,
) -> PlanExportEnvelope {
    let days = curriculum
        .days
        .iter()
        .map(|d| PortablePlanDay {
            day_number: d.day.day_number,
            title: d.day.title.clone(),
            description: d.day.description.clone(),
            phase_title: d.day.phase_title.clone(),
            phase_order: d.day.phase_order,
            tasks: d
                .tasks
                .iter()
                .map(|t| PortablePlanTask {
                    title: t.task.title.clone(),
                    description: t.task.description.clone(),
                    priority: t.task.priority,
                    estimated_minutes: t.task.estimated_minutes,
                    notes: t.task.notes.clone(),
                    resources: t
                        .resources
                        .iter()
                        .map(|r| PortablePlanResource {
                            resource_type: r.resource_type,
                            title: r.title.clone(),
                            url: r.url.clone(),
                            notes: r.notes.clone(),
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();

    PlanExportEnvelope {
        schema_version: CURRENT_PLAN_EXPORT_SCHEMA_VERSION,
        exported_at,
        plan: PortablePlan {
            title: curriculum.plan.title.clone(),
            description: curriculum.plan.description.clone(),
            days,
        },
    }
}

pub fn serialize_plan_json(
    curriculum: &PlanWithCurriculum,
    exported_at: String,
) -> AppResult<String> {
    let envelope = to_export_envelope(curriculum, exported_at);
    serde_json::to_string_pretty(&envelope)
        .map_err(|e| AppError::Validation(format!("Failed to serialize plan JSON: {e}")))
}

pub fn serialize_plan_csv(curriculum: &PlanWithCurriculum) -> AppResult<String> {
    let mut out = String::new();
    push_csv_row(&mut out, &CSV_HEADERS.map(|h| h.to_string()));

    let plan_title = &curriculum.plan.title;
    let plan_description = curriculum.plan.description.as_deref().unwrap_or("");

    for day_view in &curriculum.days {
        let day = &day_view.day;
        let day_num = day.day_number.to_string();
        let phase_title = day.phase_title.as_deref().unwrap_or("");
        let phase_order = day.phase_order.to_string();
        let day_title = &day.title;
        let day_description = day.description.as_deref().unwrap_or("");

        if day_view.tasks.is_empty() {
            push_csv_row(
                &mut out,
                &[
                    plan_title.clone(),
                    plan_description.to_string(),
                    day_num,
                    phase_title.to_string(),
                    phase_order,
                    day_title.clone(),
                    day_description.to_string(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    "[]".to_string(),
                ],
            );
            continue;
        }

        for task_view in &day_view.tasks {
            let task = &task_view.task;
            let portable_resources: Vec<PortablePlanResource> = task_view
                .resources
                .iter()
                .map(|r| PortablePlanResource {
                    resource_type: r.resource_type,
                    title: r.title.clone(),
                    url: r.url.clone(),
                    notes: r.notes.clone(),
                })
                .collect();
            let resources_json = serde_json::to_string(&portable_resources)
                .map_err(|e| AppError::Validation(format!("Failed to serialize resources: {e}")))?;

            push_csv_row(
                &mut out,
                &[
                    plan_title.clone(),
                    plan_description.to_string(),
                    day_num.clone(),
                    phase_title.to_string(),
                    phase_order.clone(),
                    day_title.clone(),
                    day_description.to_string(),
                    task.title.clone(),
                    task.description.as_deref().unwrap_or("").to_string(),
                    task.priority.as_str().to_string(),
                    task.estimated_minutes
                        .map(|m| m.to_string())
                        .unwrap_or_default(),
                    task.notes.as_deref().unwrap_or("").to_string(),
                    resources_json,
                ],
            );
        }
    }

    Ok(out)
}

fn push_csv_row(out: &mut String, fields: &[String]) {
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let needs_quotes = field.contains(',')
            || field.contains('"')
            || field.contains('\n')
            || field.contains('\r');
        if needs_quotes {
            out.push('"');
            for ch in field.chars() {
                if ch == '"' {
                    out.push('"');
                }
                out.push(ch);
            }
            out.push('"');
        } else {
            out.push_str(field);
        }
    }
    out.push('\n');
}

/// Parses and validates a CSV or JSON plan import payload using the single authoritative
/// Rust validation path shared between preview and commit.
pub fn parse_and_validate_import(
    format: PlanImportFormat,
    content: &str,
    override_title: Option<&str>,
) -> Result<PortablePlan, Vec<PlanImportValidationError>> {
    let mut plan = match format {
        PlanImportFormat::Json => parse_json_import(content)?,
        PlanImportFormat::Csv => parse_csv_import(content)?,
    };

    if let Some(title) = override_title {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(vec![PlanImportValidationError {
                location: "plan".into(),
                field: Some("title".into()),
                message: "Plan title cannot be empty.".into(),
            }]);
        }
        plan.title = trimmed.to_string();
    }

    Ok(plan)
}

pub fn count_plan_summary(plan: &PortablePlan) -> (i32, i32, i32, i32) {
    let mut phases = HashSet::new();
    let mut total_tasks = 0i32;
    let mut total_resources = 0i32;

    for day in &plan.days {
        if let Some(ref pt) = day.phase_title {
            phases.insert((day.phase_order, pt.to_lowercase()));
        }
        total_tasks += day.tasks.len() as i32;
        for task in &day.tasks {
            total_resources += task.resources.len() as i32;
        }
    }

    (
        phases.len() as i32,
        plan.days.len() as i32,
        total_tasks,
        total_resources,
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawJsonEnvelope {
    schema_version: Option<i32>,
    plan: Option<RawJsonPlan>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawJsonPlan {
    title: Option<String>,
    description: Option<String>,
    days: Option<Vec<RawJsonDay>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawJsonDay {
    day_number: Option<i32>,
    title: Option<String>,
    description: Option<String>,
    phase_title: Option<String>,
    phase_order: Option<i32>,
    tasks: Option<Vec<RawJsonTask>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawJsonTask {
    title: Option<String>,
    description: Option<String>,
    priority: Option<String>,
    estimated_minutes: Option<i32>,
    notes: Option<String>,
    resources: Option<Vec<RawJsonResource>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawJsonResource {
    resource_type: Option<String>,
    title: Option<String>,
    url: Option<String>,
    notes: Option<String>,
}

fn parse_json_import(content: &str) -> Result<PortablePlan, Vec<PlanImportValidationError>> {
    let raw: RawJsonEnvelope = serde_json::from_str(content).map_err(|e| {
        vec![PlanImportValidationError {
            location: "JSON".into(),
            field: None,
            message: format!("Malformed JSON: {e}"),
        }]
    })?;

    let mut errors = Vec::new();
    match raw.schema_version {
        Some(v) if v == CURRENT_PLAN_EXPORT_SCHEMA_VERSION => {}
        Some(v) => {
            errors.push(PlanImportValidationError {
                location: "schemaVersion".into(),
                field: Some("schemaVersion".into()),
                message: format!(
                    "Unsupported schemaVersion {v}. Expected {CURRENT_PLAN_EXPORT_SCHEMA_VERSION}."
                ),
            });
            return Err(errors);
        }
        None => {
            errors.push(PlanImportValidationError {
                location: "schemaVersion".into(),
                field: Some("schemaVersion".into()),
                message: "Missing required field 'schemaVersion'.".into(),
            });
            return Err(errors);
        }
    }

    let Some(raw_plan) = raw.plan else {
        return Err(vec![PlanImportValidationError {
            location: "plan".into(),
            field: Some("plan".into()),
            message: "Missing required 'plan' object.".into(),
        }]);
    };

    let plan_title = raw_plan.title.unwrap_or_default().trim().to_string();
    if plan_title.is_empty() {
        errors.push(PlanImportValidationError {
            location: "plan".into(),
            field: Some("title".into()),
            message: "Plan title is required.".into(),
        });
    }

    let raw_days = raw_plan.days.unwrap_or_default();
    if raw_days.is_empty() {
        errors.push(PlanImportValidationError {
            location: "plan.days".into(),
            field: Some("days".into()),
            message: "Plan must contain at least one day.".into(),
        });
    }

    let mut seen_days = HashSet::new();
    let mut days = Vec::with_capacity(raw_days.len());

    for (d_idx, raw_day) in raw_days.into_iter().enumerate() {
        let day_loc = format!("plan.days[{d_idx}]");
        let day_number = raw_day.day_number.unwrap_or(0);
        if day_number < 1 {
            errors.push(PlanImportValidationError {
                location: day_loc.clone(),
                field: Some("dayNumber".into()),
                message: "Day number must be at least 1.".into(),
            });
        } else if !seen_days.insert(day_number) {
            errors.push(PlanImportValidationError {
                location: day_loc.clone(),
                field: Some("dayNumber".into()),
                message: format!("Duplicate dayNumber {day_number}."),
            });
        }

        let day_title = raw_day.title.unwrap_or_default().trim().to_string();
        if day_title.is_empty() {
            errors.push(PlanImportValidationError {
                location: day_loc.clone(),
                field: Some("title".into()),
                message: "Day title is required.".into(),
            });
        }

        let phase_order = raw_day.phase_order.unwrap_or(0);
        if phase_order < 0 {
            errors.push(PlanImportValidationError {
                location: day_loc.clone(),
                field: Some("phaseOrder".into()),
                message: "Phase order cannot be negative.".into(),
            });
        }

        let mut tasks = Vec::new();
        for (t_idx, raw_task) in raw_day.tasks.unwrap_or_default().into_iter().enumerate() {
            let task_loc = format!("{day_loc}.tasks[{t_idx}]");
            let task_title = raw_task.title.unwrap_or_default().trim().to_string();
            if task_title.is_empty() {
                errors.push(PlanImportValidationError {
                    location: task_loc.clone(),
                    field: Some("title".into()),
                    message: "Task title is required.".into(),
                });
            }

            let priority = match raw_task.priority.as_deref().unwrap_or("medium").trim() {
                "" => Priority::Medium,
                raw_p => match Priority::from_db(raw_p) {
                    Ok(p) => p,
                    Err(e) => {
                        errors.push(PlanImportValidationError {
                            location: task_loc.clone(),
                            field: Some("priority".into()),
                            message: e.to_string(),
                        });
                        Priority::Medium
                    }
                },
            };

            if let Some(est) = raw_task.estimated_minutes
                && est <= 0
            {
                errors.push(PlanImportValidationError {
                    location: task_loc.clone(),
                    field: Some("estimatedMinutes".into()),
                    message: "Estimated minutes must be greater than zero.".into(),
                });
            }

            let mut resources = Vec::new();
            for (r_idx, raw_res) in raw_task
                .resources
                .unwrap_or_default()
                .into_iter()
                .enumerate()
            {
                let res_loc = format!("{task_loc}.resources[{r_idx}]");
                let r_type_raw = raw_res.resource_type.unwrap_or_default();
                let resource_type = match PlanResourceType::from_db(r_type_raw.trim()) {
                    Ok(rt) => rt,
                    Err(e) => {
                        errors.push(PlanImportValidationError {
                            location: res_loc.clone(),
                            field: Some("resourceType".into()),
                            message: e.to_string(),
                        });
                        PlanResourceType::Other
                    }
                };
                let res_title = raw_res.title.unwrap_or_default().trim().to_string();
                if res_title.is_empty() {
                    errors.push(PlanImportValidationError {
                        location: res_loc.clone(),
                        field: Some("title".into()),
                        message: "Resource title is required.".into(),
                    });
                }
                let res_url = raw_res.url.unwrap_or_default().trim().to_string();
                if !validate_url(&res_url) {
                    errors.push(PlanImportValidationError {
                        location: res_loc.clone(),
                        field: Some("url".into()),
                        message: "Resource URL must start with http:// or https://.".into(),
                    });
                }

                resources.push(PortablePlanResource {
                    resource_type,
                    title: res_title,
                    url: res_url,
                    notes: normalize_opt_str(raw_res.notes),
                });
            }

            tasks.push(PortablePlanTask {
                title: task_title,
                description: normalize_opt_str(raw_task.description),
                priority,
                estimated_minutes: raw_task.estimated_minutes,
                notes: normalize_opt_str(raw_task.notes),
                resources,
            });
        }

        days.push(PortablePlanDay {
            day_number,
            title: day_title,
            description: normalize_opt_str(raw_day.description),
            phase_title: normalize_opt_str(raw_day.phase_title),
            phase_order,
            tasks,
        });
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    days.sort_by_key(|d| d.day_number);

    Ok(PortablePlan {
        title: plan_title,
        description: normalize_opt_str(raw_plan.description),
        days,
    })
}

/// Parses RFC 4180 CSV text into `(1-based start line, row fields)`.
fn parse_csv_records(
    content: &str,
) -> Result<Vec<(usize, Vec<String>)>, PlanImportValidationError> {
    let mut records = Vec::new();
    let mut current_row = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut line_num: usize = 1;
    let mut row_start_line: usize = 1;

    let chars: Vec<char> = content.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    current_field.push('"');
                    i += 2;
                    continue;
                }
                in_quotes = false;
                i += 1;
                continue;
            }
            if ch == '\n' {
                line_num += 1;
            }
            current_field.push(ch);
            i += 1;
            continue;
        }

        if ch == '"' && !field_started {
            in_quotes = true;
            field_started = true;
            i += 1;
            continue;
        }

        if ch == ',' {
            current_row.push(std::mem::take(&mut current_field));
            field_started = false;
            i += 1;
            continue;
        }

        if ch == '\r' || ch == '\n' {
            if ch == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 1;
            }
            current_row.push(std::mem::take(&mut current_field));
            if !(current_row.len() == 1 && current_row[0].is_empty()) {
                records.push((row_start_line, std::mem::take(&mut current_row)));
            } else {
                current_row.clear();
            }
            line_num += 1;
            row_start_line = line_num;
            field_started = false;
            i += 1;
            continue;
        }

        field_started = true;
        current_field.push(ch);
        i += 1;
    }

    if in_quotes {
        return Err(PlanImportValidationError {
            location: format!("Line {row_start_line}"),
            field: None,
            message: "Unterminated quoted CSV field.".into(),
        });
    }

    if field_started || !current_row.is_empty() {
        current_row.push(current_field);
        if !(current_row.len() == 1 && current_row[0].is_empty()) {
            records.push((row_start_line, current_row));
        }
    }

    Ok(records)
}

fn parse_csv_import(content: &str) -> Result<PortablePlan, Vec<PlanImportValidationError>> {
    let trimmed = content.trim_start_matches('\u{feff}');
    let records = parse_csv_records(trimmed).map_err(|e| vec![e])?;
    if records.is_empty() {
        return Err(vec![PlanImportValidationError {
            location: "Line 1".into(),
            field: None,
            message: "CSV file is empty.".into(),
        }]);
    }

    let (header_line, headers) = &records[0];
    let expected: Vec<&str> = CSV_HEADERS.to_vec();
    let actual: Vec<&str> = headers.iter().map(|s| s.trim()).collect();
    if actual != expected {
        return Err(vec![PlanImportValidationError {
            location: format!("Line {header_line}"),
            field: None,
            message: format!(
                "Invalid CSV header row. Expected columns: {}",
                CSV_HEADERS.join(", ")
            ),
        }]);
    }

    if records.len() < 2 {
        return Err(vec![PlanImportValidationError {
            location: "Line 2".into(),
            field: None,
            message: "CSV must contain at least one plan row.".into(),
        }]);
    }

    let mut errors = Vec::new();
    let mut plan_title: Option<String> = None;
    let mut plan_description: Option<String> = None;

    struct DayAccum {
        title: String,
        description: Option<String>,
        phase_title: Option<String>,
        phase_order: i32,
        tasks: Vec<PortablePlanTask>,
        has_empty_marker: bool,
    }

    let mut days_map: BTreeMap<i32, DayAccum> = BTreeMap::new();

    for (line_num, row) in records.iter().skip(1) {
        let loc = format!("Line {line_num}");
        if row.len() != CSV_HEADERS.len() {
            errors.push(PlanImportValidationError {
                location: loc,
                field: None,
                message: format!(
                    "Expected {} columns, found {}.",
                    CSV_HEADERS.len(),
                    row.len()
                ),
            });
            continue;
        }

        let row_plan_title = row[0].trim().to_string();
        if row_plan_title.is_empty() {
            errors.push(PlanImportValidationError {
                location: loc.clone(),
                field: Some("plan_title".into()),
                message: "plan_title is required.".into(),
            });
        } else if let Some(ref existing) = plan_title {
            if existing != &row_plan_title {
                errors.push(PlanImportValidationError {
                    location: loc.clone(),
                    field: Some("plan_title".into()),
                    message: format!(
                        "Conflicting plan_title '{row_plan_title}' (expected '{existing}')."
                    ),
                });
            }
        } else {
            plan_title = Some(row_plan_title);
            plan_description = normalize_opt_str(Some(row[1].clone()));
        }

        let row_plan_desc = normalize_opt_str(Some(row[1].clone()));
        if plan_title.is_some() && row_plan_desc != plan_description {
            errors.push(PlanImportValidationError {
                location: loc.clone(),
                field: Some("plan_description".into()),
                message: "Conflicting plan_description across rows.".into(),
            });
        }

        let day_number = match row[2].trim().parse::<i32>() {
            Ok(n) if n >= 1 => n,
            _ => {
                errors.push(PlanImportValidationError {
                    location: loc.clone(),
                    field: Some("day_number".into()),
                    message: "day_number must be an integer >= 1.".into(),
                });
                continue;
            }
        };

        let phase_title = normalize_opt_str(Some(row[3].clone()));
        let phase_order = if row[4].trim().is_empty() {
            0
        } else {
            match row[4].trim().parse::<i32>() {
                Ok(n) if n >= 0 => n,
                _ => {
                    errors.push(PlanImportValidationError {
                        location: loc.clone(),
                        field: Some("phase_order".into()),
                        message: "phase_order must be a non-negative integer.".into(),
                    });
                    0
                }
            }
        };

        let day_title = row[5].trim().to_string();
        if day_title.is_empty() {
            errors.push(PlanImportValidationError {
                location: loc.clone(),
                field: Some("day_title".into()),
                message: "day_title is required.".into(),
            });
        }
        let day_description = normalize_opt_str(Some(row[6].clone()));

        let day_entry = days_map.entry(day_number).or_insert_with(|| DayAccum {
            title: day_title.clone(),
            description: day_description.clone(),
            phase_title: phase_title.clone(),
            phase_order,
            tasks: Vec::new(),
            has_empty_marker: false,
        });

        if day_entry.title != day_title
            || day_entry.description != day_description
            || day_entry.phase_title != phase_title
            || day_entry.phase_order != phase_order
        {
            errors.push(PlanImportValidationError {
                location: loc.clone(),
                field: Some("day_number".into()),
                message: format!("Conflicting day/phase metadata for day_number {day_number}."),
            });
        }

        let task_title = row[7].trim().to_string();
        if task_title.is_empty() {
            let has_task_payload = !row[8].trim().is_empty()
                || !row[10].trim().is_empty()
                || !row[11].trim().is_empty()
                || (!row[12].trim().is_empty() && row[12].trim() != "[]");
            if has_task_payload {
                errors.push(PlanImportValidationError {
                    location: loc,
                    field: Some("task_title".into()),
                    message: "task_title is required when task fields or resources are provided."
                        .into(),
                });
            } else if !day_entry.tasks.is_empty() {
                errors.push(PlanImportValidationError {
                    location: loc,
                    field: Some("task_title".into()),
                    message: "Empty-day row cannot be mixed with task rows for the same day."
                        .into(),
                });
            } else {
                day_entry.has_empty_marker = true;
            }
            continue;
        }

        if day_entry.has_empty_marker {
            errors.push(PlanImportValidationError {
                location: loc.clone(),
                field: Some("task_title".into()),
                message: "Task row conflicts with an earlier empty-day row for the same day."
                    .into(),
            });
        }

        let priority = if row[9].trim().is_empty() {
            Priority::Medium
        } else {
            match Priority::from_db(row[9].trim()) {
                Ok(p) => p,
                Err(e) => {
                    errors.push(PlanImportValidationError {
                        location: loc.clone(),
                        field: Some("priority".into()),
                        message: e.to_string(),
                    });
                    Priority::Medium
                }
            }
        };

        let estimated_minutes = if row[10].trim().is_empty() {
            None
        } else {
            match row[10].trim().parse::<i32>() {
                Ok(m) if m > 0 => Some(m),
                _ => {
                    errors.push(PlanImportValidationError {
                        location: loc.clone(),
                        field: Some("estimated_minutes".into()),
                        message: "estimated_minutes must be a positive integer.".into(),
                    });
                    None
                }
            }
        };

        let resources: Vec<PortablePlanResource> = if row[12].trim().is_empty() {
            Vec::new()
        } else {
            match serde_json::from_str::<Vec<RawJsonResource>>(row[12].trim()) {
                Ok(raw_list) => {
                    let mut parsed = Vec::with_capacity(raw_list.len());
                    for (r_idx, raw_res) in raw_list.into_iter().enumerate() {
                        let rt = match PlanResourceType::from_db(
                            raw_res.resource_type.as_deref().unwrap_or("").trim(),
                        ) {
                            Ok(v) => v,
                            Err(e) => {
                                errors.push(PlanImportValidationError {
                                    location: loc.clone(),
                                    field: Some(format!("resources[{r_idx}].resourceType")),
                                    message: e.to_string(),
                                });
                                PlanResourceType::Other
                            }
                        };
                        let r_title = raw_res.title.unwrap_or_default().trim().to_string();
                        if r_title.is_empty() {
                            errors.push(PlanImportValidationError {
                                location: loc.clone(),
                                field: Some(format!("resources[{r_idx}].title")),
                                message: "Resource title is required.".into(),
                            });
                        }
                        let r_url = raw_res.url.unwrap_or_default().trim().to_string();
                        if !validate_url(&r_url) {
                            errors.push(PlanImportValidationError {
                                location: loc.clone(),
                                field: Some(format!("resources[{r_idx}].url")),
                                message: "Resource URL must start with http:// or https://.".into(),
                            });
                        }
                        parsed.push(PortablePlanResource {
                            resource_type: rt,
                            title: r_title,
                            url: r_url,
                            notes: normalize_opt_str(raw_res.notes),
                        });
                    }
                    parsed
                }
                Err(e) => {
                    errors.push(PlanImportValidationError {
                        location: loc.clone(),
                        field: Some("resources".into()),
                        message: format!("Invalid JSON array in resources column: {e}"),
                    });
                    Vec::new()
                }
            }
        };

        day_entry.tasks.push(PortablePlanTask {
            title: task_title,
            description: normalize_opt_str(Some(row[8].clone())),
            priority,
            estimated_minutes,
            notes: normalize_opt_str(Some(row[11].clone())),
            resources,
        });
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let days = days_map
        .into_iter()
        .map(|(day_number, acc)| PortablePlanDay {
            day_number,
            title: acc.title,
            description: acc.description,
            phase_title: acc.phase_title,
            phase_order: acc.phase_order,
            tasks: acc.tasks,
        })
        .collect();

    Ok(PortablePlan {
        title: plan_title.unwrap_or_default(),
        description: plan_description,
        days,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_handles_quoted_commas_newlines_and_unicode() {
        let csv = concat!(
            "plan_title,plan_description,day_number,phase_title,phase_order,day_title,day_description,task_title,task_description,priority,estimated_minutes,task_notes,resources\n",
            "\"Rust, & Systems\",\"Line 1\nLine 2 — 日本語\",1,\"Foundations\",0,\"Day 1, Intro\",\"\",\"Read \"\"The Book\"\"\",\"Desc, with comma\",high,45,\"Notes\",\"[{\"\"resourceType\"\":\"\"doc\"\",\"\"title\"\":\"\"Rust Book\"\",\"\"url\"\":\"\"https://doc.rust-lang.org\"\",\"\"notes\"\":\"\"Ch 1\"\"}]\"\n",
            "\"Rust, & Systems\",\"Line 1\nLine 2 — 日本語\",2,\"Foundations\",0,\"Rest Day\",\"Empty day\",\"\",\"\",\"\",\"\",\"\",\"[]\"\n"
        );
        let parsed = parse_and_validate_import(PlanImportFormat::Csv, csv, None).unwrap();
        assert_eq!(parsed.title, "Rust, & Systems");
        assert_eq!(
            parsed.description.as_deref(),
            Some("Line 1\nLine 2 — 日本語")
        );
        assert_eq!(parsed.days.len(), 2);
        assert_eq!(parsed.days[0].tasks.len(), 1);
        assert_eq!(parsed.days[0].tasks[0].title, "Read \"The Book\"");
        assert_eq!(parsed.days[0].tasks[0].resources.len(), 1);
        assert!(parsed.days[1].tasks.is_empty());
    }

    #[test]
    fn json_rejects_unknown_schema_version_and_invalid_resource_type() {
        let bad_ver = r#"{"schemaVersion":99,"exportedAt":"2026-12-10T00:00:00Z","plan":{"title":"X","days":[{"dayNumber":1,"title":"D1","tasks":[]}]}}"#;
        let errs = parse_and_validate_import(PlanImportFormat::Json, bad_ver, None).unwrap_err();
        assert!(errs[0].message.contains("Unsupported schemaVersion 99"));

        let bad_res = r#"{"schemaVersion":1,"exportedAt":"2026-12-10T00:00:00Z","plan":{"title":"X","days":[{"dayNumber":1,"title":"D1","tasks":[{"title":"T1","priority":"medium","resources":[{"resourceType":"podcast","title":"Pod","url":"https://example.com"}]}]}]}}"#;
        let errs = parse_and_validate_import(PlanImportFormat::Json, bad_res, None).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.field.as_deref() == Some("resourceType"))
        );
    }

    #[test]
    fn csv_reports_line_numbers_on_malformed_rows() {
        let csv = concat!(
            "plan_title,plan_description,day_number,phase_title,phase_order,day_title,day_description,task_title,task_description,priority,estimated_minutes,task_notes,resources\n",
            "Plan A,,1,,0,Day 1,,Task 1,,medium,abc,,[]\n"
        );
        let errs = parse_and_validate_import(PlanImportFormat::Csv, csv, None).unwrap_err();
        assert_eq!(errs[0].location, "Line 2");
        assert_eq!(errs[0].field.as_deref(), Some("estimated_minutes"));
    }
}
