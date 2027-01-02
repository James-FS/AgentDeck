use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::{Builder, Event, collect_commands, collect_events};
mod extensions;
use extensions::*;
mod project_documents;
pub(crate) use project_documents::DocumentSelectionState;
use project_documents::*;

#[derive(Deserialize, Type)]
struct Request {
    version: u32,
}
#[derive(Serialize, Type)]
struct Status {
    name: String,
}
#[derive(Serialize, Type)]
enum ProbeError {
    UnsupportedVersion,
}

#[derive(Serialize, Deserialize, Type, Clone, Event)]
pub(crate) struct ResourcesChanged {
    pub source: String,
}

#[tauri::command]
fn probe(request: Request) -> Result<Status, ProbeError> {
    if request.version != 1 {
        return Err(ProbeError::UnsupportedVersion);
    }
    Ok(Status {
        name: "AgentDeck P0".into(),
    })
}

pub fn bindings() -> Builder<tauri::Wry> {
    Builder::new()
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
        .commands(collect_commands![
            probe,
            manage_extension,
            crate::extensions::news::news_panel,
            crate::extensions::news::news_request,
            overlay_source,
            overlay_summary,
            configure_overlay,
            overlay_pointer,
            check_app_update,
            preview_app_update,
            confirm_app_update,
            export_data_package,
            export_preferences_package,
            preview_data_import,
            confirm_data_import,
            get_desktop_state,
            set_collection_paused,
            set_autostart,
            get_overview_summary,
            get_overview_quotas,
            get_tray_summary,
            global_search,
            set_tray_language,
            refresh_all,
            request_exit,
            open_main_window,
            refresh_usage,
            import_local_usage,
            get_usage_summary,
            get_trend_models,
            get_client_usage_summary,
            get_trend_clients,
            list_sessions,
            get_session,
            list_session_performance,
            get_recent_performance,
            get_live_monitor,
            show_monitor,
            configure_panel,
            clear_usage_range,
            get_quota,
            set_quota_authorization,
            refresh_quota,
            batch_set_binding_enabled,
            batch_set_authored,
            batch_import_native,
            batch_distribute,
            preview_github_import,
            import_github_candidate,
            preview_library_update,
            apply_library_update,
            save_mcp_template,
            get_mcp_template,
            preview_mcp_template_distribution,
            distribute_mcp_template,
            preview_remove_mcp_distribution,
            remove_mcp_distribution,
            plugin_native_capabilities,
            list_native_plugin_targets,
            preview_native_plugin_action,
            apply_native_plugin_action,
            list_library,
            register_library_root,
            inspect_import,
            register_folder,
            forget_folder,
            copy_folder,
            undo_import,
            choose_directory,
            import_resource,
            import_native_resource,
            create_library_skill,
            distribute_resource,
            remove_distribution,
            delete_library_item,
            convert_native_to_managed,
            trash_native_resource,
            check_health,
            repair_distribution,
            save_resource,
            binding_version,
            validate_mcp_config,
            read_mcp_config_meta,
            save_mcp_server,
            config_concurrency_token,
            set_binding_enabled,
            list_operations,
            preview_restore,
            restore_backup,
            list_agents,
            refresh_skills,
            rebuild_skills,
            register_agent,
            register_project,
            list_projects,
            list_project_documents,
            count_project_documents,
            choose_project_documents,
            confirm_project_documents,
            relocate_project_document,
            update_project_document,
            unbind_project_document,
            read_project_document,
            read_document_recovery,
            preview_document_change,
            save_project_document,
            list_instruction_templates,
            get_instruction_template,
            save_instruction_template,
            compose_instruction_templates,
            unlink_document_templates,
            preview_agent_profile,
            inspect_instructions,
            read_instruction,
            list_inventory,
            get_inventory_entry,
            list_resources,
            get_resource,
            preview_skill,
            search_skill_bodies,
            unregister,
            compare_resources,
            set_preference
        ])
        .events(collect_events![
            ResourcesChanged,
            ScanProgress,
            UsageUpdated,
            QuotaUpdated,
            DesktopAction,
            DesktopStateChanged
        ])
}
use crate::resources::{
    self, Agent, Client, Detail, Failure, Filter, IndexError, Page, Registration, reference,
};
use tauri::Manager;

