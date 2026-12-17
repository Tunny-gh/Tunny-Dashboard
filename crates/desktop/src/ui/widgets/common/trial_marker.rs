use egui::{Color32, Painter, Pos2, Stroke};
use egui_plot::MarkerShape;
use tdashboard_analysis::dataframe::FeasibilityState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum TrialMarker {
    Circle,
    Cross,
    Diamond,
}

impl From<FeasibilityState> for TrialMarker {
    fn from(state: FeasibilityState) -> Self {
        match state {
            FeasibilityState::Feasible => Self::Circle,
            FeasibilityState::Infeasible => Self::Cross,
            FeasibilityState::Unverified => Self::Diamond,
        }
    }
}

impl TrialMarker {
    pub(crate) fn shape(self) -> MarkerShape {
        match self {
            Self::Circle => MarkerShape::Circle,
            Self::Cross => MarkerShape::Cross,
            Self::Diamond => MarkerShape::Diamond,
        }
    }

    pub(crate) fn radius(self, base: f32) -> f32 {
        match self {
            Self::Circle => base,
            Self::Cross => 5.5,
            Self::Diamond => 4.5,
        }
    }

    pub(crate) fn paint(
        self,
        painter: &Painter,
        pos: Pos2,
        color: Color32,
        base: f32,
        outline: Stroke,
    ) {
        let r = self.radius(base);
        match self {
            Self::Circle => {
                painter.circle(pos, r, color, outline);
            }
            Self::Cross => {
                let d = r * std::f32::consts::FRAC_1_SQRT_2;
                for dy in [d, -d] {
                    let delta = egui::vec2(d, dy);
                    let line = [pos - delta, pos + delta];
                    if !outline.is_empty() {
                        painter.line_segment(
                            line,
                            Stroke::new(1.6 + 2.0 * outline.width, outline.color),
                        );
                    }
                    painter.line_segment(line, Stroke::new(1.6, color));
                }
            }
            Self::Diamond => {
                let x = egui::vec2(r, 0.0);
                let y = egui::vec2(0.0, r);
                painter.add(egui::Shape::convex_polygon(
                    vec![pos - y, pos + x, pos + y, pos - x],
                    color,
                    outline,
                ));
            }
        }
    }
}

pub(crate) fn marker_legend(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        for state in [
            FeasibilityState::Feasible,
            FeasibilityState::Infeasible,
            FeasibilityState::Unverified,
        ] {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            TrialMarker::from(state).paint(
                ui.painter(),
                rect.center(),
                ui.visuals().text_color(),
                3.0,
                Stroke::NONE,
            );
            ui.label(state.label());
        }
    });
}
