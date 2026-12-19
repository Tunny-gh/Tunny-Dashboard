# Closing Optuna Dashboard workflow gaps

Proposal based on the [19 December 2026 comparison](../reports/2026-12-19_optuna-dashboard-comparison.md). The letters identify proposals in that report. GitHub Issues track delivery.

The selected work is **C** ([Pareto selection and CSV](../adr/0048-filter-by-study-pareto-front.md)) and the CSV, JSONL, STL and OBJ previews in **F** ([local previews](../adr/0049-local-artifact-previews.md)). The remaining proposals are deferred. The milestones below preserve the original comparison for future planning.

## First milestone

### A. Inspect and export all trial states

1. Add an all-states view to Trial Table. Keep the current completed-design view as the default. Read [StudyView.input()](../../crates/desktop/src/state/types/study.rs) and its trial records. Build a sorted index of trial keys for the current revision. Let this view open when the completed count is zero. Keep the [analysis projection](../../crates/analysis/src/projection.rs) COMPLETE-only.
2. Show state, trial number, values, parameters, user attributes, named constraints and elapsed time. Add state, category and best-only filters, plus column sorting. Show timestamps, duration units and intermediate steps in the detail panel. Read waiting `fixed_params` separately from sampled parameters in [Journal](../../crates/io/src/io/journal/parser/study.rs) and [RDB](../../crates/io/src/io/rdb/generic/study_rows.rs). Discover columns from all displayed states, including keys absent from completed rows.
3. Use the same ordered rows for the table and its CSV. Label existing completed-only export clearly. Use the Study-local number for display and the stored trial key for lookups. Only join finalized feasible best or Pareto data onto completed rows. Keep unfinished rows out of analysis selections.

**Acceptance.** Open equivalent Journal and SQLite studies with all five states, two studies sharing trial number zero, out-of-order completion and a parameter present only on a failed trial. Verify exact row identities and values after sorting, filtering, CSV export and Reload. Check an empty study, zero completions, missing timestamps and an all-infeasible study. No best badge should appear in the last case. Existing analysis results must remain unchanged.

### B. Find studies and read annotations

Add keyword filtering and order controls to the [Study selector](../../crates/desktop/src/ui/panels/toolbar.rs). Show selected Study attributes and links to feasible best trials in a summary. Load attributes only for the selected Study. Extend the [Journal index](../../crates/io/src/io/journal/parser/snapshot.rs) to include Study user attribute updates (operation 2) and handle relevant system attributes (operation 3) during replay. Read the corresponding RDB tables in the same snapshot.

Reassemble `dashboard:note_ver` and numbered `dashboard:note_str:` chunks, including the `dashboard:{trial_id}:` form, from Study system attributes. Render Markdown read-only. Resolve local artifact links through F. Show a placeholder for unresolved images and block automatic external fetches.

