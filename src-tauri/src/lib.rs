pub mod app_state;
pub mod application;
pub mod commands;
pub mod domain;
pub mod infrastructure;

use std::sync::Arc;

#[cfg(any(debug_assertions, test))]
use specta_typescript::Typescript;
use tauri::Manager;
use tauri_specta::{Builder, collect_commands, collect_events};

use crate::app_state::AppState;
use crate::commands::backup::{
    create_manual_backup, get_restore_preflight, list_backups, restore_backup,
    run_scheduled_backup_if_due, verify_backup,
};
use crate::commands::calendar::{
    create_calendar_event, delete_calendar_event, get_calendar_event, list_calendar_event_activity,
    list_calendar_events_in_range, restore_calendar_event, update_calendar_event,
};
use crate::commands::events::DataChanged;
use crate::commands::habits::{
    archive_habit, create_habit, delete_habit, delete_habit_log, get_habit, get_habit_progress,
    list_habit_activity, list_habit_logs, list_habits, list_habits_for_date,
    list_habits_with_progress, log_habit, pause_habit, restore_habit, restore_habit_log,
    resume_habit, update_habit, update_habit_log,
};
use crate::commands::history::list_history_entries;
use crate::commands::inbox::{
    archive_inbox_item, capture_inbox_item, convert_inbox_to_note, convert_inbox_to_task,
    delete_inbox_item, get_inbox_item, list_inbox_activity, list_inbox_items, restore_inbox_item,
    unarchive_inbox_item, update_inbox_item,
};
use crate::commands::journal::{
    create_review_note, delete_daily_review, get_daily_review, link_note_to_review,
    list_daily_reviews, list_review_notes, unlink_note_from_review, upsert_daily_review,
};
use crate::commands::notes::{
    archive_note, create_note, delete_note, get_note, list_note_activity, list_notes, restore_note,
    set_note_pinned, unarchive_note, update_note,
};
use crate::commands::organization::{
    create_area, create_goal, create_milestone, create_project, delete_area, delete_goal,
    delete_milestone, delete_project, get_area, get_goal, get_project, link_goal_project,
    list_areas, list_goals, list_milestones_for_goal, list_organization_activity, list_projects,
    restore_area, restore_goal, restore_milestone, restore_project, unlink_goal_project,
    update_area, update_goal, update_milestone, update_project,
};
use crate::commands::plan_import::{
    export_plan_csv, export_plan_json, import_plan, preview_plan_import,
};
use crate::commands::plans::{
    abandon_enrollment, close_plan_day_session, complete_enrollment, create_plan, create_plan_day,
    create_plan_task, create_plan_task_resource, delete_plan, delete_plan_day, delete_plan_task,
    delete_plan_task_resource, enroll_in_plan, get_plan_session_detail, get_plan_with_curriculum,
    jump_to_plan_day, list_active_plan_sessions, list_enrollment_sessions, list_plan_activity,
    list_plan_enrollments, list_plans, pause_enrollment, reorder_plan_days,
    reorder_plan_task_resources, reorder_plan_tasks, repeat_current_day, restore_plan,
    restore_plan_day, restore_plan_task, restore_plan_task_resource, resume_enrollment,
    revisit_plan_day, set_plan_task_status, start_plan_day_session, update_plan, update_plan_day,
    update_plan_task, update_plan_task_resource,
};
use crate::commands::recurrence::{
    create_recurring_task, delete_recurring_occurrence, delete_recurring_series,
    end_recurring_series, evaluate_recurrence, get_recurring_series, list_occurrences_for_series,
    list_recurring_series, pause_recurring_series, restore_recurring_occurrence,
    resume_recurring_series, set_recurring_occurrence_status, update_recurring_occurrence,
    update_recurring_series,
};
use crate::commands::rollover::{
    confirm_task_rollover, dismiss_task_rollover, list_pending_rollover_tasks, run_rollover,
};
use crate::commands::settings::{get_logical_today, get_settings, update_settings};
use crate::commands::tasks::{
    create_task, delete_task, duplicate_task, get_task, list_task_events, list_tasks,
    reorder_tasks, reschedule_task, restore_task, set_task_status, update_task,
};
use crate::commands::timer::{
    create_manual_time_log, delete_manual_time_log, get_active_timer, get_task_time_summary,
    list_task_time_logs, start_timer, stop_active_timer, switch_timer, update_manual_time_log,
};

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            get_settings,
            get_logical_today,
            update_settings,
            list_backups,
            create_manual_backup,
            verify_backup,
            get_restore_preflight,
            restore_backup,
            run_scheduled_backup_if_due,
            create_task,
            get_task,
            list_tasks,
            list_task_events,
            update_task,
            set_task_status,
            reschedule_task,
            delete_task,
            restore_task,
            duplicate_task,
            reorder_tasks,
            run_rollover,
            list_pending_rollover_tasks,
            confirm_task_rollover,
            dismiss_task_rollover,
            capture_inbox_item,
            get_inbox_item,
            list_inbox_items,
            list_inbox_activity,
            update_inbox_item,
            archive_inbox_item,
            unarchive_inbox_item,
            delete_inbox_item,
            restore_inbox_item,
            convert_inbox_to_task,
            convert_inbox_to_note,
            create_note,
            get_note,
            list_notes,
            list_note_activity,
            update_note,
            set_note_pinned,
            archive_note,
            unarchive_note,
            delete_note,
            restore_note,
            start_timer,
            stop_active_timer,
            switch_timer,
            get_active_timer,
            create_manual_time_log,
            update_manual_time_log,
            delete_manual_time_log,
            list_task_time_logs,
            get_task_time_summary,
            create_recurring_task,
            get_recurring_series,
            list_recurring_series,
            list_occurrences_for_series,
            evaluate_recurrence,
            pause_recurring_series,
            resume_recurring_series,
            end_recurring_series,
            delete_recurring_series,
            set_recurring_occurrence_status,
            update_recurring_occurrence,
            update_recurring_series,
            delete_recurring_occurrence,
            restore_recurring_occurrence,
            create_calendar_event,
            get_calendar_event,
            list_calendar_events_in_range,
            update_calendar_event,
            delete_calendar_event,
            restore_calendar_event,
            list_calendar_event_activity,
            create_habit,
            get_habit,
            list_habits,
            update_habit,
            pause_habit,
            resume_habit,
            archive_habit,
            delete_habit,
            restore_habit,
            list_habit_activity,
            log_habit,
            list_habit_logs,
            update_habit_log,
            delete_habit_log,
            restore_habit_log,
            get_habit_progress,
            list_habits_with_progress,
            list_habits_for_date,
            create_area,
            get_area,
            list_areas,
            update_area,
            delete_area,
            restore_area,
            create_goal,
            get_goal,
            list_goals,
            update_goal,
            delete_goal,
            restore_goal,
            create_milestone,
            list_milestones_for_goal,
            update_milestone,
            delete_milestone,
            restore_milestone,
            create_project,
            get_project,
            list_projects,
            update_project,
            delete_project,
            restore_project,
            link_goal_project,
            unlink_goal_project,
            list_organization_activity,
            create_plan,
            get_plan_with_curriculum,
            list_plans,
            update_plan,
            delete_plan,
            restore_plan,
            create_plan_day,
            update_plan_day,
            delete_plan_day,
            restore_plan_day,
            reorder_plan_days,
            create_plan_task,
            update_plan_task,
            delete_plan_task,
            restore_plan_task,
            reorder_plan_tasks,
            create_plan_task_resource,
            update_plan_task_resource,
            delete_plan_task_resource,
            restore_plan_task_resource,
            reorder_plan_task_resources,
            list_plan_activity,
            enroll_in_plan,
            pause_enrollment,
            resume_enrollment,
            complete_enrollment,
            abandon_enrollment,
            start_plan_day_session,
            jump_to_plan_day,
            revisit_plan_day,
            repeat_current_day,
            close_plan_day_session,
            list_active_plan_sessions,
            list_plan_enrollments,
            list_enrollment_sessions,
            get_plan_session_detail,
            set_plan_task_status,
            preview_plan_import,
            import_plan,
            export_plan_json,
            export_plan_csv,
            get_daily_review,
            list_daily_reviews,
            upsert_daily_review,
            delete_daily_review,
            list_review_notes,
            create_review_note,
            link_note_to_review,
            unlink_note_from_review,
            list_history_entries,
        ])
        .events(collect_events![DataChanged])
}