fn index(app: &tauri::AppHandle) -> Result<rusqlite::Connection, Failure> {
    open_index(app).map_err(|e| e.at("skills.db"))
}
pub(crate) fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, IndexError> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("AGENTDECK_TEST_ROOT") {
        return Ok(dir.into());
    }
    app.path()
        .app_local_data_dir()
        .map_err(|_| IndexError::Database)
}
pub(crate) fn open_index(app: &tauri::AppHandle) -> Result<rusqlite::Connection, IndexError> {
    let dir = data_dir(app)?;
    Ok(crate::storage::open(&dir.join("skills.db"))?)
}
pub(crate) fn refresh(
    app: &tauri::AppHandle,
    custom: Option<Registration>,
) -> Result<Vec<Agent>, Failure> {
    let mut db = index(app)?;
    let (home, environment) = roots(app)?;
    resources::rescan(
        &mut db,
        home,
        environment,
        custom,
        resources::ScanMode::Refresh,
    )
}
pub(crate) fn roots(
    app: &tauri::AppHandle,
) -> Result<(std::path::PathBuf, Option<std::path::PathBuf>), Failure> {
    let environment = std::env::var_os("CODEX_HOME").map(std::path::PathBuf::from);
    let home = app
        .path()
        .home_dir()
        .map_err(|_| IndexError::InvalidRoot.at("~/.codex"))?;
    #[cfg(debug_assertions)]
    let (home, environment) = match std::env::var_os("AGENTDECK_TEST_ROOT") {
        Some(root) => (std::path::PathBuf::from(root), None),
        None => (home, environment),
    };
    Ok((home, environment))
}
#[tauri::command]
async fn list_agents(app: tauri::AppHandle) -> Result<Vec<Agent>, Failure> {
    let (home, environment) = roots(&app)?;
    resources::initialize(&mut index(&app)?, home, environment)
}
#[tauri::command]
async fn refresh_skills(app: tauri::AppHandle) -> Result<Vec<Agent>, Failure> {
    let agents = refresh(&app, None).inspect_err(|e| desktop::scan_failed(&app, e))?;
    desktop::scan_completed(&app, "manual".into());
    Ok(agents)
}
#[tauri::command]
async fn rebuild_skills(app: tauri::AppHandle) -> Result<Vec<Agent>, Failure> {
    let mut db = index(&app)?;
    let (home, environment) = roots(&app)?;
    let agents = resources::rescan(
        &mut db,
        home,
        environment,
        None,
        resources::ScanMode::Rebuild,
    )
    .inspect_err(|e| desktop::scan_failed(&app, e))?;
    desktop::scan_completed(&app, "rebuild".into());
    Ok(agents)
}
#[tauri::command]
async fn register_agent(
    app: tauri::AppHandle,
    client: Client,
    root: String,
) -> Result<Vec<Agent>, Failure> {
    let agents = refresh(
        &app,
        Some(Registration {
            client,
            root: root.into(),
        }),
    )?;
    desktop::scan_completed(&app, "registration".into());
    Ok(agents)
}
#[tauri::command]
async fn list_resources(app: tauri::AppHandle, filter: Filter) -> Result<Page, Failure> {
    resources::list(&index(&app)?, filter).map_err(|e| e.at("skills.db / list_resources"))
}
#[tauri::command]
async fn preview_skill(
    app: tauri::AppHandle,
    id: String,
    expected_version: String,
) -> Result<resources::SkillPreview, Failure> {
    resources::preview(&index(&app)?, &id, &expected_version).map_err(|e| e.at(reference(&id)))
}
#[tauri::command]
async fn search_skill_bodies(
    app: tauri::AppHandle,
    filter: Filter,
) -> Result<resources::search::SkillBodyPage, Failure> {
    resources::search::bodies(&index(&app)?, filter).map_err(|e| e.at("search_skill_bodies"))
}

#[tauri::command]
async fn unregister(
    app: tauri::AppHandle,
    target: resources::RegistrationChange,
) -> Result<(), Failure> {
    resources::unregister(&mut index(&app)?, target)?;
    desktop::resource_event(&app, "registration".into());
    desktop::rewatch(&app);
    Ok(())
}
#[tauri::command]
async fn get_resource(app: tauri::AppHandle, id: String) -> Result<Detail, Failure> {
    resources::detail(&index(&app)?, &id).map_err(|e| e.at(format!("Skill {}", reference(&id))))
}
#[tauri::command]
async fn set_preference(
    app: tauri::AppHandle,
    id: String,
    favorite: bool,
    authored: bool,
) -> Result<(), Failure> {
    resources::preference(&index(&app)?, &id, favorite, authored)
        .map_err(|e| e.at(format!("Skill {}", reference(&id))))
}

use crate::resources::inventory;
#[tauri::command]
async fn list_inventory(
    app: tauri::AppHandle,
    query: inventory::Query,
) -> Result<inventory::InventoryPage, Failure> {
    inventory::list(&index(&app)?, query).map_err(|e| e.at("skills.db / list_inventory"))
}
#[tauri::command]
async fn get_inventory_entry(
    app: tauri::AppHandle,
    binding_id: String,
) -> Result<inventory::InventoryDetail, Failure> {
    inventory::detail(&index(&app)?, &binding_id).map_err(|e| e.at(reference(&binding_id)))
}

#[tauri::command]
async fn register_project(
    app: tauri::AppHandle,
    root: String,
) -> Result<inventory::Project, Failure> {
    let project = resources::register_project(&mut index(&app)?, std::path::Path::new(&root))?;
    desktop::resource_event(&app, "registration".into());
    desktop::rewatch(&app);
    Ok(project)
}

