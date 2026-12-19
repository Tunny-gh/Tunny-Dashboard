use crate::state::types::{
    CsvImportSettings, GhOptDialogState, ProcessDefBuilderState, ProcessOptDialogState,
};
use crate::ui::widgets::report_modal::ReportDialogState;

/// Dialogs belong to the window and stay open across Study updates. File > New closes them.
#[derive(Default)]
pub struct DialogStates {
    /// The CSV Study is activated only after the user confirms these settings.
    pub csv_import_settings: Option<CsvImportSettings>,
    pub new_confirm_open: bool,
    /// An empty string means the URL dialog is open with no input yet.
    pub db_url_dialog: Option<String>,
    pub report_dialog: Option<ReportDialogState>,
    pub gh_opt_dialog: Option<GhOptDialogState>,
    pub process_opt_dialog: Option<ProcessOptDialogState>,
    pub process_def_builder: Option<ProcessDefBuilderState>,
}
