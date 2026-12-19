use super::artifacts::{ArtifactEntry, ArtifactFileType};

pub(crate) fn preview_button(ui: &mut egui::Ui, entry: &ArtifactEntry) -> bool {
    use ArtifactFileType::*;
    let kind = entry.file_type();
    let table = matches!(kind, Csv | JsonLines);
    let dedicated = matches!(kind, Stl | Obj);
    if ui
        .small_button(if table || dedicated {
            "Preview"
        } else {
            "Open"
        })
        .clicked()
    {
        if table {
            return true;
        }
        if dedicated {
            if let Err(error) = launch(entry) {
                show_error(error);
            }
            return false;
        }
        let _ = open::that(&entry.path);
    }
    false
}

fn show_error(error: impl std::fmt::Display) {
    rfd::MessageDialog::new()
        .set_title("Artifact preview")
        .set_level(rfd::MessageLevel::Error)
        .set_description(format!("Could not preview artifact: {error}"))
        .show();
}

fn launch(entry: &ArtifactEntry) -> std::io::Result<()> {
    // winit requires a main-thread event loop. A separate process also isolates model decoding.
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .arg("--artifact-preview")
        .arg(&entry.path)
        .arg(&entry.filename)
        .arg(&entry.mimetype)
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn run_if_requested() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--artifact-preview")) {
        return false;
    }
    let (Some(path), Some(filename), Some(mime)) = (args.next(), args.next(), args.next()) else {
        show_error("Missing preview arguments.");
        return true;
    };
    let entry = ArtifactEntry {
        path: path.into(),
        filename: filename.to_string_lossy().into_owned(),
        mimetype: mime.to_string_lossy().into_owned(),
    };
    if let Err(e) = tdashboard_io::artifact_mesh::load(&entry)
        .and_then(|mesh| crate::ui::mesh_viewer::run(mesh, &entry.filename))
    {
        show_error(e);
    }
    true
}