#[tauri::command]
async fn list_projects(app: tauri::AppHandle) -> Result<Vec<inventory::Project>, Failure> {
    inventory::projects(&index(&app)?).map_err(|e| e.at("list_projects"))
}

#[tauri::command]
async fn preview_agent_profile(
    app: tauri::AppHandle,
    project_id: String,
    instance_id: String,
    requirements: Vec<inventory::ProfileRequirement>,
    template: Option<inventory::ProfileTemplateRequirement>,
) -> Result<inventory::ConfigurationProfile, Failure> {
    inventory::preview_profile(
        &index(&app)?,
        &project_id,
        &instance_id,
        requirements,
        template,
    )
    .map_err(|error| error.at("preview_agent_profile"))
}

use crate::agents::instructions;

#[tauri::command]
async fn inspect_instructions(
    app: tauri::AppHandle,
    query: instructions::InstructionQuery,
) -> Result<instructions::InstructionScan, Failure> {
    instructions::scan(&index(&app)?, &query).map_err(|error| error.at("inspect_instructions"))
}

#[tauri::command]
async fn read_instruction(
    app: tauri::AppHandle,
    query: instructions::InstructionQuery,
    id: String,
) -> Result<resources::documents::DocumentText, Failure> {
    instructions::read(&index(&app)?, &query, &id).map_err(|error| error.at("read_instruction"))
}

#[tauri::command]
async fn compare_resources(
    app: tauri::AppHandle,
    left_id: String,
    right_id: String,
) -> Result<resources::compare::Comparison, resources::compare::CompareError> {
    let db = open_index(&app).map_err(resources::compare::CompareError::Index)?;
    resources::compare::compare(&db, &left_id, &right_id)
}

use crate::resources::write::{self, Change, Error, JournalEntry, Preview};
#[tauri::command]
async fn save_resource(
    app: tauri::AppHandle,
    resource_id: String,
    expected_version: String,
    content: String,
) -> Result<String, Error> {
    let mut db = open_index(&app).map_err(|_| Error::Database)?;
    write::apply(
        &mut db,
        &resource_id,
        &expected_version,
        Change::Save(&content),
    )
}
#[tauri::command]
async fn set_binding_enabled(
    app: tauri::AppHandle,
    binding_id: String,
    expected_version: String,
    enabled: bool,
) -> Result<String, Error> {
    let mut db = open_index(&app).map_err(|_| Error::Database)?;
    write::apply(
        &mut db,
        &binding_id,
        &expected_version,
        Change::Toggle(enabled),
    )
}
#[tauri::command]
async fn restore_backup(
    app: tauri::AppHandle,
    operation_id: String,
    expected_current_version: String,
    force: bool,
) -> Result<String, Error> {
    let mut db = open_index(&app).map_err(|_| Error::Database)?;
    write::apply(
        &mut db,
        &operation_id,
        &expected_current_version,
        Change::Restore(force),
    )
}
#[tauri::command]
async fn list_operations(
    app: tauri::AppHandle,
    target_id: Option<String>,
    offset: u32,
) -> Result<Vec<JournalEntry>, Error> {
    let db = open_index(&app).map_err(|_| Error::Database)?;
    write::list(&db, target_id.as_deref(), offset)
}
#[tauri::command]
async fn preview_restore(app: tauri::AppHandle, operation_id: String) -> Result<Preview, Error> {
    let db = open_index(&app).map_err(|_| Error::Database)?;
    write::preview(&db, &operation_id)
}

#[tauri::command]
async fn binding_version(app: tauri::AppHandle, binding_id: String) -> Result<String, Error> {
    write::binding_version(&open_index(&app).map_err(|_| Error::Database)?, &binding_id)
}

use crate::resources::mcp_write::{self, Edit, Issue, McpFormat, Meta};
#[tauri::command]
async fn validate_mcp_config(format: McpFormat, content: String) -> Vec<Issue> {
    mcp_write::validate(format, &content)
}
#[tauri::command]
async fn read_mcp_config_meta(app: tauri::AppHandle, binding_id: String) -> Result<Meta, Error> {
    write::meta(&open_index(&app).map_err(|_| Error::Database)?, &binding_id)
}
#[tauri::command]
async fn config_concurrency_token(
    app: tauri::AppHandle,
    operation_id: String,
) -> Result<String, Error> {
    write::config_token(
        &open_index(&app).map_err(|_| Error::Database)?,
        &operation_id,
    )
}
#[tauri::command]
async fn save_mcp_server(
    app: tauri::AppHandle,
    binding_id: String,
    expected_token: String,
    edit: Edit,
) -> Result<String, Error> {
    let mut db = open_index(&app).map_err(|_| Error::Database)?;
    write::apply(&mut db, &binding_id, &expected_token, Change::Mcp(&edit))
}

