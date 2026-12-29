use super::{Failure, IndexError, index};
use crate::resources::documents::{
    self, DocumentProperties, DocumentText, ProjectDocument, SelectedDocument,
};
use serde::Serialize;
use specta::Type;
use std::sync::Mutex;

#[derive(Clone, Serialize, Type)]
pub(super) struct DocumentSelection {
    token: String,
    documents: Vec<SelectedDocument>,
}

#[derive(Default)]
pub(crate) struct DocumentSelectionState(Mutex<Option<(String, DocumentSelection)>>);

impl DocumentSelectionState {
    fn take(&self, project: &str, token: &str) -> Result<Vec<SelectedDocument>, Failure> {
        let mut pending = self.0.lock().unwrap();
        if !pending
            .as_ref()
            .is_some_and(|(id, selection)| id == project && selection.token == token)
        {
            return Err(IndexError::DocumentChanged.at("selection"));
        }
        Ok(pending.take().unwrap().1.documents)
    }
}

#[tauri::command]
pub(super) async fn list_project_documents(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<ProjectDocument>, Failure> {
    documents::list(&index(&app)?, &project_id).map_err(|error| error.at("list_project_documents"))
}

#[tauri::command]
pub(super) async fn count_project_documents(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<u32, Failure> {
    documents::count(&index(&app)?, &project_id)
        .map_err(|error| error.at("count_project_documents"))
}

#[tauri::command]
pub(super) fn choose_project_documents(
    window: tauri::Window,
    app: tauri::AppHandle,
    state: tauri::State<'_, DocumentSelectionState>,
    project_id: String,
    multiple: bool,
) -> Result<Option<DocumentSelection>, Failure> {
    #[cfg(windows)]
    {
        use ring::rand::{SecureRandom, SystemRandom};
        let paths =
            super::pick_paths(window, super::Picker::Markdown { multiple }).map_err(|error| {
                IndexError::ReadFailed.at(format!("IFileOpenDialog {}", error.code()))
            })?;
        if paths.is_empty() {
            return Ok(None);
        }
        let documents = documents::select(
            &index(&app)?,
            &project_id,
            &paths.into_iter().map(Into::into).collect::<Vec<_>>(),
        )
        .map_err(|error| error.at("choose_project_documents"))?;
        let mut nonce = [0; 16];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| IndexError::ReadFailed.at("selection"))?;
        let selection = DocumentSelection {
            token: crate::resources::digest(&nonce),
            documents,
        };
        *state.0.lock().unwrap() = Some((project_id, selection.clone()));
        Ok(Some(selection))
    }
    #[cfg(not(windows))]
    {
        let _ = (window, app, state, project_id, multiple);
        Err(IndexError::UnsupportedClient.at("IFileOpenDialog"))
    }
}

#[tauri::command]
pub(super) async fn confirm_project_documents(
    app: tauri::AppHandle,
    state: tauri::State<'_, DocumentSelectionState>,
    project_id: String,
    token: String,
    properties: Vec<DocumentProperties>,
) -> Result<Vec<String>, Failure> {
    let selection = state.take(&project_id, &token)?;
    documents::bind(&mut index(&app)?, &project_id, &selection, &properties)
        .map_err(|error| error.at("confirm_project_documents"))
}

#[tauri::command]
pub(super) async fn relocate_project_document(
    app: tauri::AppHandle,
    state: tauri::State<'_, DocumentSelectionState>,
    project_id: String,
    id: String,
    token: String,
) -> Result<(), Failure> {
    let selection = state.take(&project_id, &token)?;
    let [entry] = selection.as_slice() else {
        return Err(IndexError::InvalidConfig.at("relocate_project_document"));
    };
    documents::relocate(&mut index(&app)?, &project_id, &id, entry)
        .map_err(|error| error.at("relocate_project_document"))
}

#[tauri::command]
pub(super) async fn update_project_document(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    properties: DocumentProperties,
) -> Result<(), Failure> {
    documents::update(&index(&app)?, &project_id, &id, &properties)
        .map_err(|error| error.at("update_project_document"))
}

#[tauri::command]
pub(super) async fn unbind_project_document(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
) -> Result<(), Failure> {
    documents::unbind(&index(&app)?, &project_id, &id)
        .map_err(|error| error.at("unbind_project_document"))
}

#[tauri::command]
pub(super) async fn read_project_document(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
) -> Result<DocumentText, Failure> {
    documents::read(&index(&app)?, &project_id, &id)
        .map_err(|error| error.at("read_project_document"))
}

use crate::resources::{instruction_templates as templates, write};

#[tauri::command]
pub(super) async fn read_document_recovery(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    backup_id: String,
) -> Result<String, write::Error> {
    let db = super::open_index(&app).map_err(|_| write::Error::Database)?;
    write::read_document_recovery(&db, &project_id, &id, &backup_id)
}

#[tauri::command]
pub(super) async fn preview_document_change(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    version: String,
    draft: String,
    application: Option<templates::TemplateApplication>,
) -> Result<write::DocumentChangePreview, write::Error> {
    let db = super::open_index(&app).map_err(|_| write::Error::Database)?;
    write::preview_document(
        &db,
        &project_id,
        &id,
        &version,
        &draft,
        application.as_ref(),
    )
}

#[tauri::command]
pub(super) async fn save_project_document(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
    version: String,
    draft: String,
    confirmation: String,
    application: Option<templates::TemplateApplication>,
) -> Result<String, write::Error> {
    let mut db = super::open_index(&app).map_err(|_| write::Error::Database)?;
    let operation = write::apply(
        &mut db,
        &id,
        &version,
        write::Change::Document {
            project_id: &project_id,
            draft: &draft,
            confirmation: &confirmation,
            application: application.as_ref(),
        },
    )?;
    crate::desktop::resource_event(&app, "documents".into());
    Ok(operation)
}

#[tauri::command]
pub(super) async fn list_instruction_templates(
    app: tauri::AppHandle,
) -> Result<Vec<templates::InstructionTemplateSummary>, Failure> {
    templates::list(&index(&app)?).map_err(|error| error.at("list_instruction_templates"))
}

#[tauri::command]
pub(super) async fn get_instruction_template(
    app: tauri::AppHandle,
    id: String,
) -> Result<templates::InstructionTemplate, Failure> {
    templates::get(&index(&app)?, &id).map_err(|error| error.at("get_instruction_template"))
}

#[tauri::command]
pub(super) async fn save_instruction_template(
    app: tauri::AppHandle,
    existing: Option<templates::TemplateVersion>,
    draft: templates::InstructionTemplateDraft,
) -> Result<templates::InstructionTemplateSummary, Failure> {
    templates::save(&mut index(&app)?, existing.as_ref(), &draft)
        .map_err(|error| error.at("save_instruction_template"))
}

#[tauri::command]
pub(super) async fn compose_instruction_templates(
    app: tauri::AppHandle,
    ids: Vec<String>,
) -> Result<templates::TemplateComposition, Failure> {
    templates::compose(&index(&app)?, &ids)
        .map_err(|error| error.at("compose_instruction_templates"))
}

#[tauri::command]
pub(super) async fn unlink_document_templates(
    app: tauri::AppHandle,
    project_id: String,
    id: String,
) -> Result<(), Failure> {
    templates::unlink(&index(&app)?, &project_id, &id)
        .map_err(|error| error.at("unlink_document_templates"))
}
