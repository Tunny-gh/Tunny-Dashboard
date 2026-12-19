use std::{
    collections::HashSet,
    sync::{mpsc::SyncSender, Arc},
};

use crate::state::{
    analysis_job::{self, DeliverySlot},
    app_state::AppState,
    filter::TrialSelection,
    messages::AppMessage,
};
use crate::ui::widgets::{
    pareto_2d::{Overlay, ParetoScatter2D},
    region_selection::RegionSelection,
};
use tdashboard_analysis::{
    pareto::ParetoResult,
    preparation::Preparation,
    representatives::{self, Method, Population, Representatives, Settings},
};

#[cfg(test)]
mod tests;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct RepresentativeSelection {
    settings: Settings,
    plot: ParetoScatter2D,
    #[serde(skip)]
    snapshot: Option<Snapshot>,
    #[serde(skip)]
    pending: bool,
    #[serde(skip)]
    pub(crate) computing: bool,
    #[serde(skip)]
    pub(crate) result: Option<Result<Representatives, String>>,
}

struct Snapshot {
    settings: Settings,
    pins: Vec<u32>,
    selected: Option<Arc<HashSet<u32>>>,
    stamp: Option<tdashboard_study::AcquiredStamp>,
}

impl RepresentativeSelection {
    pub(crate) fn invalidate(&mut self) {
        self.snapshot = None;
        self.pending = false;
        self.computing = false;
        self.result = None;
    }

    pub(crate) fn poll(&mut self, state: &AppState, tx: &SyncSender<AppMessage>) {
        if !std::mem::take(&mut self.pending) {
            return;
        }
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let settings = snapshot.settings;
        let pins = snapshot.pins.clone();
        let selected = snapshot.selected.clone();
        let subset = selected.as_ref().map(|ids| {
            let mut ids: Vec<_> = ids.iter().copied().map(u64::from).collect();
            ids.sort_unstable();
            ids
        });
        self.computing = true;
        analysis_job::spawn(
            state,
            tx.clone(),
            DeliverySlot::Representatives,
            (
                format!("{settings:?}"),
                pins.iter().copied().map(u64::from).collect::<Vec<_>>(),
                subset,
            ),
            Preparation::Representatives {
                pareto: settings.population == Population::Pareto,
            },
            move |prepared| {
                let front = prepared
                    .dependencies()
                    .first()
                    .and_then(|d| d.payload::<ParetoResult>())
                    .and_then(Result::ok);
                AppMessage::RepresentativesDone(representatives::select(
                    &prepared.tables()[0].dataframe,
                    settings,
                    front.as_ref().map(|p| p.pareto_indices.as_slice()),
                    selected.as_deref(),
                    &pins,
                ))
            },
        );
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &AppState,
        selection: &mut TrialSelection,
        member: u64,
        region: &mut RegionSelection,
    ) {
        let Some(study) = &state.current_study else {
            return;
        };
        let df = &study.view.df;
        let multi = df.objective_col_names().len() > 1;
        let stamp = df.provenance();
        if !multi && self.settings.population == Population::Pareto {
            self.settings.population = Population::All;
        }
        ui.add_enabled_ui(!self.computing, |ui| {
            controls(ui, &mut self.settings, multi)
        });
        let settings = self.settings;
        let pins = &state.pinned_trials;
        if self
            .snapshot
            .as_ref()
            .is_some_and(|s| s.settings != settings || s.pins != *pins || s.stamp != stamp)
        {
            self.invalidate();
        }
        let waiting = state.study_streaming
            || (settings.population == Population::Pareto && study.view.front.is_none());
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!waiting && !self.computing, egui::Button::new("Preview"))
                .clicked()
            {
                self.snapshot = Some(Snapshot {
                    settings,
                    pins: pins.clone(),
                    stamp,
                    selected: if settings.population == Population::Selected {
                        selection.selected.clone()
                    } else {
                        None
                    },
                });
                self.pending = true;
                self.result = None;
                ui.ctx().request_repaint();
            }
            if self.computing || self.pending {
                ui.spinner();
            } else if waiting {
                ui.label("Waiting for study results…");
            } else {
                ui.weak(format!(
                    "Feasible completed trials + {} fixed pins",
                    pins.len()
                ));
            }
        });
        self.preview_summary(ui, selection, member, &study.view.trial_ids);
        let additions = self
            .result
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|result| result.rows.get(pins.len()..))
            .unwrap_or_default();
        if df.objective_col_names().is_empty() {
            ui.weak("No objective values to plot.");
            return;
        }
        self.plot.show(
            ui,
            state,
            selection,
            Overlay::Representatives(additions),
            region,
        );
    }

    fn preview_summary(
        &self,
        ui: &mut egui::Ui,
        selection: &mut TrialSelection,
        member: u64,
        trial_ids: &[u32],
    ) {
        let (Some(snapshot), Some(result)) = (&self.snapshot, &self.result) else {
            return;
        };
        let result = match result {
            Ok(result) => result,
            Err(message) => {
                ui.label(message);
                return;
            }
        };
        let settings = snapshot.settings;
        let pins = &snapshot.pins;
        let applied = selection.filters.len() == 1
            && selection.filters.contains_key(&member)
            && selection.filter().is_some_and(|ids| {
                ids.len() == result.rows.len()
                    && result.rows.iter().all(|&row| ids.contains(&trial_ids[row]))
            });
        let stale = !applied
            && settings.population == Population::Selected
            && match (&snapshot.selected, &selection.selected) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b) && a != b,
                (None, None) => false,
                _ => true,
            };
        let added = result.rows.len() - pins.len();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} representatives", result.rows.len()));
            ui.label(format!(
                "{added} new · {} pinned · {} candidates",
                pins.len(),
                result.candidates
            ));
            if added < settings.additional {
                ui.weak("All available candidates included.");
            }
        });
        ui.horizontal_wrapped(|ui| {
            let metric = |x: Option<f64>| x.map_or_else(|| "n/a".to_owned(), |x| format!("{x:.3}"));
            ui.label(format!("Diversity {}", metric(result.separation)))
                .on_hover_text("Minimum distance between any two representatives, including pins. Higher means better separation.");
            ui.label(format!("Coverage {}", metric(result.coverage)))
                .on_hover_text("One minus the mean distance from each eligible candidate to its closest representative. Higher is better.");
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!stale && !applied, egui::Button::new("Apply"))
                .clicked()
            {
                selection.replace(
                    member,
                    result.rows.iter().map(|&row| trial_ids[row]).collect(),
                );
                ui.ctx().request_repaint();
            }
            ui.weak(if applied {
                "Applied. Undo Selection restores the previous filters."
            } else if stale {
                "Selection changed. Preview again to use it."
            } else {
                "Replaces filters in this scope. Undo Selection restores them."
            });
        });
    }
}