use crate::{
    library::{
        self, ConflictMode, HealthIssue, Library, LibraryError, LibraryItem, LinkResult,
        RepairAction,
    },
    resources::Scope,
};
use std::path::PathBuf;
#[tauri::command]
async fn list_library(app: tauri::AppHandle) -> Result<Library, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::list(&db)
}
#[tauri::command]
async fn register_folder(app: tauri::AppHandle, path: PathBuf) -> Result<(), LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::register_folder(&db, &path)
}
#[tauri::command]
async fn forget_folder(app: tauri::AppHandle, id: String) -> Result<(), LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::forget_folder(&db, &id)
}
#[tauri::command]
async fn copy_folder(app: tauri::AppHandle, id: String) -> Result<LibraryItem, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |tx| library::copy_folder(tx, &id))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn undo_import(app: tauri::AppHandle, id: String) -> Result<(), LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |tx| library::undo_import(tx, &id))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn inspect_import(path: PathBuf) -> Result<library::LocalImport, LibraryError> {
    library::inspect_import(&path)
}

#[tauri::command]
fn choose_directory(window: tauri::Window) -> Result<Option<String>, Failure> {
    #[cfg(windows)]
    {
        pick_paths(window, Picker::Directory)
            .map(|mut paths| paths.pop())
            .map_err(|e| IndexError::ReadFailed.at(format!("IFileOpenDialog {}", e.code())))
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err(IndexError::UnsupportedClient.at("IFileOpenDialog"))
    }
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum Picker {
    Directory,
    Markdown { multiple: bool },
}

#[cfg(windows)]
fn pick_paths(window: tauri::Window, picker: Picker) -> windows::core::Result<Vec<String>> {
    use windows::Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT,
            FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
            FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
        },
    };
    // Synchronous Tauri command runs on the WebView STA. Keep the owner alive
    // through Show and free the shell-allocated buffer even on invalid UTF-16.
    let owner = window
        .hwnd()
        .map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_HANDLE))?;
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let options =
            dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT;
        match picker {
            Picker::Directory => dialog.SetOptions(options | FOS_PICKFOLDERS)?,
            Picker::Markdown { multiple } => {
                dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: windows::core::w!("Markdown"),
                    pszSpec: windows::core::w!("*.md;*.markdown"),
                }])?;
                let options = options | FOS_FILEMUSTEXIST;
                dialog.SetOptions(if multiple {
                    options | FOS_ALLOWMULTISELECT
                } else {
                    options
                })?;
            }
        }
        if let Err(e) = dialog.Show(Some(owner)) {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                return Ok(Vec::new());
            }
            return Err(e);
        }
        let file_path = |item: windows::Win32::UI::Shell::IShellItem| {
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let value = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            value.map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG))
        };
        if matches!(picker, Picker::Directory) {
            return Ok(vec![file_path(dialog.GetResult()?)?]);
        }
        let results = dialog.GetResults()?;
        (0..results.GetCount()?)
            .map(|index| file_path(results.GetItemAt(index)?))
            .collect()
    }
}

#[tauri::command]
async fn register_library_root(app: tauri::AppHandle, path: PathBuf) -> Result<(), LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::register(db, &path))?;
    desktop::library_created(&app);
    Ok(())
}
#[tauri::command]
async fn import_resource(
    app: tauri::AppHandle,
    path: PathBuf,
) -> Result<LibraryItem, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::import(db, &path))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn create_library_skill(
    app: tauri::AppHandle,
    name: String,
) -> Result<LibraryItem, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::create(db, &name))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn distribute_resource(
    app: tauri::AppHandle,
    library_item_id: String,
    instance_id: String,
    scope: Scope,
    conflict_mode: ConflictMode,
) -> Result<LinkResult, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| {
        library::distribute(db, &library_item_id, &instance_id, scope, conflict_mode)
    })
    .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn remove_distribution(
    app: tauri::AppHandle,
    distribution_id: String,
) -> Result<(), LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::remove(db, &distribution_id))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn delete_library_item(
    app: tauri::AppHandle,
    library_item_id: String,
) -> Result<(), LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::delete(db, &library_item_id))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn convert_native_to_managed(
    app: tauri::AppHandle,
    target_id: String,
    confirm: bool,
) -> Result<LinkResult, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::convert(db, &target_id, confirm))
        .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn trash_native_resource(
    app: tauri::AppHandle,
    target_id: String,
) -> Result<(), LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::trash(db, &target_id))
}
#[tauri::command]
async fn check_health(app: tauri::AppHandle) -> Result<Vec<HealthIssue>, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::health(&db)
}
#[tauri::command]
async fn repair_distribution(
    app: tauri::AppHandle,
    distribution_id: String,
    action: RepairAction,
) -> Result<(), LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::repair(db, &distribution_id, action))
        .inspect(|_| desktop::library_created(&app))
}

#[tauri::command]
async fn import_native_resource(
    app: tauri::AppHandle,
    target_id: String,
) -> Result<LibraryItem, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    library::mutate(&mut db, |db| library::import_native(db, &target_id))
        .inspect(|_| desktop::library_created(&app))
}

