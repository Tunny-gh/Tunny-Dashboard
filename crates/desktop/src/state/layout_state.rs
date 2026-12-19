use std::collections::BTreeSet;

use super::{app_state::StudyView, filter::TrialSelection};

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ChartId {
    ParetoScatter2D,
    ParetoScatter3D,
    ParallelCoordinates,
    ScatterMatrix,
    ImportanceChart,
    PdpChart,
    PdpChart2D,
    OptimizationHistory,
    ConstraintHistory,
    BrokenConstraints,
    ConvergenceIndicators,
    SensitivityHeatmap,
    ClusterScatter,
    ClusterScatter3D,
    McdmScatterChart,
    McdmScatterChart3D,
    SliceChart,
    ObservedContour,
    SurrogateOpt,
    Robustness,
    Histogram,
    BoxPlot,
    ViolinPlot,
    CorrelationMatrix,
    ArtifactGallery,
    ArtifactAnimation,
    RadarComparison,
    ComparisonTable,
    RepresentativeSelection2D,
    RepresentativeSelection3D,
    PcaBiplot,
    SomMap,
    Dendrogram,
    ResponseSurface3D,
    IntermediateValues,
    Timeline,
    EdfPlot,
    RankPlot2D,
    RankPlot3D,
    SurrogateCompare,
}

impl ChartId {
    /// Enumeration of all charts. Used only by help/panel exhaustiveness tests.
    #[cfg(test)]
    pub fn all() -> &'static [ChartId] {
        &[
            ChartId::ParetoScatter2D,
            ChartId::ParetoScatter3D,
            ChartId::ParallelCoordinates,
            ChartId::ScatterMatrix,
            ChartId::ImportanceChart,
            ChartId::PdpChart,
            ChartId::PdpChart2D,
            ChartId::OptimizationHistory,
            ChartId::ConstraintHistory,
            ChartId::BrokenConstraints,
            ChartId::ConvergenceIndicators,
            ChartId::SensitivityHeatmap,
            ChartId::ClusterScatter,
            ChartId::ClusterScatter3D,
            ChartId::McdmScatterChart,
            ChartId::McdmScatterChart3D,
            ChartId::SliceChart,
            ChartId::ObservedContour,
            ChartId::SurrogateOpt,
            ChartId::Robustness,
            ChartId::Histogram,
            ChartId::BoxPlot,
            ChartId::ViolinPlot,
            ChartId::CorrelationMatrix,
            ChartId::ArtifactGallery,
            ChartId::ArtifactAnimation,
            ChartId::RadarComparison,
            ChartId::ComparisonTable,
            ChartId::RepresentativeSelection2D,
            ChartId::RepresentativeSelection3D,
            ChartId::PcaBiplot,
            ChartId::SomMap,
            ChartId::Dendrogram,
            ChartId::ResponseSurface3D,
            ChartId::IntermediateValues,
            ChartId::Timeline,
            ChartId::EdfPlot,
            ChartId::RankPlot2D,
            ChartId::RankPlot3D,
            ChartId::SurrogateCompare,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            ChartId::ParetoScatter2D => "Pareto Scatter 2D",
            ChartId::ParetoScatter3D => "Pareto Scatter 3D",
            ChartId::ParallelCoordinates => "Parallel Coordinates",
            ChartId::ScatterMatrix => "Scatter Matrix",
            ChartId::ImportanceChart => "Importance Chart",
            ChartId::PdpChart => "PDP Chart",
            ChartId::PdpChart2D => "PDP Chart 2D",
            ChartId::OptimizationHistory => "Optimization History",
            ChartId::ConstraintHistory => "Constraint History",
            ChartId::BrokenConstraints => "Broken Constraints",
            ChartId::ConvergenceIndicators => "Convergence Indicators",
            ChartId::SensitivityHeatmap => "Sensitivity Heatmap",
            ChartId::ClusterScatter => "Cluster Scatter 2D",
            ChartId::ClusterScatter3D => "Cluster Scatter 3D",
            ChartId::McdmScatterChart => "MCDM Scatter Chart 2D",
            ChartId::McdmScatterChart3D => "MCDM Scatter Chart 3D",
            ChartId::SliceChart => "Slice Chart",
            ChartId::ObservedContour => "Observed Contour",
            ChartId::SurrogateOpt => "Surrogate Optimizer",
            ChartId::Robustness => "Robustness",
            ChartId::Histogram => "Histogram",
            ChartId::BoxPlot => "Box Plot",
            ChartId::ViolinPlot => "Violin Plot",
            ChartId::CorrelationMatrix => "Correlation Matrix",
            ChartId::ArtifactGallery => "Artifact Gallery",
            ChartId::ArtifactAnimation => "Artifact Animation",
            ChartId::RadarComparison => "Radar Comparison",
            ChartId::ComparisonTable => "Comparison Table",
            ChartId::RepresentativeSelection2D => "Representative Selection 2D",
            ChartId::RepresentativeSelection3D => "Representative Selection 3D",
            ChartId::PcaBiplot => "PCA Biplot",
            ChartId::SomMap => "SOM Map",
            ChartId::Dendrogram => "Dendrogram",
            ChartId::ResponseSurface3D => "Response Surface 3D",
            ChartId::IntermediateValues => "Intermediate Values",
            ChartId::Timeline => "Timeline",
            ChartId::EdfPlot => "EDF",
            ChartId::RankPlot2D => "Rank Plot 2D",
            ChartId::RankPlot3D => "Rank Plot 3D",
            ChartId::SurrogateCompare => "Compare Surrogates",
        }
    }

    /// Supplementary description (legend) shown next to the chart title. `None` if
    /// there isn't one.
    pub fn subtitle(&self) -> Option<&'static str> {
        match self {
            ChartId::ScatterMatrix => Some(
                "Lower-left: scatter plots / Upper-right: Pearson correlation / Diagonal: histograms",
            ),
            ChartId::Robustness => Some("MC noise propagation"),
            ChartId::RadarComparison => Some("Pinned-trial profiles"),
            ChartId::ComparisonTable => Some("Pinned trials side by side"),
            ChartId::PcaBiplot => Some("Scores + loadings"),
            ChartId::SomMap => Some("Topology-preserving map"),
            ChartId::ResponseSurface3D => Some("Surrogate slice viewer"),
            ChartId::IntermediateValues => Some("Learning curves per trial"),
            ChartId::Timeline => Some("Trial execution timeline"),
            ChartId::EdfPlot => Some("Empirical distribution of objective values"),
            ChartId::RankPlot2D => Some("Param pairs colored by objective rank"),
            ChartId::RankPlot3D => Some("Param triples colored by objective rank"),
            ChartId::SurrogateCompare => Some("CV metrics & prediction overlay"),
            _ => None,
        }
    }
}

