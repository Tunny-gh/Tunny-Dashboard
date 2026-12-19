# Tunny Dashboard

A desktop analytics dashboard for [Optuna](https://optuna.org/) optimization results, built with Rust/egui.

> **Beta** — Tunny Dashboard is still under active development. Features, layouts, and analysis results may change or contain errors without notice, so verify important results independently. The app shows this notice once per version at startup; it stays readable from the **About** button on the toolbar.

---

## Overview

Tunny Dashboard reads Optuna studies locally on your desktop — no server, no Python installation required.

Supported storage sources:

- **Journal log files** (`JournalFileBackend`)
- **SQLite** databases (`sqlite:///study.db`)
- **PostgreSQL / MySQL** RDB storage (connection URL, SQLAlchemy-style URLs accepted)
- **DesignExplorer-format CSV** import (one trial per row, `in:<name>` parameters,
  `out:<name>` objectives, and optional `img` relative artifact paths)

Journal and RDB imports retain the JSON types of Optuna Trial User Attributes,
including arrays, objects, booleans, and null. DesignExplorer-format CSV import does not infer
JSON types from text.

Journal, SQLite, and PostgreSQL / MySQL sources support manual **Reload**: press
it to re-read the open storage and pick up new trials on demand.
DesignExplorer-format CSV is a one-time import with user-confirmed optimization
directions and parameter ranges; it does not support Reload.

<img width="800" height="516" alt="1782045917513" src="https://github.com/user-attachments/assets/ab008af2-0556-4c10-9ff7-1bc50f0a595f" />

### Key Features

- **High-performance data processing** — Journal/SQLite/RDB parsing and DataFrame operations run in native Rust
- **Interactive visualizations** — 30+ widgets: Pareto front (2D/3D), Parallel Coordinates, Scatter Matrix, learning curves, EDF/Timeline/Rank plots, and more
- **Multi-criteria decision making (MCDM)** — TOPSIS, VIKOR, PROMETHEE I/II rankings with equal or entropy-based objective weighting
- **Multi-objective convergence indicators** — Hypervolume, IGD+, ε-indicator, and R2 histories
- **Sensitivity analysis** — Spearman, Ridge, RF-ANOVA, MDI, SHAP, Permutation, Sobol (first-order / total-effect), GP-ARD
- **Surrogate models & optimization** — response surface (3D), candidate suggestion via CMA-ES / NSGA-II / EHVI, robustness (MC noise propagation) analysis
- **Clustering & projection** — k-means, hierarchical (dendrogram), PCA biplot, SOM map
- **Self-contained report export** — one-file HTML / Markdown / JSON reports with key findings, charts (SVG), statistics, and MCDM rankings; light/dark, English/Japanese
- **MCP server for AI agents** — `tunny-mcp` exposes studies, reports, and trial data to LLM agents (Claude Code, etc.) via the Model Context Protocol
- **Dark mode** — light/dark theme toggle, persisted with the session
- **Brushing & Linking** — combine trial filters across widgets with filter sharing enabled
- **Free layout** — drag-and-drop chart arrangement
- **Multi-study comparison** — overlay Pareto fronts, optimization histories, EDF curves,
  and convergence indicators for studies with matching objectives and optimization directions
- **Artifact Gallery** — inspect trial images, CSV and JSONL tables, and STL and OBJ models
- **CSV export** — export selected trials with customizable columns
- **Session persistence** — save and restore the full UI state as a JSON file from the **File** menu; **File ▸ New** closes the open storage and clears the layout to start over, so save a session first if you want to keep it
- **Bilingual help** — every widget links straight to its page on the online documentation site (English / 日本語), where each algorithm is documented and cross-validated against Python reference implementations

### Filter and export Pareto designs

Enable **Pareto Only** in Parallel Coordinates or Pareto Scatter 2D/3D.
The filter uses the feasible front across every objective of the current
Study. It intersects with brushes and region selections. Group the charts
and Trial Table with **Share Filters** enabled to inspect the same designs.
Uncheck the box to recover the wider selection. Use **Clear Selection** to
remove all filters in the active scope.

Save or copy the chart CSV for the selected rows. An empty intersection
produces a header only. The toolbar's **CSV: Pareto Only** exports the
entire Study front independently of the current selection.

### Preview trial artifacts

Choose **Preview** in Artifact Gallery or Trial Details. CSV uses a header
row and JSONL uses one object per line. Tables accept UTF-8 files up to
8 MiB, display up to 1,000 rows and 100 columns, and return to the trial
via **Back to details**.

STL and OBJ files open in a dedicated offline window. The viewer accepts
up to 64 MiB and 2 million triangles per file. It displays geometry only
and ignores external materials. Right-drag to rotate, scroll to zoom,
and middle-drag or Shift + right-drag to pan. **Reset view** fits the
model back into the window.

### Technology Stack

| Layer            | Technology                                                              |
| ---------------- | ----------------------------------------------------------------------- |
| Core processing  | Rust + [ndarray](https://docs.rs/ndarray/)                              |
| UI framework     | [eframe](https://docs.rs/eframe/) + [egui](https://docs.rs/egui/)       |
| GPU rendering    | [wgpu](https://docs.rs/wgpu/) + [egui-wgpu](https://docs.rs/egui-wgpu/) |
| Charts           | [egui_plot](https://docs.rs/egui_plot/)                                 |
| Machine learning | [linfa](https://linfa-rs.github.io/)                                    |
| Build tool       | [cargo](https://doc.rust-lang.org/cargo/)                               |
| Testing          | [cargo test](https://doc.rust-lang.org/cargo/commands/cargo-test.html)  |

### Repository Structure

```
tunny-dashboard/
├── crates/
│   ├── study/          # All-state Study model and caller-owned management
│   ├── io/             # Formats, owned load/update batches, writers, artifact resolution
│   ├── analysis/       # Explicit-input analysis, derived tables, sessions and provenance
│   │   └── src/        # Clustering/PCA/SOM, Pareto/indicators, MCDM, sensitivity,
│                       # PDP, statistics, GP/LightGBM, surrogate optimization,
│                       # report computation and pure HTML/Markdown/JSON/SVG output
│   ├── optimization-runner/ # Distinct real-evaluation paths (no Python/Optuna)
│   │   └── src/
│   │       ├── gh/     # GHX parsing, Rhino.Compute lifecycle and GH optimization
│   │       ├── process/ # Generic external-tool objective (command integration)
│   │       └── runner/ # Generic real-evaluation loop and recording
│   ├── desktop/        # tunny-dashboard package (tunny_dashboard library, TunnyDashboard executable)
│   │   ├── src/
│   │   │   ├── io/     # File dialogs, I/O dispatch, export composition
│   │   │   ├── state/  # Application state & message handling
│   │   │   ├── theme/  # Light/dark color palette & colormaps
│   │   │   ├── ui/     # Panels, canvas, widgets, help system
│   │   │   ├── app.rs  # Main app logic
│   │   │   └── main.rs # Entry point
│   │   └── Cargo.toml
│   └── mcp/            # tdashboard-mcp package (tunny-mcp executable)
├── docs/               # adr/, guides/ (execution / integration), planning/, reports/
└── Cargo.toml          # Workspace configuration
```

For versioned analysis, callers acquire immutable `tdashboard-study::StudyInput`
handles and use `AnalysisSession::prepare_for` with a typed
`tdashboard_analysis::preparation::Preparation`. Readiness, method-specific
selections and trial maps are produced together; workers consume
`PreparedAnalysis::data()` (or its retained model dependencies). Calculation-key
conditions alone do not prepare data. Explicit matrix-only numerical APIs remain
available for execution callers that do not operate on a loaded Study.

---

## Running Optimizations

Beyond analyzing existing studies, the Dashboard can **drive** an optimization
itself: the samplers (Random / NSGA-II) run in Rust and the Dashboard writes an
Optuna-compatible journal, so a run needs only the Dashboard and the tool that
evaluates the objective — **no Python or Optuna at runtime**.

- **Grasshopper** — drop a Tunny-configured `.ghx` onto the Dashboard to run the
  optimization via Rhino.Compute. See [docs/guides/tunny-plugin-integration.md](docs/guides/tunny-plugin-integration.md).
- **Any external tool** — describe how a command receives parameters and how its
  output is parsed, and optimize it directly. See
  [docs/guides/process-integration.md](docs/guides/process-integration.md).

---

## Available Widgets

Move the pointer to the right edge to open **Widgets**. Hover over an available
tile to see its blue outline, then drag it onto the canvas. Hover over a gray
tile to see what the active Study needs to use that widget.

Placed charts turn gray and show the missing requirement when you switch to an
incompatible Study. For example, **Pareto Scatter 3D** requires at least three
objectives. Switch to a compatible Study to restore the chart at its current
position and size.

Start a left drag on empty canvas space outside groups to select widgets.
Right-click the canvas or a selected widget's title bar and choose **Group
Widgets**, or press **Ctrl+G**. Drag the tinted space inside a group to move it,
or drag a widget's title bar to reposition that widget. The group name appears
in the upper-left corner. Right-click the name or the tinted space to open
**Rename Group** or **Background Color**. The color picker applies changes
immediately and can reset the group to its default sand color. To edit
membership, click the group's name or tinted space, then **Shift-click** the
title bars of the widgets to add or detach. Right-click the selection and
choose **Add to Group** or **Remove from Group**. You can also range-select
one group and ungrouped widgets to add them together. A group keeps its name
and color while it has at least one widget. Click the tinted space to select
the group, then press **Ctrl+Shift+G** or choose **Ungroup Widgets** to dissolve
it. Scroll over the canvas background to zoom around the pointer. Use a
right or middle drag on empty canvas space to pan.

Open **Selection** in a supported 2D chart's title bar and choose **Rectangle**
or **Lasso**, then left-drag around the trials. Scroll to zoom and right-drag to
pan. Drawing again replaces that chart's filter. Use **Clear This Filter** to
remove its condition from a shared selection. The adjacent **Actions** menu
contains save, copy, and help commands.

Use the filter icon on a group tab for **Undo**, **Redo**, **Clear Selection**,
and **Share Filters**. Sharing is on by default and keeps trials that match
every active widget filter in the group. Widgets that filter independently
offer **Undo**, **Redo**, and **Clear Selection** in their **Selection** menu.
Switching modes restores the selection for that mode. Select a group with
sharing enabled or a widget title before using **Export → CSV: Selected Only**.

### Optimization results

| Widget                     | Description                                                                             |
| -------------------------- | ---------------------------------------------------------------------------------------- |
| **Pareto Scatter 2D**      | 2D scatter plot of the Pareto front. Supports brushing and GPU-accelerated rendering.    |
| **Pareto Scatter 3D**      | 3D scatter plot of the Pareto front with arcball camera rotation.                        |
| **Optimization History**   | Line/scatter chart of objective values over trial number.                                |
| **Convergence Indicators** | Multi-objective convergence histories: Hypervolume, IGD+, ε-indicator, R2.               |
| **Intermediate Values**    | Learning curves of intermediate values, including PRUNED trials (pruning analysis).      |
| **EDF Plot**               | Empirical distribution function of objective values.                                     |
| **Timeline**               | Trial states over wall-clock time (`datetime_start` → `datetime_complete`).              |
| **Rank Plot**              | Parameter vs. objective-rank scatter.                                                    |

### Exploration

| Widget                   | Description                                                                                                        |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| **Parallel Coordinates** | Multi-axis parallel coordinates chart for exploring parameter-objective relationships.                             |
| **Scatter Matrix**       | Pairwise scatter matrix covering all parameters and objectives.                                                    |
| **Observed Contour**     | Interpolated contour of observed objective values over a parameter pair.                                           |
| **Histogram**            | Distribution histogram for any column.                                                                             |
| **Box Plot**             | Per-column box plots, optionally grouped.                                                                          |
| **Violin Plot**          | Kernel-density violins per column, or split by a categorical parameter.                                            |
| **Correlation Matrix**   | Spearman correlation heatmap across parameters and objectives.                                                     |
| **Trial Table**          | Full trial data table with row selection and optional JSON User Attribute columns; lists can expand into indexed columns in the table and its CSV export. |
| **Artifact Gallery**     | Image artifacts attached to trials, linked to selection.                                                           |

### Sensitivity & surrogate models

| Widget                  | Description                                                                                                                            |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------|
| **Importance Chart**    | Parameter importance bar chart. Metrics: Spearman, Ridge, RF-ANOVA, MDI, SHAP, Permutation, Sobol (First-order / Total-effect), GP-ARD. |
| **Sensitivity Heatmap** | Heatmap of pairwise sensitivities across all parameters and objectives.                                                                |
| **PDP Chart**           | 1-D Partial Dependence Plot for a selected parameter (GP-backed, with uncertainty).                                                    |
| **PDP Chart 2D**        | 2-D Partial Dependence Plot (heatmap/surface) for a pair of parameters.                                                                |
| **Slice Chart**         | Objective vs. single-parameter slice with trial ordering.                                                                              |
| **Response Surface 3D** | Surrogate-model response surface over a parameter pair.                                                                                |
| **Surrogate Optimizer** | Candidate suggestion on the surrogate (CMA-ES / NSGA-II / EHVI) with what-if exploration.                                              |
| **Robustness**          | Monte-Carlo noise propagation around a design point.                                                                                   |

### Clustering & projection

| Widget                 | Description                                                                                                          |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------|
| **Cluster Scatter**    | k-means clustering projected to 2-D via PCA. Target space: Objective, Variable, or Combined.                         |
| **Cluster Scatter 3D** | 3-D projection of the clustering result.                                                                             |
| **Dendrogram**         | Hierarchical clustering dendrogram.                                                                                  |
| **PCA Biplot**         | PCA scores + loadings biplot.                                                                                        |
| **SOM Map**            | Self-Organizing Map (U-matrix / component planes).                                                                   |

### Decision making

| Widget                 | Description                                                                                        |
| ---------------------- | ---------------------------------------------------------------------------------------------------|
| **MCDM Ranking**       | Ranking bar chart. Methods: TOPSIS, VIKOR, PROMETHEE I/II; equal or entropy weights.               |
| **MCDM Scatter 2D/3D** | Ranked trials in objective space, colored by MCDM score.                                           |
| **Comparison Table**   | Side-by-side comparison of selected trials.                                                        |
| **Radar Comparison**   | Radar chart comparison of selected trials across objectives.                                       |

### Export & reporting

- **Report export** — self-contained HTML / Markdown / JSON report of the whole study (key findings, Pareto front with constraint handling, convergence, importance, statistics, correlations, MCDM consensus). English/Japanese, light/dark, no external resources.
- **CSV export** — selected trials with customizable columns.

---

## MCP Server (LLM integration)

`tunny-mcp` exposes the same headless analytics to AI agents via the
[Model Context Protocol](https://modelcontextprotocol.io/) (stdio transport,
tools capability). An agent can list studies, pull an LLM-optimized Markdown
report, and page through raw trial data — against journal files, SQLite, or
PostgreSQL/MySQL storage.

```bash
cargo build --release -p tdashboard-mcp

# Register with Claude Code:
claude mcp add tunny -- /path/to/target/release/tunny-mcp
```

| Tool            | Description                                                                  |
| --------------- | ---------------------------------------------------------------------------- |
| `list_studies`  | Studies in a storage: id, name, directions, parameters, trial counts         |
| `study_summary` | Compact JSON summary: overview + key findings + convergence status           |
| `study_report`  | Full analysis report (Markdown for LLM consumption, or structured JSON)      |
| `trials`        | Raw COMPLETE-trial rows (objectives / params / constraints) with pagination  |

---

## Installation

Download the package for your platform from the
[Releases](https://github.com/Tunny-gh/Tunny-Dashboard/releases) page.

### macOS (Apple Silicon only)

The `.dmg` is built for Apple Silicon (arm64). Intel Macs are not supported.

1. Open the `.dmg` and drag **Tunny Dashboard** into your **Applications** folder.
2. Launch it. macOS will report that the app cannot be opened because it is from
   an unidentified developer.
3. Open **System Settings → Privacy & Security**, scroll to the bottom, and click
   **Open Anyway** next to the Tunny Dashboard message.
4. Confirm once more when prompted. Subsequent launches open normally.

Step 2 is expected, not a sign of a corrupted download. The app is signed
ad-hoc, but it is not notarized by Apple, because notarization requires a paid
Apple Developer Program membership that this project does not hold. macOS 15
removed the older "Control-click → Open" shortcut, so System Settings is now the
only way through. Nothing about the app changes once you have allowed it once.

### Windows

Extract the `.zip` and run `TunnyDashboard.exe`. Keep `lib_lightgbm.dll` in the
same folder as the executable — the app loads it at startup.

### Building from Source

To build the application yourself, or to contribute, see
[CONTRIBUTING.md](CONTRIBUTING.md).

---

## License

[MIT](LICENSE)