**Acceptance.** Search and reorder without changing the active Study. Verify Unicode, explicit nulls, more than ten note chunks, shortened notes, malformed chunks, a note-only update on Reload and trial IDs that differ from their displayed numbers. Compare with [upstream note tests](https://github.com/optuna/optuna-dashboard/blob/d654b77d544aba67ef1ff14ea66bf60d8dfd8074/python_tests/test_note.py).

### C. Apply one Pareto selection to plots and CSV

Extend [#338](https://github.com/Tunny-gh/Tunny-Dashboard/issues/338). Give parallel coordinates and Pareto charts an explicit front-only filter. Intersect the active group's selection with the finalized feasible front computed over all objectives. Reuse that set in the table and selected CSV. Preserve a separate export for the entire front. Respect [group sharing](../adr/0040-decouple-canvas-group-layout-from-filter-sharing.md).

**Acceptance.** With front trials 2 and 5 and a brush covering 5 and 7, both plots, table and filtered CSV identify only 5. Verify empty intersection, clearing a brush, disabled sharing, an infeasible optimum and a hidden third objective. An empty selection must never export every row.

## Second milestone

### D. Monitor a running study

After A, add an opt-in interval to the existing [Reload path](../../crates/desktop/src/app/reload.rs). Start with Journal and SQLite. Allow only one read at a time, discard stale results after a source change and pause on errors. Keep manual Reload. Exclude one-time CSV imports. Measure full reload cost on large studies before enabling server databases. Avoid reviving the removed row merge.

**Acceptance.** Simulate WAITING → RUNNING → COMPLETE, a partial Journal tail, new parameter columns, late attributes and changing sources mid-read. Preserve valid pins, filters and comparison order. Check that the last good view survives a failed refresh and that switching the timer off stops further reads.

### E. Expand plot inputs and importance methods

- Use A's trial identity mapping for history by start or completion time. Order equal timestamps by trial number, omit missing times with a count and overlay recorded PRUNED values on request. Compute the best curve from feasible completions only.
- Add numeric trial attributes to History, Slice and parallel coordinates. Keep attribute and objective names distinct. Skip missing or nonnumeric values and suppress the best curve for attributes with no optimization direction. Show categorical Slice ticks using recorded category identities.
- Evaluate a maintained Rust PED-ANOVA implementation before adding code to `tdashboard-analysis`. Use an explicitly labeled method in the importance chart. Generate reference fixtures offline with Optuna and the [upstream objective transformation](https://github.com/optuna/optuna-dashboard/blob/d654b77d544aba67ef1ff14ea66bf60d8dfd8074/optuna_dashboard/_importance.py).

**Acceptance.** Verify time order, reversed completion order, categorical-only input, mixed attributes and cross-study target matching. Compare normalized importance per objective on minimize, maximize, tied, conditional and sparse data. Document tolerance and empty-result behavior before enabling the method.

### F. Inspect artifacts without modifying storage

1. Reuse [Journal associations](../../crates/io/src/io/journal/parser/study.rs). Read Study and trial `artifacts:` metadata in Journal and RDB and distinguish Study attachments from trial attachments. Preserve [artifact root rules](../adr/0012-scope-artifacts-to-storage.md). Add original-name Save As and bounded CSV/JSONL previews to the gallery and trial details. Connect B's local image links here.
2. The selected scope covers offline STL and OBJ geometry in a dedicated native window and CSV and JSONL in Trial Details. See [ADR-0049](../adr/0049-local-artifact-previews.md). Defer 3DM and decoder selection. Leave audio and video with the existing Open action.

**Acceptance.** Verify multiple studies, identical filenames, missing files, invalid paths outside the root, malformed and oversized files, table quoting and offline rotation/zoom on representative models. A bad artifact must leave the Study usable.

## Optional integration work

### G. Evaluate and manage studies through the existing service

Keep the existing Tunny browser flow usable throughout. First prototype opening the matching web Study from the desktop when the host supplies a verified local service and storage mapping. If native input is needed, use an explicit connection and test the API version against the deployed wheel. The web routes are implementation details. Do not infer a server from a file or let two independent writers complete the same trial.

1. After A, B and F, support registered forms, user attributes, slider/choice/text input, completion and failure. Submit only published evaluation candidates. [Tunny stages trials](https://github.com/Tunny-gh/development/blob/8fc5ae8c8d26bce8306aaeff3c6a88967512abc3/Optuna/Dashboard/HumanInTheLoop/Python/pending_trial.py) before publication. A RUNNING state alone is insufficient.
2. Add preference comparison, skip, history, undo and restore separately. Refresh preference results from the service. Ordinary Pareto ranks cannot determine preference winners.
3. Treat versioned note editing, artifact upload/delete and Study creation/rename/delete as separate write operations. Default imported sources to read-only. Before destructive actions show the exact storage, Study and artifact impact. Defer rename until copied metadata and new IDs can be verified.

**Acceptance.** On disposable stores test stale notes, repeated submission, HTTP 204, disconnect after submission, simultaneous clients, preparation interrupted before publication and all-infeasible results. Re-read after uncertain responses. Confirm the browser and desktop agree after restart. Verify cancellation makes no writes.

### H. Keep specialized workflows available

Use the web application for saved Plotly graphs, natural-language filters and chart generation, cloud artifacts, Redis, database migration, profiling and web/IDE integrations. These add runtime, credential or deployment dependencies. No native port is proposed solely for feature parity.

If demand justifies a native extension, start with one read-only workflow. For Plotly, inspect stored graph metadata and offer the web view for unsupported traces. For LLM filters, validate a structured filter against local columns and preview the selected rows before applying it. For remote storage, test a single read-only adapter against a local reference fixture. Require explicit opt-in before any external data transfer. Keep schema upgrades in Optuna tooling.

## Verification for implementation

Extend the existing [Journal](../../crates/desktop/tests/journal_projection.rs), [SQLite](../../crates/desktop/tests/sqlite_projection.rs), [table](../../crates/desktop/src/ui/widgets/common/trial_table_tests.rs) and [CSV](../../crates/desktop/src/io/csv_export/tests.rs) suites. Exercise PostgreSQL and MySQL when changing shared RDB reads. Follow [CI commands](../../CONTRIBUTING.md#development-commands) for formatting, Clippy and workspace tests. Run desktop interaction checks on Windows and Apple Silicon and record user-facing changes in the changelog.
