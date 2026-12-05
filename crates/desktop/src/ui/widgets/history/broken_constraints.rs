use std::num::NonZeroU32;
use std::ops::Range;

use egui_plot::{Bar, BarChart, HoverPosition, Plot};
use tdashboard_analysis::constraints::{self, Division, Excluded, IntervalCounts, Intervals};
use tdashboard_study::{FeasibilityState, InputStamp, StudyInput, StudyKey};

use super::state_colors::empty_state;
use crate::theme::chart_colors::{COLOR_PARETO, COLOR_STATE_COMPLETE, COLOR_UNVERIFIED};
use crate::ui::widgets::common::plot_nav::{apply_wheel_zoom, UnifiedNav};

const DEFAULT_WIDTH: u32 = 20;

pub struct BrokenConstraints {
    current_study: Option<StudyKey>,
    constraint: Option<String>,
    automatic: bool,
    width: u32,
    intervals: Option<IntervalCache>,
}

impl Default for BrokenConstraints {
    fn default() -> Self {
        Self {
            current_study: None,
            constraint: None,
            automatic: true,
            width: DEFAULT_WIDTH,
            intervals: None,
        }
    }
}

struct IntervalCache {
    stamp: InputStamp,
    constraint: Option<String>,
    division: Division,
    data: Option<Intervals>,
}

impl BrokenConstraints {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, input: &StudyInput) {
        let stamp = input.stamp().input;
        let ids = &input.data().constraint_schema().ids;
        if self.current_study != Some(stamp.study) {
            *self = Self {
                current_study: Some(stamp.study),
                ..Self::default()
            };
        }
        if ids.is_empty() {
            empty_state(ui, "Constraint data unavailable.");
            return;
        }
        if self.constraint.as_ref().is_some_and(|id| !ids.contains(id)) {
            self.constraint = None;
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("interval_constraint")
                .selected_text(self.constraint.as_deref().unwrap_or("All Constraints"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.constraint, None, "All Constraints");
                    for id in ids {
                        ui.selectable_value(&mut self.constraint, Some(id.clone()), id);
                    }
                });
            ui.selectable_value(&mut self.automatic, true, "Automatic");
            ui.selectable_value(&mut self.automatic, false, "Fixed Width");
            if !self.automatic {
                self.width = self.width.max(1);
                ui.add(
                    egui::DragValue::new(&mut self.width)
                        .range(1..=u32::MAX)
                        .suffix(" trial numbers"),
                );
            }
        });
        let division = if self.automatic {
            Division::Automatic
        } else {
            Division::Fixed(NonZeroU32::new(self.width).unwrap())
        };
        if self.intervals.as_ref().is_none_or(|cache| {
            cache.stamp != stamp
                || cache.division != division
                || cache.constraint != self.constraint
        }) {
            self.intervals = Some(IntervalCache {
                stamp,
                constraint: self.constraint.clone(),
                division,
                data: constraints::intervals(input.data(), self.constraint.as_deref(), division),
            });
        }
        let Some(intervals) = self
            .intervals
            .as_ref()
            .and_then(|cache| cache.data.as_ref())
        else {
            empty_state(ui, "No completed trials.");
            return;
        };
        show_interval_plot(ui, intervals, stamp.study);
    }
}

fn excluded_text(excluded: Excluded) -> String {
    format!(
        "Excluded: {} failed, {} pruned, {} running, {} waiting",
        excluded.failed, excluded.pruned, excluded.running, excluded.waiting
    )
}

fn interval_label(range: Range<u64>, counts: &IntervalCounts, partial: bool) -> String {
    let n = counts.completed();
    let label = format!(
        "#{}–{}{}",
        range.start,
        range.end - 1,
        if partial { " (partial interval)" } else { "" }
    );
    if n == 0 {
        return format!(
            "{label}\nNo completed trials.\n{}",
            excluded_text(counts.excluded)
        );
    }
    let percent = |count| 100.0 * count as f64 / n as f64;
    format!("{label}\nFeasible: {} ({:.1}%)\nInfeasible: {} ({:.1}%)\nFeasibility unverified: {} ({:.1}%)\nDenominator: {n} completed trials, including unverified\n{}",
        counts.feasible, percent(counts.feasible), counts.infeasible, percent(counts.infeasible),
        counts.unverified, percent(counts.unverified), excluded_text(counts.excluded))
}

fn show_interval_plot(ui: &mut egui::Ui, intervals: &Intervals, study: StudyKey) {
    let states = [
        (FeasibilityState::Feasible, COLOR_STATE_COMPLETE()),
        (FeasibilityState::Infeasible, COLOR_PARETO()),
        (FeasibilityState::Unverified, COLOR_UNVERIFIED()),
    ];
    ui.horizontal_wrapped(|ui| {
        for (state, color) in states {
            ui.colored_label(color, state.label());
        }
    });
    let first = intervals.range_at(intervals.observed.start).start;
    let end = intervals.range_at(intervals.observed.end - 1).end;
    if end > intervals.observed.end {
        ui.small("Final interval is partial.");
    }
    let empty = IntervalCounts::default();
    let mut bars: [Vec<Bar>; 3] = Default::default();
    for (&start, counts) in &intervals.counts {
        let n = counts.completed();
        if n == 0 {
            continue;
        }
        let range = intervals.range_at(start);
        let width = (range.end - range.start) as f64;
        let x = range.start as f64 + (width - 1.0) / 2.0;
        let portions = [counts.feasible, counts.infeasible, counts.unverified];
        let mut offset = 0.0;
        for (series, count) in bars.iter_mut().zip(portions) {
            let height = 100.0 * count as f64 / n as f64;
            if count > 0 {
                series.push(Bar::new(x, height).base_offset(offset).width(0.88 * width));
                offset += height;
            }
        }
    }
    Plot::new(("constraint_intervals", study))
        .unified_nav()
        .allow_drag([true, false])
        .allow_zoom([true, false])
        .allow_axis_zoom_drag([true, false])
        .allow_boxed_zoom(false)
        .x_axis_label("Trial Number Interval")
        .y_axis_label("Completed Trials (%)")
        .include_x(first as f64 - 0.5)
        .include_x(end as f64 - 0.5)
        .include_y(0.0)
        .include_y(100.0)
        .label_formatter(|hover| {
            let position = match hover {
                HoverPosition::NearDataPoint { position, .. }
                | HoverPosition::Elsewhere { position } => position,
            };
            if position.x < first as f64 - 0.5 || position.x >= end as f64 - 0.5 {
                return None;
            }
            let number = (position.x + 0.5).floor() as u64;
            let range = intervals.range_at(number);
            let counts = intervals.counts.get(&range.start).unwrap_or(&empty);
            let partial = range.end > intervals.observed.end;
            Some(interval_label(range, counts, partial))
        })
        .show(ui, |plot| {
            apply_wheel_zoom(plot);
            plot.set_plot_bounds_y(0.0..=100.0);
            for ((state, color), series) in states.into_iter().zip(bars) {
                plot.bar_chart(
                    BarChart::new(state.label(), series)
                        .color(color)
                        .allow_hover(false),
                );
            }
        });
}