use library::{
    batch::{self, BatchItemResult, DistributionRequest, ToggleRequest},
    github::{self, GithubCandidate, ImportPreview, UpdatePreview},
    mcp_template::{self, McpTemplate, RemovalPreview, TemplateError, TemplatePreview},
    plugins_native::{
        self, NativePlan, NativeRequest, NativeResult, NativeTarget, PluginCapabilities,
    },
};
#[tauri::command]
async fn batch_set_binding_enabled(
    app: tauri::AppHandle,
    items: Vec<ToggleRequest>,
) -> Result<Vec<BatchItemResult>, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    Ok(batch::toggle(&mut db, items))
}
#[tauri::command]
async fn batch_set_authored(
    app: tauri::AppHandle,
    target_ids: Vec<String>,
    authored: bool,
) -> Result<Vec<BatchItemResult>, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    Ok(batch::authored(&db, target_ids, authored))
}
#[tauri::command]
async fn batch_import_native(
    app: tauri::AppHandle,
    target_ids: Vec<String>,
) -> Result<Vec<BatchItemResult>, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    let results = batch::import(&mut db, target_ids);
    if results
        .iter()
        .any(|r| r.status == batch::BatchStatus::Succeeded)
    {
        desktop::library_created(&app)
    }
    Ok(results)
}
#[tauri::command]
async fn batch_distribute(
    app: tauri::AppHandle,
    items: Vec<DistributionRequest>,
) -> Result<Vec<BatchItemResult>, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    let results = batch::distribute_many(&mut db, items);
    if results
        .iter()
        .any(|r| r.status == batch::BatchStatus::Succeeded)
    {
        desktop::library_created(&app)
    }
    Ok(results)
}
fn github_network_allowed() -> bool {
    !(cfg!(debug_assertions) && std::env::var_os("AGENTDECK_TEST_ROOT").is_some())
}

#[tauri::command]
async fn preview_github_import(candidate: GithubCandidate) -> Result<ImportPreview, LibraryError> {
    tauri::async_runtime::spawn_blocking(move || {
        let candidate = github::prepare(&candidate, github_network_allowed(), true)?;
        github::preview(&candidate)
    })
    .await
    .map_err(|_| LibraryError::GithubTaskFailed)?
}
#[tauri::command]
async fn import_github_candidate(
    app: tauri::AppHandle,
    candidate: GithubCandidate,
    expected_version: String,
) -> Result<LibraryItem, LibraryError> {
    tauri::async_runtime::spawn_blocking(move || {
        let candidate = github::prepare(&candidate, github_network_allowed(), false)?;
        let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
        github::import(&mut db, &candidate, &expected_version)
            .inspect(|_| desktop::library_created(&app))
    })
    .await
    .map_err(|_| LibraryError::GithubTaskFailed)?
}
#[tauri::command]
async fn preview_library_update(
    app: tauri::AppHandle,
    library_item_id: String,
    candidate: GithubCandidate,
) -> Result<UpdatePreview, LibraryError> {
    tauri::async_runtime::spawn_blocking(move || {
        let candidate = github::prepare(&candidate, github_network_allowed(), true)?;
        let db = open_index(&app).map_err(|_| LibraryError::Database)?;
        github::update_preview(&db, &library_item_id, &candidate)
    })
    .await
    .map_err(|_| LibraryError::GithubTaskFailed)?
}
#[tauri::command]
async fn apply_library_update(
    app: tauri::AppHandle,
    candidate: GithubCandidate,
    preview: UpdatePreview,
    confirm: bool,
) -> Result<String, LibraryError> {
    if !confirm {
        return Err(LibraryError::ConfirmationRequired);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let candidate = github::prepare(&candidate, github_network_allowed(), false)?;
        let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
        github::apply(&mut db, &candidate, &preview, confirm)
            .inspect(|_| desktop::library_created(&app))
    })
    .await
    .map_err(|_| LibraryError::GithubTaskFailed)?
}
#[tauri::command]
async fn save_mcp_template(
    app: tauri::AppHandle,
    template_id: Option<String>,
    expected_version: Option<String>,
    template: McpTemplate,
) -> Result<LibraryItem, LibraryError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    mcp_template::save(
        &mut db,
        template_id.as_deref(),
        expected_version.as_deref(),
        template,
    )
    .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn get_mcp_template(
    app: tauri::AppHandle,
    template_id: String,
) -> Result<McpTemplate, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    mcp_template::load(&db, &template_id)
}
#[tauri::command]
async fn preview_mcp_template_distribution(
    app: tauri::AppHandle,
    template_id: String,
    instance_id: String,
    scope: Scope,
) -> Result<TemplatePreview, TemplateError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    mcp_template::preview(&db, &template_id, &instance_id, scope)
}
#[tauri::command]
async fn distribute_mcp_template(
    app: tauri::AppHandle,
    template_id: String,
    instance_id: String,
    scope: Scope,
    template_version: String,
    expected_token: String,
    confirm: bool,
) -> Result<String, TemplateError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    mcp_template::distribute(
        &mut db,
        &template_id,
        &instance_id,
        scope,
        &template_version,
        &expected_token,
        confirm,
    )
    .inspect(|_| desktop::library_created(&app))
}
#[tauri::command]
async fn preview_remove_mcp_distribution(
    app: tauri::AppHandle,
    distribution_id: String,
) -> Result<RemovalPreview, TemplateError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    mcp_template::preview_remove(&db, &distribution_id)
}