// ----------------------------------------
// PanelItem — a unified type for widgets that can be placed on the canvas
// 🔵 From user interviews (making charts and tables D&D targets)
// ----------------------------------------
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PanelItem {
    /// Wraps an existing chart
    Chart(ChartId),
    /// The trial list table, made into a widget from the old BottomPanel
    TrialTable,
}

impl PanelItem {
    /// Display label (used in the right panel list, cell headers, etc.)
    pub fn label(&self) -> &'static str {
        match self {
            PanelItem::Chart(id) => id.label(),
            PanelItem::TrialTable => "Trial Table",
        }
    }

    /// Supplementary description (legend) shown next to the cell title. `None` if
    /// there isn't one.
    pub fn subtitle(&self) -> Option<&'static str> {
        match self {
            PanelItem::Chart(id) => id.subtitle(),
            PanelItem::TrialTable => None,
        }
    }
}

// ----------------------------------------
// DragPayload — a unified type for D&D payloads
// 🔵 From user interviews (D&D move) + existing PanelItem D&D
// ----------------------------------------
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DragPayload {
    /// New placement from the right panel
    NewWidget(PanelItem),
}

impl DragPayload {
    /// Extracts the PanelItem from the payload
    pub fn item(&self) -> &PanelItem {
        match self {
            DragPayload::NewWidget(item) => item,
        }
    }
}

// ----------------------------------------
// RightPanelState — the right panel's open/closed and size state
// 🔵 From user interviews (hamburger menu)
// ----------------------------------------
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RightPanelState {
    /// Open/closed state, toggled by the hamburger menu
    pub is_open: bool,
    /// Panel width (resizable by drag)
    pub width: f32,
    /// The X coordinate of the panel's left edge as actually drawn in the most
    /// recent frame.
    /// Icon tiles can be drawn wider than `width` and get shifted left by egui's
    /// constrain, so the hover-close check uses this measured value rather than the
    /// configured value. `None` before drawing (not yet set).
    #[serde(skip)]
    pub last_rendered_left_x: Option<f32>,
}

