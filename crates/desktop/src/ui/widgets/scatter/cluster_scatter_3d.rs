use crate::state::app_state::AppState;
use crate::theme::chart_colors::{COLOR_INFEASIBLE, COLOR_NON_PARETO_DIM};
use crate::theme::colormap_name::colormap_from_name;
use crate::theme::ERROR_COLOR;
use crate::ui::widgets::cluster_scatter::{
    ClusterCacheKey, ClusterComputeRequest, ClusterSpace, KMeansInitStrategy, KSelectionMode,
};
use crate::ui::widgets::common::cluster_controls::ClusterControls;
use crate::ui::widgets::scatter_3d::{
    compute_range_from_col, draw_3d_axes, draw_3d_grid, draw_depth_sorted_points, project_value_3d,
    setup_3d_canvas, show_hover_and_click_detail, show_objective_combo, ArcballCamera, DepthPoint,
    Range3DCache,
};
use crate::ui::widgets::scatter_matrix::{downsample_indices_to_cap, MAX_SCATTER_POINTS};
use crate::ui::widgets::trial_detail_modal::{axis_row, push_feasible_row, TrialDetailModal};

/// Cluster 3D scatter plot widget
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ClusterScatter3D {
    pub x_objective: usize,
    pub y_objective: usize,
    pub z_objective: usize,
    pub camera: ArcballCamera,
    pub show_infeasible: bool,
    // Clustering settings (allows the same operations as the 2D ClusterScatter, from 3D too)
    pub k: usize,
    pub target_space: ClusterSpace,
    pub k_mode: KSelectionMode,
    pub init_strategy: KMeansInitStrategy,
    /// Upper bound on k explored in Elbow (automatic) mode.
    pub elbow_max_k: usize,
    #[serde(skip)]
    pub computing: bool,
    #[serde(skip)]
    pub pending_compute: Option<ClusterComputeRequest>,
    #[serde(skip)]
    pub last_error: Option<crate::state::messages::ClusterUiError>,
    #[serde(skip)]
    range_cache: Range3DCache<(Option<tdashboard_study::AcquiredStamp>, [usize; 3], usize)>,
    #[cfg(test)]
    #[serde(skip)]
    range_computations: usize,
    /// Trial detail modal opened by clicking a point
    #[serde(skip)]
    pub detail_modal: TrialDetailModal,
}

impl Default for ClusterScatter3D {
    fn default() -> Self {
        Self {
            x_objective: 0,
            y_objective: 1,
            z_objective: 2,
            camera: ArcballCamera::isometric_default(),
            show_infeasible: true,
            k: 3,
            target_space: ClusterSpace::Objective,
            k_mode: KSelectionMode::ElbowDefault,
            init_strategy: KMeansInitStrategy::KMeansPlusPlus,
            elbow_max_k: 10,
            computing: false,
            pending_compute: None,
            last_error: None,
            range_cache: Range3DCache::default(),
            #[cfg(test)]
            range_computations: 0,
            detail_modal: TrialDetailModal::new(),
        }
    }
}

