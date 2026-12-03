use crate::state::types::StudyView;
use crate::theme::chart_colors::{COLOR_BAR_NEGATIVE, COLOR_BAR_PRIMARY};
use crate::ui::widgets::distribution::{
    show_grouped_plot, DistributionCache, DistributionSelection,
};
use tdashboard_analysis::statistics::BoxPlotStats;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BoxPlotChart {
    pub selection: DistributionSelection,
    #[serde(skip)]
    cache: DistributionCache<Vec<(String, BoxPlotStats)>>,
}

impl BoxPlotChart {
    pub fn show(&mut self, ui: &mut egui::Ui, view: &StudyView) {
        self.selection.controls(ui, view);
        let stats = self.cache.get(view, &self.selection, |p| p.boxes());
        if stats.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No finite data.").weak());
            });
            return;
        }
        let labels: Vec<String> = stats.iter().map(|(name, _)| name.clone()).collect();
        let boxes: Vec<egui_plot::BoxElem> = stats
            .iter()
            .enumerate()
            .map(|(i, (name, s))| {
                let spread =
                    egui_plot::BoxSpread::new(s.whisker_low, s.q1, s.median, s.q3, s.whisker_high);
                egui_plot::BoxElem::new(i as f64, spread).name(name.clone())
            })
            .collect();
        let mut outlier_pts: Vec<[f64; 2]> = Vec::new();
        for (i, (_, s)) in stats.iter().enumerate() {
            for &v in &s.outliers {
                outlier_pts.push([i as f64, v]);
            }
        }
        let box_plot = egui_plot::BoxPlot::new("Box Plot", boxes).color(COLOR_BAR_PRIMARY());

        show_grouped_plot(ui, "box_plot_plot", &labels, &self.selection, |plot_ui| {
            plot_ui.box_plot(box_plot);
            if !outlier_pts.is_empty() {
                let pts: egui_plot::PlotPoints = outlier_pts.into();
                plot_ui.points(
                    egui_plot::Points::new("Outliers", pts)
                        .shape(egui_plot::MarkerShape::Circle)
                        .radius(3.0)
                        .color(COLOR_BAR_NEGATIVE()),
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::distribution::DistributionValue;
    use std::sync::Arc;
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow};

    #[test]
    fn value_combo_updates_statistics_in_same_frame_and_same_count_refreshes() {
        let view = |scale: f64| {
            let rows = [1.0, 2.0].map(|y| TrialRow {
                objective_values: vec![y * scale, y * scale * 10.0],
                ..Default::default()
            });
            StudyView::new(
                Arc::new(DataFrame::from_trials(
                    &rows,
                    &[],
                    &["obj0".into(), "obj1".into()],
                    &[],
                    &[],
                    0,
                )),
                vec![],
            )
        };
        let old = view(1.0);
        let new = view(100.0);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut chart = BoxPlotChart::default();
        let input = |node: Option<egui::accesskit::NodeId>| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            events: node
                .map(|target_node| {
                    egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target_tree: egui::accesskit::TreeId::ROOT,
                        target_node,
                        data: None,
                    })
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let first = ctx.run_ui(input(None), |ui| chart.show(ui, &old));
        let combo = first
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .find(|(_, n)| {
                n.role() == egui::accesskit::Role::ComboBox && n.value() == Some("Objective: obj0")
            })
            .unwrap()
            .0;
        let menu = ctx.run_ui(input(Some(combo)), |ui| chart.show(ui, &old));
        let choice = menu
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .find(|(_, n)| {
                n.role() == egui::accesskit::Role::Button && n.label() == Some("Objective: obj1")
            })
            .unwrap()
            .0;
        let _ = ctx.run_ui(input(Some(choice)), |ui| chart.show(ui, &old));
        assert_eq!(
            chart.selection.value,
            Some(DistributionValue::Objective("obj1".into()))
        );
        let stats = chart.cache.get(&old, &chart.selection, |_| {
            panic!("renderer must already have populated current selection")
        });
        assert_eq!(stats[0].1.median, 15.0);
        let _ = ctx.run_ui(input(None), |ui| chart.show(ui, &new));
        let stats = chart.cache.get(&new, &chart.selection, |_| {
            panic!("renderer must have refreshed the snapshot")
        });
        assert_eq!(stats[0].1.median, 1500.0);
    }
}