impl Default for RightPanelState {
    fn default() -> Self {
        Self {
            is_open: false,
            width: 200.0,
            last_rendered_left_x: None,
        }
    }
}

// ----------------------------------------
// CanvasItem — a single widget freely placed on the canvas
// Has a unique ID so the same widget can be placed multiple times.
// Coordinates and size are in world coordinates (values on an infinite plane).
// ----------------------------------------
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CanvasItem {
    /// Unique instance ID (supports multiple placements)
    pub id: u64,
    /// The placed widget
    pub content: PanelItem,
    /// Top-left position in world coordinates
    pub x: f32,
    pub y: f32,
    /// Size in world coordinates
    pub w: f32,
    pub h: f32,
    #[serde(skip)]
    pub(crate) trial_selection: TrialSelection,
}

impl CanvasItem {
    pub(crate) fn rect(&self) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(self.x, self.y), egui::vec2(self.w, self.h))
    }
}

// ----------------------------------------
// CanvasLayout — state of the freely-placed canvas
// The order of items is the z-order (last is frontmost). pan/zoom is the viewport
// transform.
// ----------------------------------------
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CanvasLayout {
    pub items: Vec<CanvasItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    groups: Vec<CanvasGroup>,
    #[serde(skip)]
    selected_widgets: BTreeSet<u64>,
    #[serde(skip)]
    selected_group_members: BTreeSet<u64>,
    #[serde(skip)]
    pub(crate) drag: Option<CanvasDrag>,
    #[serde(skip)]
    pub(crate) group_rename: Option<CanvasGroupRename>,
    /// Next ID to assign
    pub next_id: u64,
    /// Translation of the viewport transform (screen-coordinate offset)
    pub pan_x: f32,
    pub pan_y: f32,
    /// Scale of the viewport transform (default 1.0)
    pub zoom: f32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct CanvasGroup {
    pub name: String,
    pub members: BTreeSet<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default = "filters_shared_by_default")]
    pub share_filters: bool,
    #[serde(skip)]
    pub trial_selection: TrialSelection,
}

impl ChartId {
    pub(crate) fn supports_region_selection(&self) -> bool {
        matches!(
            self,
            Self::ParetoScatter2D
                | Self::RepresentativeSelection2D
                | Self::OptimizationHistory
                | Self::ConstraintHistory
                | Self::ClusterScatter
                | Self::RankPlot2D
                | Self::PcaBiplot
                | Self::McdmScatterChart
                | Self::SliceChart
        )
    }

    pub(crate) fn supports_trial_filter(&self) -> bool {
        self.supports_region_selection()
            || matches!(
                self,
                Self::ParallelCoordinates
                    | Self::ParetoScatter3D
                    | Self::SomMap
                    | Self::RepresentativeSelection3D
            )
    }
}

fn filters_shared_by_default() -> bool {
    true
}

#[derive(Debug, Clone)]
pub(crate) struct CanvasGroupRename {
    pub member: u64,
    pub name: String,
    pub focus: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum CanvasDrag {
    Marquee(egui::Pos2),
    Group(u64),
}

impl Default for CanvasLayout {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            groups: Vec::new(),
            selected_widgets: BTreeSet::new(),
            selected_group_members: BTreeSet::new(),
            drag: None,
            group_rename: None,
            next_id: 0,
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

impl CanvasLayout {
    /// Adds a new item at world coordinates `(x, y)`. Assigns and returns a unique ID.
    pub fn add(&mut self, content: PanelItem, x: f32, y: f32, w: f32, h: f32) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(CanvasItem {
            id,
            content,
            x,
            y,
            w,
            h,
            trial_selection: TrialSelection::default(),
        });
        id
    }

    /// Removes the item with the given ID.
    pub fn remove(&mut self, id: u64) {
        self.items.retain(|it| it.id != id);
        self.selected_widgets.remove(&id);
        self.selected_group_members.remove(&id);
        self.groups.retain_mut(|group| {
            if group.members.remove(&id) {
                group.trial_selection.remove_sources(|member| member != id);
            }
            !group.members.is_empty()
        });
    }

    pub(crate) fn groups(&self) -> &[CanvasGroup] {
        &self.groups
    }

    pub(crate) fn group_for(&self, member: u64) -> Option<&CanvasGroup> {
        self.groups
            .iter()
            .find(|group| group.members.contains(&member))
    }

    pub(crate) fn shares_filters(&self, member: u64) -> bool {
        self.group_for(member)
            .is_some_and(|group| group.share_filters)
    }

