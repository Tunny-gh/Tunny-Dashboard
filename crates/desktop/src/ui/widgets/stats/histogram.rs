use crate::state::types::StudyView;
use crate::theme::chart_colors::{COLOR_BAR_ACCENT, COLOR_BAR_NEGATIVE, COLOR_BAR_PRIMARY};
use crate::ui::widgets::common::plot_legend::AutoLegend;
use crate::ui::widgets::common::plot_nav::{apply_wheel_zoom, UnifiedNav};
use tdashboard_analysis::statistics::{
    compute_histogram, fit_all, quantile, BinRule, FitDistribution, FittedDistribution, Histogram,
};

/// The histogram's bin-splitting rule (for the UI; `Manual` holds the count in a separate field).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum HistBinRule {
    #[default]
    Sturges,
    Scott,
    FreedmanDiaconis,
    Manual,
}

impl HistBinRule {
    fn label(self) -> &'static str {
        match self {
            HistBinRule::Sturges => "Sturges",
            HistBinRule::Scott => "Scott",
            HistBinRule::FreedmanDiaconis => "Freedman-Diaconis",
            HistBinRule::Manual => "Manual",
        }
    }

    /// The discriminant used for the cache key.
    fn disc(self) -> u8 {
        match self {
            HistBinRule::Sturges => 0,
            HistBinRule::Scott => 1,
            HistBinRule::FreedmanDiaconis => 2,
            HistBinRule::Manual => 3,
        }
    }

    /// Exposed within the crate so the same bin splitting can be reproduced for CSV export.
    pub(crate) fn to_core(self, manual_bins: usize) -> BinRule {
        match self {
            HistBinRule::Sturges => BinRule::Sturges,
            HistBinRule::Scott => BinRule::Scott,
            HistBinRule::FreedmanDiaconis => BinRule::FreedmanDiaconis,
            HistBinRule::Manual => BinRule::Manual(manual_bins),
        }
    }
}

/// The distribution fit selection overlaid on the histogram.
/// `Auto` chooses the applicable distribution with the lowest AIC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum HistFit {
    #[default]
    None,
    Auto,
    Normal,
    LogNormal,
    Weibull,
}

impl HistFit {
    fn label(self) -> &'static str {
        match self {
            HistFit::None => "No fit",
            HistFit::Auto => "Auto (AIC)",
            HistFit::Normal => "Normal",
            HistFit::LogNormal => "Log-normal",
            HistFit::Weibull => "Weibull",
        }
    }
}

/// (acquired input, col, rule_disc, manual_bins)
type HistCacheKey = (
    Option<tdashboard_study::AcquiredStamp>,
    usize,
    String,
    u8,
    usize,
);

/// The full set of cached computation results. Since mean/median involve sorting,
/// they're cached alongside the histogram to avoid recomputing every frame.
/// `fits` is the applicable distribution fits (ascending AIC).
struct HistComputed {
    hist: Histogram,
    mean: f64,
    median: f64,
    fits: Vec<FittedDistribution>,
}

/// Histogram widget. Displays the distribution of a single column.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HistogramChart {
    /// Falls back to the first objective function if empty, or if the column name
    /// doesn't exist in the current Study.
    pub selected_col: String,
    pub rule: HistBinRule,
    pub manual_bins: usize,
    pub fit: HistFit,
    #[serde(skip)]
    cache: Option<(HistCacheKey, HistComputed)>,
    #[cfg(test)]
    #[serde(skip)]
    computations: usize,
}

impl Default for HistogramChart {
    fn default() -> Self {
        Self {
            selected_col: String::new(),
            rule: HistBinRule::default(),
            manual_bins: 20,
            fit: HistFit::default(),
            cache: None,
            #[cfg(test)]
            computations: 0,
        }
    }
}