fn updater_enabled(config: Option<&serde_json::Value>, dev: bool) -> Result<bool, &'static str> {
    let configured = config
        .and_then(|value| value.get("pubkey"))
        .and_then(|key| key.as_str())
        .is_some_and(|key| !key.trim().is_empty());
    if configured || dev {
        Ok(configured)
    } else {
        Err("Configure plugins.updater.pubkey before building a release (see docs/UPDATES.md)")
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    builder
        .export(Typescript::default(), "../src/lib/bindings.ts")
        .expect("Failed to export TypeScript bindings");

    let context = tauri::generate_context!();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init());
    let app = if !matches!(
        context.config().bundle.create_updater_artifacts,
        tauri::utils::config::Updater::Bool(false)
    ) && updater_enabled(context.config().plugins.0.get("updater"), tauri::is_dev())
        .expect("updater configuration")
    {
        app.plugin(tauri_plugin_updater::Builder::new().build())
    } else {
        app
    };
    app.invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("resolve macOS app_data_dir");
            let state = AppState::initialize(&app_data_dir)
                .expect("initialize Morrow database and application state");
            let scheduled_backup_service = Arc::clone(&state.backup_service);
            app.manage(state);

            std::thread::spawn(move || {
                if let Err(err) = scheduled_backup_service.run_scheduled_backup_if_due() {
                    eprintln!("Scheduled backup check failed on launch: {err}");
                }
            });

            Ok(())
        })
        .run(context)
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updater_is_optional_in_dev_and_requires_a_key_for_release() {
        let unsigned = serde_json::json!({ "endpoints": [] });
        assert_eq!(updater_enabled(Some(&unsigned), true), Ok(false));
        assert!(updater_enabled(Some(&unsigned), false).is_err());
        let configured = serde_json::json!({ "pubkey": "test-public-key" });
        for dev in [true, false] {
            assert_eq!(updater_enabled(Some(&configured), dev), Ok(true));
        }
    }

    #[test]
    fn export_typescript_bindings() {
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let out_path = manifest_dir.join("../src/lib/bindings.ts");
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).expect("create src/lib dir");
        }
        specta_builder()
            .export(Typescript::default(), out_path)
            .expect("export TypeScript bindings");
    }
}