#[tauri::command]
async fn remove_mcp_distribution(
    app: tauri::AppHandle,
    distribution_id: String,
    expected_token: String,
) -> Result<String, TemplateError> {
    let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
    mcp_template::remove(&mut db, &distribution_id, &expected_token)
        .inspect(|_| desktop::library_created(&app))
}

#[tauri::command]
async fn plugin_native_capabilities(
    app: tauri::AppHandle,
    client: Client,
) -> Result<PluginCapabilities, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    plugins_native::capabilities(&db, client)
}

#[tauri::command]
async fn list_native_plugin_targets(
    app: tauri::AppHandle,
    instance_id: String,
) -> Result<Vec<NativeTarget>, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    plugins_native::list_targets(&db, &instance_id)
}

#[tauri::command]
async fn preview_native_plugin_action(
    app: tauri::AppHandle,
    request: NativeRequest,
) -> Result<NativePlan, LibraryError> {
    let db = open_index(&app).map_err(|_| LibraryError::Database)?;
    plugins_native::preview(&db, request)
}

#[tauri::command]
async fn apply_native_plugin_action(
    app: tauri::AppHandle,
    plan: NativePlan,
    confirm: bool,
) -> Result<NativeResult, LibraryError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = open_index(&app).map_err(|_| LibraryError::Database)?;
        plugins_native::apply(&mut db, &plan, confirm).inspect(|result| {
            if result.index_refreshed {
                desktop::rewatch(&app);
                desktop::resource_event(&app, "plugin".into());
            }
        })
    })
    .await
    .map_err(|_| LibraryError::RefreshFailed)?
}

use crate::{
    quota::{self, QuotaError, QuotaState},
    usage::{self, ClearScope, UsageDimension, UsageError, UsageGroup, UsageQuery},
};
#[tauri::command]
async fn get_usage_summary(
    app: tauri::AppHandle,
    query: UsageQuery,
) -> Result<Vec<UsageGroup>, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::groups(&db, query, None, None)
}
#[tauri::command]
async fn get_trend_models(
    app: tauri::AppHandle,
    query: UsageQuery,
) -> Result<Vec<usage::ModelBucket>, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::model_buckets(&db, query)
}

#[tauri::command]
async fn get_client_usage_summary(
    app: tauri::AppHandle,
    query: UsageQuery,
) -> Result<usage::ClientUsage, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::client_usage(&db, query)
}

#[tauri::command]
async fn get_trend_clients(
    app: tauri::AppHandle,
    query: UsageQuery,
) -> Result<Vec<usage::ClientBucket>, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::client_buckets(&db, query)
}

#[tauri::command]
async fn list_sessions(
    app: tauri::AppHandle,
    mut query: UsageQuery,
    offset: u32,
) -> Result<Vec<UsageGroup>, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    query.dimension = UsageDimension::Session;
    usage::groups(&db, query, Some(offset), None)
}
#[tauri::command]
async fn get_session(
    app: tauri::AppHandle,
    session_id: String,
) -> Result<Option<UsageGroup>, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::session(&db, session_id)
}
#[tauri::command]
async fn list_session_performance(
    app: tauri::AppHandle,
    session_id: String,
    query: Option<UsageQuery>,
    offset: u32,
) -> Result<usage::SessionPerformance, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::session_performance(&db, session_id, query, offset)
}
#[tauri::command]
async fn get_live_monitor(app: tauri::AppHandle) -> Result<usage::live::LiveMonitor, UsageError> {
    desktop::live_monitor(&app)
}

#[tauri::command]
async fn configure_panel(
    window: tauri::WebviewWindow,
    pinned: Option<bool>,
    mini: bool,
    scale: f64,
) -> Result<bool, DesktopError> {
    desktop::configure_panel(window, pinned, mini, scale)
}
#[tauri::command]
async fn show_monitor(app: tauri::AppHandle) -> Result<(), DesktopError> {
    desktop::show_monitor(&app)
}

