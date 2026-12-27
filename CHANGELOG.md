# Changelog

All user-facing changes to Tunny Dashboard — new features, behavior changes,
bug fixes — are documented in this file. Internal refactors, tests, and
doc-only changes are not (see [CONTRIBUTING.md](CONTRIBUTING.md#documentation)
for the full rule).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Entries are grouped under `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`,
and `Security` as needed — omit headings that have nothing under them.

## [Unreleased]

## [0.3.0]

### Added

- **Pareto Only** in Parallel Coordinates and Pareto Scatter 2D/3D intersects
  the current selection with the feasible Study front. Chart CSV and clipboard
  exports now follow the selection, including empty results.
- Preview CSV and JSONL tables in Trial Details and inspect STL and OBJ
  geometry in a dedicated offline window.
- **Representative Selection 2D and 3D** preview diverse trials using MaxMin, DPP,
  Facility Location, ProtoDash or k-Medoids. Choose additional feasible
  designs around pinned trials. Multi-objective studies start on the Pareto
  front. Teal diamonds mark new representatives. Review separation and
  coverage and apply the result in one undoable step.
- Select a canvas group and press **Delete** to dissolve the group while
  keeping its widgets in place.
- **Slice Chart** distinguishes infeasible trials and trials with unverified
  feasibility in the plot, legend and hover details. Only feasible trials can
  be highlighted as Best or Pareto.
- **Rank Plot 2D/3D**, **PCA Biplot**, **Observed Contour**, **Compare Surrogates**
  and the **Surrogate Optimizer** validation plot use circles for feasible
  trials, crosses for violations and diamonds for unverified feasibility.
- **Log X** and **Log Y** independently switch the axes of 2D plots with
  trial selection to logarithmic scales. Each axis requires positive values
  and returns to linear if a reload introduces zero or a negative value.
- **Trial Details** lists feasibility and the recorded value of each constraint
  above **User Attributes**. A dash marks a missing value.
- In **Trial Details**, click **Enlarge** below an image or click the image
  itself to fit it to the dialog. Click the enlarged image or choose
  **Back to details** to return.
- **Constraint History** shows individual constraints and total violation by
  Study trial number. **Normalize** calculates scales automatically, with
  optional manual overrides saved per Study.
  **Broken Constraints** shows feasibility by trial-number interval and uses
  automatic division by default. Both are available for Studies with
  recorded constraints in single- and multi-objective optimization and have
  distinct icons in the widget picker.
- Journal and RDB imports read Optuna 5 named constraints alongside positional
  arrays. The constraint widgets, Pareto views, and reports share the same
  recorded constraint observations and feasibility rules.
- The widget list dims charts whose Study lacks the required objectives,
  numeric parameters, trials, or recorded data. Unavailable tiles use a shaded
  background and a muted border. Hover over one to see the requirement.
  Only available widgets can be dragged onto the canvas.
- Canvas charts show a shaded card with the missing requirement when the
  current Study cannot display them. They resume in place when a compatible
  Study is selected.
- Drag across empty canvas space to select widgets, then group them with
  **Group Widgets** or **Ctrl+G**. Drag the tinted space inside a group to move
  all its widgets, or drag a widget's title bar to reposition it independently.
  Groups show their names in the upper-left corner over a translucent
  background. Use **Rename Group** or **Background Color** in the context menu
  to customize a group. Select one group and the widgets, then choose **Add to
  Group** or **Remove from Group**. Groups keep their names and colors while
  they have members. Selection borders fade outward, using pastel group colors
  and the blue widget accent. Use **Ctrl+Shift+G** or **Ungroup Widgets** to
  dissolve a group.
  Sessions save group names, colors, and membership.
- **Pareto Scatter 2D** and **Pareto Scatter 3D** overlay Study Pareto fronts
  using the **Compare** palette when the selected Studies have matching
  objectives and optimization directions.
- Left-drag with **Rectangle** or **Lasso** to select trials in Pareto Scatter
  2D, Optimization History, Constraint History, Cluster Scatter 2D, Rank Plot
  2D, PCA Biplot, MCDM Scatter Chart 2D, and Slice Chart.

### Changed

- **MCDM Scatter Chart 3D** uses only objective axes and requires at least
  three objectives. Rank determines color. Score axes remain available in 2D.
- **Selection & Comparison** groups Representative Selection, MCDM Scatter
  2D and 3D, Radar Comparison and Comparison Table in the widget picker.
- **Trial Table** and its CSV now follow the shared selection in Study order.
  A cleared filter shows all trials. A filter with no matches shows none.
  Pinning a trial no longer adds it to a filtered table. The table CSV
  omits `cluster_id`. Export the cluster scatter plot for assignments.
- **Rank Plot 2D/3D** and their CSV exports rank feasible trials by objective
  first, followed by infeasible trials in order of increasing total violation.
  Unverified trials receive the worst percentile.
- **Pareto Scatter** and **Artifact Animation** use the same total violation
  as Rank Plot. Negative constraint values no longer offset violations.
- **Compare Surrogates** anchors prediction curves on the best feasible trial
  and labels the objective-only fallback when none are feasible.
- In 2D plots with trial selection, double-click the left button to clear
  that plot's filter. Drag the middle button to zoom into a rectangle and
  double-click it to restore the full view.
- Best results, optimization history and reports use the constraints recorded
  on each trial, matching Optuna 5.1. Introducing another constraint no longer
  excludes earlier trials. A missing value remains blank in its own column.
- Grasshopper and process runs save named constraints and UTC timestamps,
  including when resuming a legacy Journal. Offset-aware timestamps display
  in local time and older timestamps retain their original clock time.
- Large Optuna Journal Studies load faster, and the canvas skips chart work
  outside the viewport. Moving widgets, selecting groups, and resizing the
  window do less work when charts contain many trials. Parallel Coordinates
  uses a smaller rendering sample during these interactions. Trial Table
  shows bounded previews of large user attributes, with full values available
  in Trial Details and CSV exports.
- Window resizing on software graphics adapters draws fewer
  trial markers in Optimization History and Pareto Scatter 2D and fewer
  lines in Parallel Coordinates. Normal chart detail returns when resizing ends.
  Optimization History also draws flat stretches of Best Value as single segments.
- Dense Parallel Coordinates canvas charts cache their line layers on software
  graphics adapters, reducing the delay on the first window resize.
- Group filters combine conditions from individual widgets, including Parallel
  Coordinates and SOM Map. Group tabs provide **Share Filters**, **Undo**,
  **Redo**, and **Clear Selection**. Turn off sharing to explore different
  selections within the same group. Each filtering widget can clear its own
  condition.
- Widgets with trial selection offer a **Selection** menu in their title bars.
  The **Actions** menu lists save, copy, and help commands.
- Optimization History, Timeline, and Intermediate Values dim trials outside the
  group selection. History computes Best Value and Moving Average from selected
  trials and shows their original trial numbers. Artifact Gallery follows
  the selection in every mode. Distribution and correlation
  charts, Scatter Matrix, EDF, and Observed Contour use selected observations.
  More scatter plots highlight the selection, and Artifact Animation filters its
  playback and GIF frames to selected trials.
- Canvas widgets have rounded corners on their frames and title bars.
- Widget tiles in the right panel have rounded borders that show where to start
  dragging them onto the canvas. Hovering shows a thicker blue outline that
  fades outward like the selection outline on canvas widgets.
- Pan the canvas by dragging empty space with the right or middle mouse button.
- Scroll over the canvas background to zoom around the pointer.
- **Compare** lists only Studies with the same objective names and optimization
  directions as the current Study, regardless of objective order.
- Selecting a Study in an open Optuna Journal reads its indexed records, reducing
  the wait for trials in large multi-Study files.
- Interactive 2D chart legends choose the corner with the fewest overlaps with
  visible data. Their position adapts when users zoom, pan, or hide series.

### Removed

- Removed **MCDM Ranking** and the **Trial Table** mode selector. Click a
  point in an MCDM or cluster scatter plot to see its rank or cluster.
- Removed the left panel, including its parameter sliders, Study Info, and
  single-objective Convergence card.

### Fixed

- Histograms keep bin edges finite across extreme ranges and count values on
  interior boundaries in the bin that starts there.

- Widget tiles in the right panel highlight as soon as they scroll under the
  pointer. The panel loads icon graphics as they come into view, reducing the
  work needed to open it.
- Pareto Scatter 2D, Slice Chart, Optimization History, 1D PDP, and Observed
  Contour 2D label their axes with the plotted objectives or parameters. Box
  and violin plots show the grouping variable below their category labels.
  Importance Charts and Dendrogram label their axes.
- Windows source builds using Cargo 1.100 place the LightGBM DLL beside the
  executable so the app starts from `cargo run` and editor tasks.
- Opening an Optuna Journal now restores Study IDs and trials correctly after a
  Study is deleted and recreated with the same name. Deleted Studies are omitted
  from the Study list. Reloading clears the current view if its Study was deleted.

### Security

- Remove `zbus` from Linux and BSD desktop builds by updating the file
  dialog backend and disabling native AccessKit integration on those
  unsupported platforms. Windows and macOS retain native accessibility.
- Update the bundled SQLite, zlib, and URL parsing dependencies to patched
  releases. Update the Gaussian process dependencies to remove the unused ZIP
  dependency.

## [0.2.0] - 2026-11-03

### Added

- Importance Charts default to ALL objectives for multi-objective studies, with
  grouped, color-keyed bars, a shared numeric axis, theme-aware guides and
  parameter separators. ALL uses a horizontally wrapping objective/fit legend
  and thinner, compactly spaced result bars for larger comparisons.
  Run reuses cached results and computes missing objectives
  in the background. Fit scores and failures are identified per objective;
  partial CSV export includes only available successful scores and is explicitly
  indicated in the chart.

- Parallel Coordinates has a per-chart, session-persisted Line width slider
  (0.5–3.0 points, default 0.8). It adjusts rows passing all active brushes, or
  all rendered rows when no brushes are active; outside lines stay at 0.8 points.

- Generic-process and Grasshopper optimization can explicitly add new results to
  an existing Study through `load_if_exists` or the default-OFF GUI option. Each
  invocation starts a fresh optimizer; this is not history-aware resume.

- Artifact Animation is an independently configurable canvas widget for PNG/JPEG
  trial artifacts, with Study-local playback, optional trial values and cached
  trial-prefix Pareto/history plots on fixed axes. Export GIF captures the same
  content presentation through a protected snapshot, with responsive cancellation
  and background encoding; controls and surrounding panels are excluded.

- `-a` / `--artifact <directory>` sets a session-wide artifact root independently
  of `--input`. It requires an existing directory; GUI Artifacts selections take
  priority across source changes, study switches, and reload. DesignExplorer-format
  CSV `img` paths resolve against the explicit root while preserving trial associations.
- **Rank Plot 3D** displays three distinct parameters with objective rank colors,
  shared 3D navigation, hover details, Trial Detail, and full-row CSV export.
  The two-parameter chart is named **Rank Plot 2D**; both use the same rank and
  Best/Worst color semantics.
- Trial User Attributes now retain and display every JSON value, including
  booleans, null, arrays, and objects, in one column per attribute key by default across
  trial details, the All Trials table, CSV export, and HTML reports.
- An **Expand lists** checkbox in All Trials adds `key[0]`, `key[1]`, and later
  array element columns. Trial details can also expand array attributes into
  indexed rows. The All Trials CSV export follows the checkbox setting.
- Trial details now show numeric and text User Attributes. The All Trials table
  and its CSV export include attribute columns, controlled by a visible-on-default
  **User attrs** checkbox.

### Changed

- Artifact Animation's Frame skip is shared by widget preview and GIF export.
  Playback, stepping, seeking, looping, and prefetch follow the same selected
  chronological sequence, including both endpoints. Changing skip preserves the
  current selected image or moves to its nearest selected predecessor. Trial
  numbers and full trial-prefix analysis are unchanged.

- Artifact Animation uses one live/GIF display duration (20–10000 ms in 10 ms
  steps, default 330 ms), with a logarithmic slider, numeric input, and reference
  FPS. Shared frame skipping preserves both endpoints and all trial-prefix
  observations, and shows frame count and duration. Display/DPI-aware images are
  reused across Animation widgets within a shared 256 MiB estimated retained
  resource budget, with chronological prefetch and safe seek/invalidation.

- Grasshopper/Rhino.Compute offers NSGA-II, CMA-ES, BO-GP-FITC, BO-GP-VFE, and
  Random. BO (Bayesian optimization) fits the explicitly chosen GP, with EI for
  one objective and EHVI for multiple objectives; GP Auto selection is removed
  from this workflow. Surrogate Optimizer Auto is unchanged. CMA-ES is
  single-objective only, starts from saved slider values, and exposes generations
  (default 10) with an upper evaluation budget of `1 + lambda * generations`.
  It reuses bound/precision handling, seed, parallelism, constraint penalties,
  actual-value journal recording, and cancellation.

- Box Plot and Violin Plot share a single Value, optional Group by, and global
  Normalize selection. Grouping supports categorical and explicitly declared
  Optuna integer/stepped parameters, not continuous parameters or CSV numeric
  parameters without distribution metadata. Missing/non-finite data is excluded;
  categorical identity and presence are retained, including empty-string choices.
  Box plots include singleton/constant groups; violins report omitted groups.
  CSV exports use the displayed groups and scale, and distribution caches refresh
  when the underlying study snapshot changes.

- Spearman and Ridge sensitivity now evaluate numerical parameters only. Nominal
  categorical parameters (including numeric-looking Optuna choices) are explicitly
  marked `Unsupported (categorical)` in charts, heatmaps, CSV and reports, never
  scored or ranked. Ridge R² is labeled numerical-only and is absent when no
  numerical parameters are supported. Existing numerical missingness handling is unchanged.

- Auto surrogate selection now prefers Ridge, LightGBM, GP-FITC, then GP-VFE
  among candidates within an inclusive absolute mean CV R² gap of 0.01 from
  the maximum finite score. This explicit preference is not a universal cost
  ranking; failed and non-finite candidates remain excluded.
- Adaptive sampling now selects only GP-FITC then GP-VFE before final fitting,
  because both single-objective EI and multi-objective EHVI require predictive
  variance. The same inclusive 0.01 tolerance is measured against the best finite
  eligible GP score, not unrestricted Auto's best score. No finite eligible GP
  remains an error; reports list only evaluated GPs. This is an interim exception;
  unrestricted adaptive Auto is tracked in #211. Adaptive fitting shares run
  cancellation while keeping trial progress counters separate.
- Trial details now use aligned key/value rows with subtle stripes and separators,
  clearer section boundaries, and indented array elements. Expanded arrays show
  an item count in the parent row.

### Fixed

- Trial Table All Trials refreshes selected and pinned rows after input replacement
  or reordering, including equal-sized changes. Row clicks and pins continue to
  target the correct global trial identity while preserving original input order.

- Histogram refreshes bins, mean/median, and distribution fits when the displayed
  input changes, including same-name, same-row-count revisions and source
  replacements, while preserving column, bin, and fit controls.

- Timeline and its CSV export retain recorded Journal inline completion times
  instead of showing falsely long execution intervals. COMPLETE, PRUNED, and
  FAIL trials without completion timestamps are omitted rather than extended
  to the study's latest timestamp; RUNNING's provisional interval is unchanged.

- Logarithmic axes in Slice, Optimization History, Intermediate Values, and EDF
  show readable original-value labels even within a single decade. Rounded ticks
  near the upper end, label precision, and subtle minor grids adapt to the visible
  range and available space.

- Parallel Coordinates rescales line colors to finite feasible values passing all
  active brushes, including all selected rows regardless of downsampling. Clearing
  brushes restores the full feasible color scale without changing axis ranges.

- Cluster Scatter 3D and Pareto Scatter 3D refresh axis ranges and projected points
  when the displayed input changes, including same-size updates and Study/source
  switches, while preserving camera and local view controls.

- Correlation Matrix refreshes coefficients and column labels when the displayed
  input or selected columns change, including same-size replacements and same-name
  Studies from different sources, while preserving method and column-group controls.

- Parallel Coordinates brushes exclude missing and nonfinite numeric observations
  on actively brushed axes, including axes with constant ranges. Inactive axes do
  not filter trials.

- MCDM 2D and 3D scatter plots refresh score coordinates, picking positions, and
  axis ranges after a new accepted result even when the ranking is unchanged,
  while preserving rank colors and widget controls/camera.

- Journal recording rejects duplicate Study names by default instead of returning
  an ID that cannot be read back. Explicit reuse requires matching objective
  counts and ordered directions, preserves existing objective names and trials,
  and continues global and Study-local numbering. Legitimate rejected Optuna
  creation attempts do not consume Study IDs. Unsafe append prefixes are rejected
  without automatic repair; no parallel-writer or complete corruption detection
  guarantee is added.

- Reports select finite objective rows before computing nondominance, so
  recorded infinities cannot eliminate finite front candidates. Constrained
  reports use clearly labeled objective-only candidates when no finite verified
  feasible rows exist, without changing recorded observations or feasible counts.

- Journal loading now preserves recorded numeric infinity and NaN in objectives,
  intermediate values and user attributes instead of conflating them with JSON
  null. CSV numeric user attributes retain nonfinite observations through the
  owned Study handoff; numerical analyses keep their existing finite-input policies.
- Late Journal metric names replace objective labels without losing streaming
  column layout, and repeated objective labels retain separate indexed values.
  CSV artifact resolution uses the shared root-containment check.

- PostgreSQL and MySQL Study loading now reads related metadata, trial data and
  supplementary information in one read-only repeatable-read transaction, avoiding
  mixed results during concurrent updates. Acquisition ends before DataFrame
  conversion or analysis; MySQL snapshot validation covers ordinary Optuna-created
  InnoDB tables.

- SQLite Study loading now reads metadata, trial data and supplementary information
  from one database snapshot, avoiding mixed results when a writer commits during
  acquisition. The read transaction ends before DataFrame conversion or analysis.

- The public RDB/SQLite fingerprint API now detects COMPLETE trial user-attribute
  insertions and updates, and constraint insertions and updates across all trial
  states, even when trial counts, states and intermediate-record counts do not change.

- Journal loading now retains user attributes and replacement constraint results
  recorded after COMPLETE, PRUNED or FAIL, correcting earlier displayed rows and
  all-state feasibility evidence in batches without delaying the initial results.

- Artifact Animation starts the next trial-prefix preparation as soon as a cached
  frame becomes ready, avoiding an extra loading wait during deadline-driven playback.

- Grasshopper BO-GP-FITC and BO-GP-VFE now report the original journal write
  failure instead of an insufficient-successful-evaluations or surrogate-fit
  error, preserving already written successful and started trial records.

- Rank Plot 3D now fills the remaining chart area and resizes with the widget,
  with its vertical Best/Worst legend overlaid inside the canvas's right edge.

- MCDM Ranking bar labels now show Study-local trial numbers for TOPSIS, VIKOR,
  PROMETHEE I, and PROMETHEE II, matching tables and trial details while preserving
  failed/pruned trial gaps. Ranking order and Top N do not renumber trials; an
  unavailable trial number falls back to the original Study-view row index.

- Artifact Gallery cards and Trial Table Cluster mode display Study-local trial
  numbers consistently, preserving gaps from failed or pruned trials. Trial Table
  headers use **Trial Number**, and related trial labels fall back to the row index
  when a trial number is unavailable. Artifact associations and trial interactions
  continue to use internal global IDs.

- Scatter Matrix histograms now place extreme finite observations in the correct
  bins even when the difference between their endpoints overflows.

- Scatter Matrix histograms now derive bin ranges and counts only from finite
  observations, excluding missing (NaN) and infinite values. Columns with no
  finite observations show no bars; constant columns count only finite values.

- Scatter Matrix row and column labels now refresh after font atlas recreation,
  DPI changes, and theme changes instead of retaining stale text layouts.

- Artifact Gallery scopes Artifact # to the current study in All, Cluster, and
  MCDM modes. The zero-based "of up to" bound now matches the selector maximum;
  switching studies clamps invalid indices while preserving valid selections,
  and studies with at most one artifact per trial use index 0 without a selector.

- Artifact Gallery now reads artifact metadata embedded in Journal trial creation
  records, associating images with the correct global trial IDs across studies,
  including trials with no artifacts and non-COMPLETE states.
  Local Journals automatically load an adjacent `artifacts` folder. Artifact
  folders and scan results survive Study switches within the same storage;
  opening a storage or choosing New clears storage results and automatically
  discovered folders and ignores older scans, while explicit GUI/CLI roots remain
  session-wide and take priority over adjacent-folder discovery.

- Parallel Coordinates Plot axis names now refresh with the font atlas and DPI,
  and reserve their full horizontal or rotated bounds to avoid clipping outer
  labels when chart space is sufficient (#216).

- MCDM rankings reject negative criterion weights instead of accepting them or
  silently replacing them with uniform weights. Nonnegative weights retain their
  existing normalization, including uniform weights for a zero or nonfinite sum.

- Auto surrogate selection now compares tolerance against the global best finite
  CV R², rather than a stale intermediate selection (#195).
- Constraint feasibility now distinguishes **Feasible**, **Infeasible**, and
  **Feasibility unverified**. Missing, partial, invalid, or non-finite evaluations
  no longer become satisfied zeros; finite positive violations still establish
  infeasibility. Incremental constraint-schema growth reclassifies historical
  trials consistently with initial loading, including schema evidence from
  non-COMPLETE trials and metadata-only batches. Optuna's Python JSON non-finite
  tokens retain their constraint positions instead of dropping arrays or records.
  Journal objective arrays also preserve non-finite or invalid positions as NaN,
  so later finite objectives never shift into earlier columns; existing finite-data
  report and analysis filters continue to exclude invalid observations.
  Only verified feasible trials enter
  constrained Pareto fronts and feasible-only analyses. GUI convergence indicators
  also exclude unverified and infeasible observations from base/comparison histories
  and their shared reference set, preserving original trial coordinates. GUI
  convergence computation waits for the final streaming chunk, and results from
  replaced snapshots are rejected so constraint-schema growth cannot leave stale
  indicator histories. Scatter
  plots, details, and reports distinguish unverified trials. Reports with no verified feasible
  trials retain clearly labeled objective-only candidates, excluded from verified
  feasible/front counts. Genuinely unconstrained studies retain their behavior.
- IGD+ histories now give each exactly distinct finite reference objective vector
  equal weight, ignoring duplicate vectors (including signed-zero variants) within
  a study or across comparison studies while preserving every trial history entry.
- Absent numeric parameters now remain missing (NaN), rather than becoming zero,
  in initial and incremental loads. PCA excludes incomplete rows before scaling
  and keeps trial coloring aligned, while preserving the feature list and existing
  constant-zero categorical features. PCA CSV exports include the original row index;
  numerical fitting boundaries no longer silently consume missing parameter measurements.
- Entropy weighting now treats every finite constant objective, including all-zero
  columns, as zero-information when multiple valid trials exist. Single-valid-trial
  and all-constant data retain equal weights.
- Reload now refreshes artifacts from the selected folder along with trial data,
  including artifacts added to new or existing trials and removal of missing files.
- Fixed image artifacts failing to load from Windows file paths in the gallery
  and trial details.

### Security

- Update quick-xml and its Wayland/zbus dependency paths to resolve
  RUSTSEC-2026-0194 and RUSTSEC-2026-0195, and remove their audit exclusions.
- Update libz-sys to 1.1.31 to resolve RUSTSEC-2026-0418 (build environment
  variables written to build logs on affected Unix builds).
- Update the transitive ctutils dependency to 0.4.4 to resolve RUSTSEC-2026-0385
  (non-constant-time mask generation and u128 comparisons).

## [0.1.2] - 2026-09-27

### Added

- New **Violin Plot** statistics chart. It estimates Gaussian kernel density
  curves for numeric objectives/parameters side by side, or for the levels of a
  categorical parameter, with an optional [0,1] normalization and a median
  marker per violin. Non-constant columns whose interquartile range is zero are
  still rendered, falling back to the standard deviation for the bandwidth.

### Fixed

- Fixed the Rank Plot shrinking to the toolbar row height instead of using the
  remaining vertical space.

### Changed

- Reversed the Rank Plot colormap display so Best (rank 0) uses the high end and
  Worst (rank 1) uses the low end, matching the color-bar labels.

[Unreleased]: https://github.com/Tunny-gh/Tunny-Dashboard/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/Tunny-gh/Tunny-Dashboard/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Tunny-gh/Tunny-Dashboard/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/Tunny-gh/Tunny-Dashboard/compare/v0.1.1...v0.1.2