impl HistogramChart {
    /// Draws a histogram for numeric columns (objective functions first, then parameters).
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        view: &StudyView,
        param_names: &[String],
        obj_names: &[String],
    ) {
        let candidates: Vec<&String> = obj_names
            .iter()
            .chain(param_names.iter())
            .filter(|name| view.numeric_column(name).is_some())
            .collect();

        if candidates.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No data.").weak());
            });
            return;
        }

        if self.selected_col.is_empty() || !candidates.iter().any(|c| **c == self.selected_col) {
            self.selected_col = candidates[0].clone();
        }

        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("histogram_col_combo")
                .selected_text(self.selected_col.clone())
                .show_ui(ui, |ui| {
                    for name in &candidates {
                        ui.selectable_value(&mut self.selected_col, (*name).clone(), name.as_str());
                    }
                });

            egui::ComboBox::from_id_salt("histogram_rule_combo")
                .selected_text(self.rule.label())
                .show_ui(ui, |ui| {
                    for rule in [
                        HistBinRule::Sturges,
                        HistBinRule::Scott,
                        HistBinRule::FreedmanDiaconis,
                        HistBinRule::Manual,
                    ] {
                        ui.selectable_value(&mut self.rule, rule, rule.label());
                    }
                });

            if self.rule == HistBinRule::Manual {
                ui.add(egui::Slider::new(&mut self.manual_bins, 2..=100).text("Bins"));
            }

            egui::ComboBox::from_id_salt("histogram_fit_combo")
                .selected_text(self.fit.label())
                .show_ui(ui, |ui| {
                    for fit in [
                        HistFit::None,
                        HistFit::Auto,
                        HistFit::Normal,
                        HistFit::LogNormal,
                        HistFit::Weibull,
                    ] {
                        ui.selectable_value(&mut self.fit, fit, fit.label());
                    }
                });
        });

        let Some(values) = view.numeric_column(&self.selected_col) else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No data.").weak());
            });
            return;
        };

        let key: HistCacheKey = (
            view.df.provenance(),
            std::sync::Arc::as_ptr(&view.df) as usize,
            self.selected_col.clone(),
            self.rule.disc(),
            self.manual_bins,
        );
        // Unstamped tables have no revision contract, so matching controls cannot prove reuse safe.
        if key.0.is_none() || self.cache.as_ref().map(|(k, _)| k) != Some(&key) {
            #[cfg(test)]
            {
                self.computations += 1;
            }
            let core_rule = self.rule.to_core(self.manual_bins);
            self.cache = compute_histogram(values, core_rule).map(|hist| {
                let mut sorted: Vec<f64> =
                    values.iter().copied().filter(|v| v.is_finite()).collect();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
                let median = quantile(&sorted, 0.5);
                let fits = fit_all(&sorted);
                (
                    key,
                    HistComputed {
                        hist,
                        mean,
                        median,
                        fits,
                    },
                )
            });
        }

        let Some((_, computed)) = &self.cache else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No data.").weak());
            });
            return;
        };
        let (hist, mean, median) = (&computed.hist, computed.mean, computed.median);

        // The selected distribution fit (Auto = lowest AIC = the first of fits).
        let selected_fit: Option<&FittedDistribution> = match self.fit {
            HistFit::None => None,
            HistFit::Auto => computed.fits.first(),
            HistFit::Normal => computed
                .fits
                .iter()
                .find(|f| f.dist == FitDistribution::Normal),
            HistFit::LogNormal => computed
                .fits
                .iter()
                .find(|f| f.dist == FitDistribution::LogNormal),
            HistFit::Weibull => computed
                .fits
                .iter()
                .find(|f| f.dist == FitDistribution::Weibull),
        };

        // An overlay curve converting the PDF to a count scale (n × bin width).
        let fit_line = selected_fit.map(|f| {
            let n_total: f64 = hist.counts.iter().map(|&c| c as f64).sum();
            let (first, last) = (
                *hist.bin_edges.first().unwrap_or(&0.0),
                *hist.bin_edges.last().unwrap_or(&1.0),
            );
            let bin_w = if hist.counts.is_empty() {
                1.0
            } else {
                (last - first) / hist.counts.len() as f64
            };
            const CURVE_POINTS: usize = 200;
            let pts: Vec<[f64; 2]> = (0..=CURVE_POINTS)
                .map(|i| {
                    let x = first + (last - first) * i as f64 / CURVE_POINTS as f64;
                    [x, f.pdf(x) * n_total * bin_w]
                })
                .collect();
            egui_plot::Line::new(format!("{} fit", f.dist.label()), pts)
                .color(egui::Color32::from_rgb(147, 51, 234))
                .width(2.0)
        });

        let bars: Vec<egui_plot::Bar> = hist
            .bin_edges
            .windows(2)
            .zip(&hist.counts)
            .map(|(edge, &count)| {
                let raw_width = edge[1] - edge[0];
                let (center, width) = if raw_width > 0.0 {
                    ((edge[0] + edge[1]) / 2.0, raw_width)
                } else {
                    (edge[0], 1.0)
                };
                egui_plot::Bar::new(center, count as f64).width(width)
            })
            .collect();
        let chart = egui_plot::BarChart::new("Count", bars).color(COLOR_BAR_PRIMARY());

        egui_plot::Plot::new("histogram_plot")
            .unified_nav()
            .x_axis_label(&self.selected_col)
            .y_axis_label("Count")
            .show_with_auto_legend(ui, |plot_ui| {
                apply_wheel_zoom(plot_ui);
                plot_ui.bar_chart(chart);
                plot_ui.vline(
                    egui_plot::VLine::new("Mean", mean)
                        .color(COLOR_BAR_NEGATIVE())
                        .style(egui_plot::LineStyle::Dashed { length: 6.0 }),
                );
                plot_ui.vline(
                    egui_plot::VLine::new("Median", median)
                        .color(COLOR_BAR_ACCENT())
                        .style(egui_plot::LineStyle::Dashed { length: 6.0 }),
                );
                if let Some(line) = fit_line {
                    plot_ui.line(line);
                }
            });

        // Displays the fit's parameters, or a note that it's not applicable.
        match (self.fit, selected_fit) {
            (HistFit::None, _) => {}
            (_, Some(f)) => {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}   AIC {:.1}",
                        f.dist.label(),
                        f.param_text(),
                        f.aic
                    ))
                    .small(),
                );
            }
            (HistFit::Auto, None) => {
                ui.label(
                    egui::RichText::new("No distribution could be fitted.")
                        .small()
                        .weak(),
                );
            }
            (_, None) => {
                ui.label(
                    egui::RichText::new(
                        "Selected fit is not applicable (needs ≥3 finite, positive values).",
                    )
                    .small()
                    .weak(),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widget_states::WidgetStates;
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use tdashboard_study::*;

    fn manager() -> StudyManager {
        StudyManager::new(StudyKey {
            source: IdentityAllocator::new().unwrap().source().unwrap(),
            stored_id: 1,
        })
    }

    fn replace(manager: &mut StudyManager, ticket: LoadTicket, values: [f64; 3]) -> StudyView {
        let trials = values
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                let mut trial = TrialRecord::new(
                    ticket.study(),
                    i as u32,
                    StudyTrialNumber(i as u32),
                    TrialState::Complete,
                );
                trial.completed_order = Some(i as u64);
                trial.parameters = Arc::new(BTreeMap::from([(
                    "x".into(),
                    ParameterObservation {
                        value: ParameterValue::Numeric(Number(value)),
                        distribution: None,
                        external_encoding: false,
                        encoded_numeric: None,
                    },
                )]));
                trial.objectives = Arc::new(BTreeMap::from([(
                    ObjectiveIndex(0),
                    Number((i * i) as f64),
                )]));
                Arc::new(trial)
            })
            .collect();
        manager
            .apply(
                manager.header(ticket).unwrap(),
                StudyBatch::Replace {
                    trials,
                    metadata: StudyMetadata {
                        name: "same-name".into(),
                        objectives: vec![ObjectiveDescriptor {
                            index: ObjectiveIndex(0),
                            name: Some("objective".into()),
                            direction: Direction::Minimize,
                        }],
                        ..Default::default()
                    },
                },
            )
            .unwrap();
        let input = manager.acquire().unwrap();
        let projection = Arc::new(tdashboard_analysis::projection::project(&input));
        StudyView::from_projection(projection, input, None)
    }

    fn render(chart: &mut HistogramChart, view: &StudyView) -> Vec<String> {
        fn collect(shape: &egui::epaint::Shape, text: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push(shape.galley.text().to_string()),
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect(shape, text);
                    }
                }
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let mut text = vec![];
        for _ in 0..2 {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    ui.set_max_height(600.0);
                    chart.show(ui, view, view.param_names(), view.objective_names());
                },
            );
            text.clear();
            for shape in output.shapes {
                collect(&shape.shape, &mut text);
            }
        }
        text
    }

    fn assert_statistics(chart: &HistogramChart, text: &[String], start: f64) {
        let computed = &chart.cache.as_ref().unwrap().1;
        assert_eq!(computed.hist.bin_edges, [start, start + 1.0, start + 2.0]);
        assert_eq!(computed.hist.counts, [1, 2]);
        assert_eq!(computed.mean, start + 1.0);
        assert_eq!(computed.median, start + 1.0);
        let normal = computed
            .fits
            .iter()
            .find(|fit| fit.dist == FitDistribution::Normal)
            .unwrap();
        assert_eq!(normal.params.0, start + 1.0);
        assert!((normal.params.1 - (2.0_f64 / 3.0).sqrt()).abs() < 1e-10);
        assert!(text.iter().any(|line| line.contains(&normal.param_text())));
        assert_eq!(chart.selected_col, "x");
        assert_eq!(chart.rule, HistBinRule::Manual);
        assert_eq!(chart.manual_bins, 2);
        assert_eq!(chart.fit, HistFit::Normal);
    }

    fn configured_chart() -> HistogramChart {
        HistogramChart {
            selected_col: "x".into(),
            rule: HistBinRule::Manual,
            manual_bins: 2,
            fit: HistFit::Normal,
            ..Default::default()
        }
    }

    #[test]
    fn equal_sized_group_selections_refresh_statistics() {
        let mut manager = manager();
        let ticket = manager.begin(LoadKind::Initial).unwrap();
        let study = replace(&mut manager, ticket, [10.0, 20.0, 30.0]);
        let first = study.filter_trials(
            &[study.trial_ids[0], study.trial_ids[1]]
                .into_iter()
                .collect(),
        );
        let second = study.filter_trials(
            &[study.trial_ids[1], study.trial_ids[2]]
                .into_iter()
                .collect(),
        );
        let mut chart = configured_chart();

        render(&mut chart, &first);
        assert_eq!(chart.cache.as_ref().unwrap().1.mean, 15.0);
        render(&mut chart, &second);
        assert_eq!(chart.cache.as_ref().unwrap().1.mean, 25.0);
        render(&mut chart, &study);
        assert_eq!(chart.cache.as_ref().unwrap().1.mean, 20.0);
    }

    #[test]
    fn displayed_revisions_sources_and_reload_refresh_statistics_without_resetting_controls() {
        let mut manager = manager();
        let ticket = manager.begin(LoadKind::Initial).unwrap();
        let first = replace(&mut manager, ticket, [0.0, 1.0, 2.0]);
        let mut widgets = WidgetStates {
            histogram: configured_chart(),
            ..Default::default()
        };
        let text = render(&mut widgets.histogram, &first);
        assert_statistics(&widgets.histogram, &text, 0.0);
        render(&mut widgets.histogram, &first.clone());
        assert_eq!(widgets.histogram.computations, 1);

        let revised = replace(&mut manager, ticket, [100.0, 101.0, 102.0]);
        assert_eq!(first.row_count(), revised.row_count());
        widgets.invalidate_analysis_input();
        let text = render(&mut widgets.histogram, &revised);
        assert_statistics(&widgets.histogram, &text, 100.0);
        assert_eq!(widgets.histogram.computations, 2);

        let reload = manager.begin(LoadKind::Reload).unwrap();
        // A requested reload still displays the previous acquired input.
        render(&mut widgets.histogram, &revised);
        assert_eq!(widgets.histogram.computations, 2);
        let reloaded = replace(&mut manager, reload, [200.0, 201.0, 202.0]);
        let text = render(&mut widgets.histogram, &reloaded);
        assert_statistics(&widgets.histogram, &text, 200.0);
        assert_eq!(widgets.histogram.computations, 3);

        let mut other = self::manager();
        let ticket = other.begin(LoadKind::Initial).unwrap();
        let replacement = replace(&mut other, ticket, [300.0, 301.0, 302.0]);
        assert_eq!(first.row_count(), replacement.row_count());
        // Equal manager-local counters must not alias independently allocated sources.
        let text = render(&mut widgets.histogram, &first);
        assert_statistics(&widgets.histogram, &text, 0.0);
        assert_eq!(widgets.histogram.computations, 4);
        widgets.invalidate_analysis_input();
        let text = render(&mut widgets.histogram, &replacement);
        assert_statistics(&widgets.histogram, &text, 300.0);
        assert_eq!(widgets.histogram.computations, 5);
        render(&mut widgets.histogram, &replacement.clone());
        assert_eq!(widgets.histogram.computations, 5);
    }

    #[test]
    fn unstamped_same_count_tables_recompute_statistics() {
        let mut manager = manager();
        let ticket = manager.begin(LoadKind::Initial).unwrap();
        let first = replace(&mut manager, ticket, [0.0, 1.0, 2.0]);
        let revised = replace(&mut manager, ticket, [100.0, 101.0, 102.0]);
        let unstamped = |view: &StudyView| {
            let projection = tdashboard_analysis::projection::project(&view.input().unwrap());
            let df = tdashboard_analysis::dataframe::DataFrame::from_trials(
                &projection.trial_rows,
                view.param_names(),
                view.objective_names(),
                &[],
                &[],
                0,
            );
            assert!(df.provenance().is_none());
            StudyView::new(Arc::new(df), vec![])
        };
        let mut chart = configured_chart();
        let text = render(&mut chart, &unstamped(&first));
        assert_statistics(&chart, &text, 0.0);
        let text = render(&mut chart, &unstamped(&revised));
        assert_statistics(&chart, &text, 100.0);
        assert_eq!(chart.computations, 4);
    }

    #[test]
    fn histogram_chart_default_values() {
        let chart = HistogramChart::default();
        assert_eq!(chart.selected_col, "");
        assert_eq!(chart.rule, HistBinRule::Sturges);
        assert_eq!(chart.manual_bins, 20);
        assert!(chart.cache.is_none());
    }
}