fn controls(ui: &mut egui::Ui, settings: &mut Settings, multi: bool) {
    let methods = [
        (
            Method::MaxMin,
            "MaxMin",
            "Add designs far from their nearest representative.",
        ),
        (
            Method::Dpp,
            "DPP",
            "Greedily maximize the determinant to reduce redundancy.",
        ),
        (
            Method::FacilityLocation,
            "Facility Location",
            "Improve average coverage at each step.",
        ),
        (
            Method::ProtoDash,
            "ProtoDash",
            "Match the candidate distribution with weighted examples.",
        ),
        (
            Method::KMedoids,
            "k-Medoids",
            "Find a central design for each cluster.",
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("representative_method")
            .selected_text(methods.iter().find(|m| m.0 == settings.method).unwrap().1)
            .show_ui(ui, |ui| {
                for (method, label, hint) in methods {
                    ui.selectable_value(&mut settings.method, method, label)
                        .on_hover_text(hint);
                }
            });
        egui::ComboBox::from_id_salt("candidates")
            .selected_text(match settings.population {
                Population::All => "All trials",
                Population::Pareto => "Pareto front",
                Population::Selected => "Current selection",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut settings.population, Population::All, "All trials");
                if multi {
                    ui.selectable_value(
                        &mut settings.population,
                        Population::Pareto,
                        "Pareto front",
                    );
                }
                ui.selectable_value(
                    &mut settings.population,
                    Population::Selected,
                    "Current selection",
                );
            });
        ui.label("Add");
        ui.add(
            egui::DragValue::new(&mut settings.additional)
                .range(1..=u32::MAX as usize)
                .suffix(" trials"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        let weight = &mut settings.objective_percent;
        ui.selectable_value(weight, 100, "Objectives");
        ui.selectable_value(weight, 0, "Parameters");
        let both = (1..100).contains(weight);
        if ui.selectable_label(both, "Both").clicked() && !both {
            *weight = 50;
        }
        if (1..100).contains(weight) {
            ui.add(egui::Slider::new(weight, 1..=99).suffix("% objectives"));
            ui.label(format!("{}% parameters", 100 - *weight));
        }
    });
}