    pub(crate) fn trial_selection(&self, member: u64) -> Option<&TrialSelection> {
        if let Some(group) = self.group_for(member).filter(|group| group.share_filters) {
            return Some(&group.trial_selection);
        }
        self.items
            .iter()
            .find(|item| item.id == member)
            .map(|item| &item.trial_selection)
    }

    pub(crate) fn trial_selection_mut(&mut self, member: u64) -> Option<&mut TrialSelection> {
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|group| group.share_filters && group.members.contains(&member))
        {
            return Some(&mut group.trial_selection);
        }
        self.items
            .iter_mut()
            .find(|item| item.id == member)
            .map(|item| &mut item.trial_selection)
    }

    pub(crate) fn selected_trial_scope(&self) -> Option<u64> {
        let shared_scope = |member| {
            self.group_for(member)
                .filter(|group| group.share_filters)
                .and_then(|group| group.members.first().copied())
        };
        let mut scopes = self
            .selected_widgets
            .iter()
            .map(|&member| Some(shared_scope(member).unwrap_or(member)))
            .chain(
                self.selected_group_members
                    .iter()
                    .map(|&member| shared_scope(member)),
            );
        let first = scopes.next().flatten()?;
        scopes.all(|scope| scope == Some(first)).then_some(first)
    }

    fn trial_selections_mut(&mut self) -> impl Iterator<Item = &mut TrialSelection> {
        self.groups
            .iter_mut()
            .map(|group| &mut group.trial_selection)
            .chain(self.items.iter_mut().map(|item| &mut item.trial_selection))
    }

    pub(crate) fn clear_trial_selections(&mut self) {
        for selection in self.trial_selections_mut() {
            *selection = TrialSelection::default();
        }
    }

    pub(crate) fn refresh_trial_selections(&mut self, view: &StudyView) {
        if self
            .trial_selections_mut()
            .any(|selection| selection.needs_refresh())
        {
            let live = view.trial_ids.iter().copied().collect();
            let mut front = None;
            for selection in self.trial_selections_mut() {
                selection.refresh(&live, &mut || {
                    front
                        .get_or_insert_with(|| std::sync::Arc::new(view.front_ids()))
                        .clone()
                });
            }
        }
    }

    pub(crate) fn rename_group(&mut self, member: u64, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(group) = self.group_for_mut(member) {
            group.name = name.to_owned();
        }
    }

    pub(crate) fn set_group_color(&mut self, member: u64, color: Option<[u8; 3]>) {
        if let Some(group) = self.group_for_mut(member) {
            group.color = color;
        }
    }

    pub(crate) fn group_for_mut(&mut self, member: u64) -> Option<&mut CanvasGroup> {
        self.groups
            .iter_mut()
            .find(|group| group.members.contains(&member))
    }

    pub(crate) fn is_selected(&self, id: u64) -> bool {
        self.is_widget_selected(id) || self.is_group_selected(id)
    }

    pub(crate) fn is_widget_selected(&self, id: u64) -> bool {
        self.selected_widgets.contains(&id)
    }

    pub(crate) fn is_group_selected(&self, member: u64) -> bool {
        self.selected_group_members.contains(&member)
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selected_widgets.clear();
        self.selected_group_members.clear();
    }

    pub(crate) fn select_item(&mut self, id: u64) {
        self.clear_selection();
        self.selected_widgets.insert(id);
    }

    pub(crate) fn toggle_item_selection(&mut self, id: u64) {
        if !self.selected_widgets.remove(&id) {
            self.selected_widgets.insert(id);
        }
    }

    pub(crate) fn select_group(&mut self, member: u64) {
        self.clear_selection();
        self.toggle_group_selection(member);
    }

    pub(crate) fn toggle_group_selection(&mut self, member: u64) {
        let Some(group) = self
            .groups
            .iter()
            .find(|group| group.members.contains(&member))
        else {
            return;
        };
        if self.selected_group_members.contains(&member) {
            self.selected_group_members
                .retain(|id| !group.members.contains(id));
        } else {
            self.selected_group_members.extend(&group.members);
        }
    }

    pub(crate) fn select_in_rect(&mut self, rect: egui::Rect) {
        self.selected_widgets = self
            .items
            .iter()
            .filter(|item| rect.intersects(item.rect()))
            .map(|item| item.id)
            .collect();
        self.selected_group_members.clear();
        for group in &self.groups {
            if !group.members.is_disjoint(&self.selected_widgets) {
                self.selected_group_members.extend(&group.members);
            }
        }
        self.selected_widgets
            .retain(|id| !self.selected_group_members.contains(id));
    }