#[tauri::command]
async fn get_recent_performance(
    app: tauri::AppHandle,
) -> Result<Option<usage::RecentPerformance>, UsageError> {
    let db = open_index(&app).map_err(|_| UsageError::Database)?;
    usage::recent_codex_performance(&db)
}
#[tauri::command]
async fn clear_usage_range(app: tauri::AppHandle, scope: ClearScope) -> Result<(), UsageError> {
    let mut db = open_index(&app).map_err(|_| UsageError::Database)?;
    let event = UsageUpdated {
        source: scope.source_key.clone().unwrap_or_else(|| "all".into()),
        records_changed: true,
        quota_changed: false,
        range_start: Some(scope.start_ms),
        range_end: Some(scope.end_ms),
    };
    usage::clear(&mut db, scope)?;
    if let Err(e) = event.emit(&app) {
        eprintln!("usage event: {e}")
    }
    Ok(())
}
#[tauri::command]
async fn get_quota(
    app: tauri::AppHandle,
    instance_id: String,
    account_id: Option<String>,
) -> Result<QuotaState, QuotaError> {
    let db = open_index(&app).map_err(|_| QuotaError::Database)?;
    quota::registered(&db, &instance_id)?;
    quota::get(&db, &instance_id, account_id.as_deref())
}
#[tauri::command]
async fn set_quota_authorization(
    app: tauri::AppHandle,
    instance_id: String,
    authorized: bool,
    api_key: Option<String>,
) -> Result<(), QuotaError> {
    let db = open_index(&app).map_err(|_| QuotaError::Database)?;
    quota::registered(&db, &instance_id)?;
    if let Some(plan) = quota::zcode::Plan::for_id(&instance_id) {
        let result = plan.set_authorization(&db, authorized, api_key);
        if (result.is_ok() || !authorized)
            && let Err(e) = (QuotaUpdated {
                instance_id,
                snapshot_at: None,
                status: "Unavailable".into(),
            })
            .emit(&app)
        {
            eprintln!("quota event: {e}");
        }
        return result;
    }
    quota::authorize(&db, &instance_id, authorized)
}
#[tauri::command]
async fn refresh_quota(
    app: tauri::AppHandle,
    instance_id: String,
    account_id: Option<String>,
) -> Result<QuotaState, QuotaError> {
    let db = open_index(&app).map_err(|_| QuotaError::Database)?;
    quota::registered(&db, &instance_id)?;
    let id = instance_id.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        if id == crate::agents::antigravity::SOURCE {
            quota::refresh(&db, &id, account_id.as_deref(), &quota::Antigravity)
        } else if let Some(plan) = quota::zcode::Plan::for_id(&id) {
            quota::refresh(&db, &id, account_id.as_deref(), &plan)
        } else {
            quota::refresh(&db, &id, account_id.as_deref(), &quota::Codex(&db))
        }
    })
    .await
    .map_err(|_| QuotaError::ProviderUnavailable)?;
    let event = match &result {
        Ok(state) => QuotaUpdated {
            instance_id,
            snapshot_at: state.snapshot.as_ref().map(|s| s.fetched_at_ms),
            status: state.status.label().into(),
        },
        Err(e) => QuotaUpdated {
            instance_id,
            snapshot_at: None,
            status: format!("{e:?}"),
        },
    };
    if let Err(e) = event.emit(&app) {
        eprintln!("quota event: {e}")
    }
    result
}
#[tauri::command]
async fn import_local_usage(
    app: tauri::AppHandle,
    source: usage::manual::LocalUsageSource,
    root: PathBuf,
) -> Result<usage::collect::RefreshUsage, UsageError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = open_index(&app).map_err(|_| UsageError::Database)?;
        let result = source.import(&mut db, &root);
        // A source is committed per file; refresh readers even after a late I/O error.
        if let Err(error) = (UsageUpdated {
            source: source.id().into(),
            records_changed: true,
            quota_changed: false,
            range_start: None,
            range_end: None,
        })
        .emit(&app)
        {
            eprintln!("usage event: {error}");
        }
        result
    })
    .await
    .map_err(|_| UsageError::ReadFailed)?
}

#[tauri::command]
async fn refresh_usage(
    app: tauri::AppHandle,
    full_rescan: bool,
) -> Result<usage::collect::RefreshUsage, UsageError> {
    desktop::collect(&app, full_rescan)
}