impl ClusterScatter3D {
    /// Returns the cache key corresponding to the current settings.
    pub fn cache_key(&self) -> ClusterCacheKey {
        ClusterCacheKey::new(
            self.target_space,
            self.k_mode,
            self.k,
            self.init_strategy,
            self.elbow_max_k,
        )
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        app_state: &mut AppState,
        filter: crate::state::filter::TrialFilter<'_>,
    ) {
        let Some(ctx) = &app_state.current_study else {
            ui.centered_and_justified(|ui| {
                ui.label("Select a study");
            });
            return;
        };
        let obj_names = &ctx.meta.objective_names;
        if obj_names.len() < 3 {
            ui.centered_and_justified(|ui| {
                ui.label("Need at least 3 objectives for 3D cluster view");
            });
            return;
        }

        let ctx = app_state.current_study.as_ref().unwrap();
        let obj_names = &ctx.meta.objective_names;
        let view = &ctx.view;
        let trial_count = view.row_count();
        let has_constraints = view.feasibility().has_constraints();
        // The clustering target is determined by the number of solutions on the Pareto front (pareto_rank == 0).
        let pareto_count = view.pareto_rank.iter().filter(|&&r| r == 0).count();

        // Clustering settings + Run (same operation as 2D)
        self.show_cluster_controls(ui, pareto_count);
        if let Some(err) = self.last_error.clone() {
            ui.label(egui::RichText::new(&err.user_message).color(ERROR_COLOR()));
            if let Some(detail) = &err.detail_for_dev {
                ui.label(egui::RichText::new(detail).small().weak());
            }
            if err.retryable && ui.button("Retry").clicked() {
                self.try_queue_compute(pareto_count);
            }
        }

        // Range cache
        let input = view.df.provenance();
        // Unstamped tables have no input identity with which to validate reuse.
        if input.is_none() {
            self.range_cache = Range3DCache::default();
        }
        let cache_key = (
            input,
            [self.x_objective, self.y_objective, self.z_objective],
            trial_count,
        );
        let col = |idx: usize| obj_names.get(idx).and_then(|n| view.numeric_column(n));
        let ranges = self.range_cache.get_or_compute(cache_key, || {
            #[cfg(test)]
            {
                self.range_computations += 1;
            }
            [
                compute_range_from_col(col(self.x_objective)),
                compute_range_from_col(col(self.y_objective)),
                compute_range_from_col(col(self.z_objective)),
            ]
        });
        let [(x_min, x_max), (y_min, y_max), (z_min, z_max)] = ranges;

        let x_name = obj_names.get(self.x_objective).cloned().unwrap_or_default();
        let y_name = obj_names.get(self.y_objective).cloned().unwrap_or_default();
        let z_name = obj_names.get(self.z_objective).cloned().unwrap_or_default();

        // Column data
        let x_col = obj_names
            .get(self.x_objective)
            .and_then(|n| view.numeric_column(n));
        let y_col = obj_names
            .get(self.y_objective)
            .and_then(|n| view.numeric_column(n));
        let z_col = obj_names
            .get(self.z_objective)
            .and_then(|n| view.numeric_column(n));
        let feas = view.feasibility();

        // Axis selectors
        ui.horizontal(|ui| {
            show_objective_combo(ui, "X:", "clu3d_x", &mut self.x_objective, obj_names);
            show_objective_combo(ui, "Y:", "clu3d_y", &mut self.y_objective, obj_names);
            show_objective_combo(ui, "Z:", "clu3d_z", &mut self.z_objective, obj_names);
            if has_constraints {
                ui.separator();
                ui.checkbox(&mut self.show_infeasible, "Show Infeasible");
                ui.colored_label(
                    crate::theme::chart_colors::COLOR_UNVERIFIED(),
                    "Feasibility unverified",
                );
            }
        });

        // Cluster coloring (looks up the cache using this chart's own settings key)
        let cluster_key = self.cache_key();
        let cluster = app_state.cluster_cache.get(&cluster_key);
        let n_clusters = cluster.map(|r| r.n_clusters).unwrap_or(1).max(1);
        let has_cluster = cluster.is_some();
        let colormap = colormap_from_name(&app_state.selected_colormap);
        let cluster_color = |label: i32| -> egui::Color32 {
            if label < 0 {
                return egui::Color32::GRAY;
            }
            colormap.sample_categorical(label as usize, n_clusters)
        };

        let (painter, rect, project, click_pos, hover_pos) = setup_3d_canvas(ui, &mut self.camera);

        draw_3d_grid(&painter, &project);
        draw_3d_axes(
            &painter,
            &project,
            [&x_name, &y_name, &z_name],
            [(x_min, x_max), (y_min, y_max), (z_min, z_max)],
        );

        // Depth-sorting all trials 3 times per frame (infeasible / other / feasible) is expensive,
        // so subsample down to the same 1500-point cap as the 2D series before drawing/sorting (M-13).
        let all_indices: Vec<u32> = (0..trial_count as u32).collect();
        let displayed = downsample_indices_to_cap(&all_indices, MAX_SCATTER_POINTS);

        // Collect points
        let show_infeasible = self.show_infeasible;
        let mut feasible_pts: Vec<DepthPoint> = Vec::with_capacity(displayed.len());
        let mut infeasible_pts: Vec<DepthPoint> = Vec::new();
        // Feasible solutions outside the clustering target (non-Pareto-front) -> drawn semi-transparent in the background
        let mut other_pts: Vec<DepthPoint> = Vec::new();
        // For left-click point hit testing (trial_id, row, and screen coordinates of drawn points)
        let mut candidates: Vec<(u32, usize, egui::Pos2)> = Vec::with_capacity(displayed.len());

        for &idx in &displayed {
            let i = idx as usize;
            let xv = x_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
            let yv = y_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
            let zv = z_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
            // normalize -> project is a shared helper (D-1).
            let (pos, depth) = project_value_3d(&project, [xv, yv, zv], ranges);
            let trial_id = view.trial_ids.get(i).copied().unwrap_or(i as u32);

            if !feas.is_feasible(i) {
                if show_infeasible
                    || feas.state(i) == tdashboard_analysis::dataframe::FeasibilityState::Unverified
                {
                    infeasible_pts.push(DepthPoint {
                        pos,
                        depth,
                        color: crate::theme::color_compute::trial_point_color(
                            filter,
                            trial_id,
                            if feas.state(i)
                                == tdashboard_analysis::dataframe::FeasibilityState::Unverified
                            {
                                crate::theme::chart_colors::COLOR_UNVERIFIED()
                            } else {
                                COLOR_INFEASIBLE()
                            },
                        ),
                        radius: 3.0,
                    });
                    candidates.push((trial_id, i, pos));
                }
                continue;
            }

            candidates.push((trial_id, i, pos));

            let label = cluster.and_then(|r| r.labels.get(i).copied()).unwrap_or(0);

            if has_cluster && label < 0 {
                // Already clustered but not on the Pareto front -> draw semi-transparent
                other_pts.push(DepthPoint {
                    pos,
                    depth,
                    color: crate::theme::color_compute::trial_point_color(
                        filter,
                        trial_id,
                        COLOR_NON_PARETO_DIM(),
                    ),
                    radius: 2.5,
                });
            } else {
                feasible_pts.push(DepthPoint {
                    pos,
                    depth,
                    color: crate::theme::color_compute::trial_point_color(
                        filter,
                        trial_id,
                        cluster_color(label),
                    ),
                    radius: 3.5,
                });
            }
        }

        draw_depth_sorted_points(&painter, &mut infeasible_pts, None);
        draw_depth_sorted_points(&painter, &mut other_pts, None);
        draw_depth_sorted_points(&painter, &mut feasible_pts, None);

        if !has_cluster && !self.computing {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Click Run to compute clusters",
                egui::FontId::proportional(13.0),
                egui::Color32::from_rgb(180, 180, 180),
            );
        }