    pub(crate) fn can_group_selection(&self) -> bool {
        self.can_group_widgets(&self.expanded_selection())
    }

    fn can_group_widgets(&self, selection: &BTreeSet<u64>) -> bool {
        selection.len() > 1 && self.groups.iter().all(|group| &group.members != selection)
    }

    fn expanded_selection(&self) -> BTreeSet<u64> {
        let mut selection: BTreeSet<_> = self
            .selected_widgets
            .union(&self.selected_group_members)
            .copied()
            .collect();
        for group in &self.groups {
            if !group.members.is_disjoint(&self.selected_widgets) {
                selection.extend(&group.members);
            }
        }
        selection
    }

    pub(crate) fn can_ungroup_selection(&self) -> bool {
        self.groups.iter().any(|group| {
            !group.members.is_disjoint(&self.selected_group_members)
                || !group.members.is_disjoint(&self.selected_widgets)
        })
    }

    fn selected_group_to_edit(&self) -> Option<usize> {
        let mut groups = self
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| !group.members.is_disjoint(&self.selected_group_members));
        let (index, _) = groups.next()?;
        groups.next().is_none().then_some(index)
    }

    fn ungrouped_selection(&self) -> impl Iterator<Item = u64> + '_ {
        self.selected_widgets
            .iter()
            .copied()
            .filter(|&id| self.group_for(id).is_none())
    }

    pub(crate) fn can_add_selection_to_group(&self) -> bool {
        self.selected_group_to_edit().is_some() && self.ungrouped_selection().next().is_some()
    }

    pub(crate) fn add_selection_to_group(&mut self) {
        let Some(index) = self.selected_group_to_edit() else {
            return;
        };
        let additions: Vec<_> = self.ungrouped_selection().collect();
        for id in additions {
            self.groups[index].members.insert(id);
            self.selected_widgets.remove(&id);
            self.selected_group_members.insert(id);
        }
    }

    pub(crate) fn can_remove_selection_from_group(&self) -> bool {
        self.selected_group_to_edit().is_some_and(|index| {
            !self.groups[index]
                .members
                .is_disjoint(&self.selected_widgets)
        })
    }

    pub(crate) fn remove_selection_from_group(&mut self) {
        let Some(index) = self.selected_group_to_edit() else {
            return;
        };
        let group = &mut self.groups[index];
        group
            .members
            .retain(|id| !self.selected_widgets.contains(id));
        group
            .trial_selection
            .remove_sources(|id| group.members.contains(&id));
        self.selected_group_members
            .retain(|id| group.members.contains(id));
        if group.members.is_empty() {
            self.groups.remove(index);
        }
    }

    pub(crate) fn group_selection(&mut self) {
        let selection = self.expanded_selection();
        if self.can_group_widgets(&selection) {
            let first_group = self
                .groups
                .iter_mut()
                .find(|group| !group.members.is_disjoint(&selection));
            let (name, color, share_filters, trial_selection) = match first_group {
                Some(group) => (
                    group.name.clone(),
                    group.color,
                    group.share_filters,
                    std::mem::take(&mut group.trial_selection),
                ),
                None => (
                    (1..)
                        .map(|number| format!("Group {number}"))
                        .find(|name| self.groups.iter().all(|group| group.name != *name))
                        .expect("An unused group name exists"),
                    None,
                    filters_shared_by_default(),
                    TrialSelection::default(),
                ),
            };
            self.groups
                .retain(|group| group.members.is_disjoint(&selection));
            self.selected_widgets.clear();
            self.selected_group_members.clone_from(&selection);
            self.groups.push(CanvasGroup {
                name,
                members: selection,
                color,
                share_filters,
                trial_selection,
            });
        }
    }

    pub(crate) fn has_selected_groups(&self) -> bool {
        !self.selected_group_members.is_empty()
    }

    pub(crate) fn ungroup_selection(&mut self) {
        self.ungroup(true);
    }

    pub(crate) fn delete_selected_groups(&mut self) {
        self.ungroup(false);
    }

    fn ungroup(&mut self, include_selected_widgets: bool) {
        self.groups.retain(|group| {
            if group.members.is_disjoint(&self.selected_group_members)
                && (!include_selected_widgets || group.members.is_disjoint(&self.selected_widgets))
            {
                true
            } else {
                self.selected_widgets.extend(&group.members);
                false
            }
        });
        self.selected_group_members.clear();
    }

    pub(crate) fn move_item(&mut self, id: u64, delta: egui::Vec2) {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
            item.x += delta.x;
            item.y += delta.y;
        }
    }

    pub(crate) fn move_group(&mut self, member: u64, delta: egui::Vec2) {
        let Some(group) = self
            .groups
            .iter()
            .find(|group| group.members.contains(&member))
        else {
            return;
        };
        for item in self
            .items
            .iter_mut()
            .filter(|item| group.members.contains(&item.id))
        {
            item.x += delta.x;
            item.y += delta.y;
        }
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LayoutState {
    /// Layout of the freely-placed canvas
    #[serde(default)]
    pub canvas: CanvasLayout,
    /// State of the right panel
    pub right_panel: RightPanelState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_item_label_returns_chart_label() {
        let item = PanelItem::Chart(ChartId::ParetoScatter2D);
        assert_eq!(item.label(), "Pareto Scatter 2D");
        let item = PanelItem::TrialTable;
        assert_eq!(item.label(), "Trial Table");
        assert_eq!(ChartId::SurrogateOpt.label(), "Surrogate Optimizer");
    }

    // --- LayoutState tests ---

    #[test]
    fn layout_state_default_values() {
        let layout = LayoutState::default();
        assert!(!layout.right_panel.is_open); // hover-reveal: default closed
        assert_eq!(layout.right_panel.width, 200.0);
    }

    // --- CanvasLayout tests ---

    #[test]
    fn canvas_layout_default_is_empty_and_identity() {
        let c = CanvasLayout::default();
        assert!(c.items.is_empty());
        assert_eq!(c.next_id, 0);
        assert_eq!(c.pan_x, 0.0);
        assert_eq!(c.pan_y, 0.0);
        assert_eq!(c.zoom, 1.0);
    }

    #[test]
    fn canvas_layout_add_assigns_incrementing_ids() {
        let mut c = CanvasLayout::default();
        let id0 = c.add(PanelItem::TrialTable, 10.0, 20.0, 360.0, 280.0);
        let id1 = c.add(PanelItem::TrialTable, 30.0, 40.0, 360.0, 280.0);
        assert_eq!(id0, 0);
        assert_eq!(id1, 1);
        assert_eq!(c.items.len(), 2);
        assert_eq!(c.items[0].x, 10.0);
        assert_eq!(c.items[0].y, 20.0);
        assert_eq!(c.items[0].content, c.items[1].content);
        assert_ne!(c.items[0].id, c.items[1].id);
    }

    #[test]
    fn canvas_layout_remove_by_id() {
        let mut c = CanvasLayout::default();
        let id0 = c.add(PanelItem::TrialTable, 0.0, 0.0, 100.0, 100.0);
        let id1 = c.add(PanelItem::TrialTable, 0.0, 0.0, 100.0, 100.0);
        c.remove(id0);
        assert_eq!(c.items.len(), 1);
        assert_eq!(c.items[0].id, id1);
    }

    #[test]
    fn selecting_a_group_member_extends_the_selection_to_the_whole_group() {
        let mut canvas = CanvasLayout::default();
        let first = canvas.add(PanelItem::TrialTable, 0.0, 0.0, 100.0, 100.0);
        let second = canvas.add(PanelItem::TrialTable, 200.0, 0.0, 100.0, 100.0);
        let third = canvas.add(PanelItem::TrialTable, 400.0, 0.0, 100.0, 100.0);
        canvas.select_in_rect(egui::Rect::from_min_max(
            egui::Pos2::ZERO,
            egui::pos2(250.0, 50.0),
        ));
        canvas.group_selection();
        canvas.rename_group(first, "Trends");
        canvas.set_group_color(first, Some([115, 145, 114]));

        canvas.select_in_rect(egui::Rect::from_min_max(
            egui::pos2(250.0, 0.0),
            egui::pos2(450.0, 50.0),
        ));
        assert!(canvas.is_selected(first));
        canvas.group_selection();

        canvas.remove(first);
        assert_eq!(canvas.group_for(third).unwrap().name, "Trends");
        assert_eq!(
            canvas.group_for(third).unwrap().color,
            Some([115, 145, 114])
        );
        canvas.remove(second);
        assert!(canvas.group_for(third).is_some());
        canvas.remove(third);
        assert!(canvas.group_for(third).is_none());
        assert!(!canvas.can_ungroup_selection());
    }
}