use crate::desktop::{
    self, DesktopAction, DesktopError, DesktopState, DesktopStateChanged, QuotaUpdated,
    ScanProgress, UsageUpdated,
    summary::{self, OverviewSummary, QuotaSummary, SearchHit},
};
#[tauri::command]
async fn get_desktop_state(app: tauri::AppHandle) -> DesktopState {
    desktop::state(&app)
}
#[tauri::command]
async fn set_collection_paused(
    app: tauri::AppHandle,
    paused: bool,
) -> Result<DesktopState, DesktopError> {
    desktop::pause(&app, paused)
}
#[tauri::command]
async fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<DesktopState, DesktopError> {
    desktop::startup(&app, enabled)
}
#[tauri::command]
async fn get_overview_summary(app: tauri::AppHandle) -> Result<OverviewSummary, DesktopError> {
    desktop::overview(&app)
}
#[tauri::command]
async fn get_overview_quotas(app: tauri::AppHandle) -> Result<Vec<QuotaSummary>, DesktopError> {
    let db = open_index(&app).map_err(|_| DesktopError::Database)?;
    let tx = db.unchecked_transaction()?;
    summary::quotas(&tx)
}
#[tauri::command]
async fn get_tray_summary(app: tauri::AppHandle) -> Result<OverviewSummary, DesktopError> {
    desktop::overview(&app)
}
#[tauri::command]
async fn set_tray_language(app: tauri::AppHandle, language: String) -> Result<(), DesktopError> {
    desktop::set_language(&app, &language)
}
#[tauri::command]
async fn global_search(
    app: tauri::AppHandle,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<SearchHit>, DesktopError> {
    let db = open_index(&app).map_err(|_| DesktopError::Database)?;
    summary::search(&db, &query, limit)
}
#[tauri::command]
async fn refresh_all(app: tauri::AppHandle) -> Result<(), DesktopError> {
    desktop::refresh(&app, true, true, "manual".into(), false)
}
#[tauri::command]
async fn request_exit(app: tauri::AppHandle) {
    app.exit(0)
}
/// Search and attention routes use this whitelist. Resolve target_kind and target_id in the destination view.
#[tauri::command]
async fn open_main_window(
    app: tauri::AppHandle,
    route: Option<String>,
) -> Result<(), DesktopError> {
    if let Some(r) = route.as_deref()
        && !matches!(
            r,
            "overview"
                | "skills"
                | "plugins"
                | "mcp"
                | "clients"
                | "projects"
                | "analytics"
                | "analytics#quota"
                | "settings#quota"
                | "monitor"
                | "sessions"
                | "history"
                | "settings"
        )
    {
        return Err(DesktopError::InvalidQuery);
    }
    desktop::open(&app, route)
}

use crate::{
    datapackage::{
        self, PackageApplied, PackageError, PackageExport, PackagePreview, PackageSettings,
    },
    update::{self, AppUpdatePreview, FixtureLayout, StagedUpdate, UpdateCheck, UpdateError},
};

#[tauri::command]
async fn check_app_update(app: tauri::AppHandle) -> Result<UpdateCheck, UpdateError> {
    #[cfg(windows)]
    if !cfg!(debug_assertions) {
        return tauri::async_runtime::spawn_blocking(move || {
            update::release::check(&app.package_info().version)
        })
        .await
        .map_err(|_| UpdateError::SourceIo)?;
    }
    update::check(update::isolated_root(&app), &app.package_info().version)
}
#[tauri::command]
async fn preview_app_update(app: tauri::AppHandle) -> Result<AppUpdatePreview, UpdateError> {
    #[cfg(windows)]
    if !cfg!(debug_assertions) {
        return tauri::async_runtime::spawn_blocking(move || {
            update::release::preview(&app.package_info().version)
        })
        .await
        .map_err(|_| UpdateError::SourceIo)?;
    }
    update::preview(
        &update::isolated_root(&app)?,
        &app.package_info().version,
        FixtureLayout::from_env()?,
    )
}
#[tauri::command]
async fn confirm_app_update(
    app: tauri::AppHandle,
    revision: String,
) -> Result<StagedUpdate, UpdateError> {
    #[cfg(windows)]
    if !cfg!(debug_assertions) {
        return tauri::async_runtime::spawn_blocking(move || {
            update::release::confirm(&app.package_info().version, &revision)
        })
        .await
        .map_err(|_| UpdateError::SourceIo)?;
    }
    update::stage(
        &update::isolated_root(&app)?,
        &app.package_info().version,
        &revision,
        FixtureLayout::from_env()?,
    )
}

#[tauri::command]
async fn export_data_package(
    app: tauri::AppHandle,
    settings: PackageSettings,
) -> Result<PackageExport, PackageError> {
    datapackage::export(
        &mut open_index(&app).map_err(|_| PackageError::Database)?,
        settings,
    )
}
#[tauri::command]
async fn export_preferences_package(
    app: tauri::AppHandle,
    settings: PackageSettings,
) -> Result<PackageExport, PackageError> {
    datapackage::export_selection(
        &mut open_index(&app).map_err(|_| PackageError::Database)?,
        settings,
        false,
    )
}
#[tauri::command]
async fn preview_data_import(
    app: tauri::AppHandle,
    json: String,
    current: PackageSettings,
) -> Result<PackagePreview, PackageError> {
    datapackage::preview(
        &mut open_index(&app).map_err(|_| PackageError::Database)?,
        &json,
        current,
    )
}
#[tauri::command]
async fn confirm_data_import(
    app: tauri::AppHandle,
    json: String,
    current: PackageSettings,
    revision: String,
) -> Result<PackageApplied, PackageError> {
    let result = datapackage::apply(
        &mut open_index(&app).map_err(|_| PackageError::Database)?,
        &data_dir(&app).map_err(|_| PackageError::Database)?,
        &json,
        current,
        &revision,
    )?;
    if result.restored != 0 {
        desktop::rewatch(&app);
    }
    desktop::resource_event(&app, "import".into());
    Ok(result)
}