        // Derives the cluster number from the row index ("—" for unclustered / non-Pareto-front).
        let cluster_str_for = |row: usize| -> String {
            let label = cluster
                .and_then(|r| r.labels.get(row).copied())
                .unwrap_or(-1);
            if has_cluster && label >= 0 {
                label.to_string()
            } else {
                "—".to_string()
            }
        };
        show_hover_and_click_detail(
            ui,
            view,
            &candidates,
            hover_pos,
            click_pos,
            "cluster3d_hover_tooltip",
            &mut self.detail_modal,
            |row| {
                let mut rows = vec![
                    axis_row(&x_name, x_col, row),
                    axis_row(&y_name, y_col, row),
                    axis_row(&z_name, z_col, row),
                    ("Cluster".to_string(), cluster_str_for(row)),
                ];
                push_feasible_row(&mut rows, feas, row);
                rows
            },
            |row| {
                let mut context = vec![("Cluster".to_string(), cluster_str_for(row))];
                push_feasible_row(&mut context, feas, row);
                context
            },
        );

        // Draws the detail modal.
        if self.detail_modal.is_open() {
            self.detail_modal.show(
                ui,
                view,
                &ctx.meta.param_names,
                obj_names,
                &app_state.artifact_map,
            );
        }
    }

    /// Assembles a bundle of mutable references to the settings/runtime-state fields (for delegating to shared logic).
    fn controls(&mut self) -> ClusterControls<'_> {
        ClusterControls {
            k: &mut self.k,
            target_space: &mut self.target_space,
            k_mode: &mut self.k_mode,
            init_strategy: &mut self.init_strategy,
            elbow_max_k: &mut self.elbow_max_k,
            computing: &mut self.computing,
            pending_compute: &mut self.pending_compute,
            last_error: &mut self.last_error,
        }
    }

    /// Draws the clustering settings UI (k / mode / space / Init / Run).
    /// Same feel as 2D's ClusterScatter::show_header.
    fn show_cluster_controls(&mut self, ui: &mut egui::Ui, pareto_count: usize) {
        self.controls()
            .show_controls(ui, pareto_count, "cluster_scatter_3d", true);
    }

    fn try_queue_compute(&mut self, pareto_count: usize) {
        self.controls().try_queue_compute(pareto_count);
    }

    pub fn set_error(&mut self, err: crate::state::messages::ClusterUiError) {
        self.computing = false;
        self.last_error = Some(err);
    }

    pub fn clear_runtime_state(&mut self) {
        self.computing = false;
        self.pending_compute = None;
        self.last_error = None;
    }

    /// Adopts the shared clustering runtime state (computing / pending / error).
    /// Since clustering results are aggregated into `app_state.cluster_cache`, the completion
    /// state also needs to be reflected into each canvas item (which has independent WidgetStates).
    pub fn adopt_runtime_state(&mut self, src: &Self) {
        self.computing = src.computing;
        self.pending_compute = src.pending_compute.clone();
        self.last_error = src.last_error.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displayed_input_ranges_follow_provenance() {
        crate::ui::widgets::scatter_3d::range_input_tests::check(|widgets, ui, app| {
            widgets.cluster_scatter_3d.show(ui, app, None);
            widgets.cluster_scatter_3d.range_computations
        });
    }

    #[test]
    fn cluster_scatter_3d_default_axes() {
        let w = ClusterScatter3D::default();
        assert_eq!(w.x_objective, 0);
        assert_eq!(w.y_objective, 1);
        assert_eq!(w.z_objective, 2);
        assert!(w.show_infeasible);
        assert_ne!(w.camera.rotation, [0.0, 0.0, 0.0, 1.0]);
    }
}
