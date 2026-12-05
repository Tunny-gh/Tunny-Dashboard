# Tunny Dashboard Domain Terminology

Canonical domain terms for interpreting Optuna optimization results in Tunny
Dashboard.

## Language

**Journal trial ID**: The zero-based global ordinal of a trial's `CREATE_TRIAL`
(`op_code=4`) record in a journal, counting trials across all studies and states,
including trials with no artifacts. Artifact metadata is associated with trials
by this ID.

**Study trial number**: A trial's zero-based creation-order ordinal within its
Study, counting all trial states, not its Journal trial ID.
_Avoid_: Journal trial ID as a synonym for Study trial number.

**Feasible**: A trial whose complete, finite constraint evaluation confirms
that every constraint satisfies the Optuna convention `c <= 0`.

**Infeasible**: A trial with a confirmed constraint violation (`c > 0` for a
finite evaluated constraint), even if other constraint evaluations are missing,
incomplete, or non-finite.

**Feasibility unverified**: A trial with no confirmed constraint violation whose
feasibility has not been established because constraint evaluations are missing,
incomplete, or non-finite. This is not a synonym for a confirmed constraint
violation.
_Avoid_: Infeasible as a label for incomplete evaluation alone.

**Positional constraint**: A constraint identified by its zero-based position
in the array recorded by Optuna's `constraints_func` or a Tunny runner.

**Named constraint**: A constraint identified within a Study by the name
recorded through Optuna's `Trial.set_constraint` API.

**Constraint ID**: The identity of a constraint within its Study. It is the
recorded name for a named constraint and the decimal string for a positional
constraint's zero-based index. An exact match identifies the same constraint
in either format.

**Constrained study**: A study with recorded evidence of positional or named
constraints, including empty or incomplete evaluations.

**Genuinely unconstrained study**: A study without evidence of positional or
named constraints. Its existing feasibility behavior remains unchanged.

**Study constraint set**: The constraints expected for every trial within a
Study. For named constraints, it includes every name observed across the
Study's trial records in any state.

**Expected constraint count**: For positional constraints, the maximum
observed array length across all trial states, including invalid element
positions. Wholly unobserved trailing constraints cannot be inferred from this
count.

**Total violation**: In Constraint History, the sum of the positive constraint
values for a trial with a complete, finite constraint evaluation. The raw view
uses recorded values and the normalized view uses values divided by their
constraint-specific scales. See
[ADR-0042](docs/adr/0042-sum-recorded-constraint-violations.md).

**Normalization scale**: A positive, finite reference magnitude calculated
from completed trials or supplied by the user for a constraint in a Study. A
normalized constraint value expresses the recorded value as a multiple of this
magnitude.

**Trial-number interval**: A contiguous range of Study trial numbers used for
one bar in Broken Constraints. A number without a trial record contributes no
observation to the interval.

See [ADR-0007](docs/adr/0007-distinguish-three-constraint-feasibility-states.md)
for feasibility classification and
[ADR-0041](docs/adr/0041-read-positional-and-named-constraints.md) for the
constraint formats and the Study constraint set used in visualization.

**Nominal categorical parameter**: A parameter whose category identity implies
no numerical order or distance. Optuna categorical choices remain nominal even
when their labels look numeric.

**Criterion weight**: The nonnegative relative importance of an objective in
multi-criteria decision-making (MCDM). Objective direction specifies whether to
minimize or maximize, not the weight's sign.

**Pareto front**: The set of nondominated trials within the target population,
evaluated using its objective directions and applicable feasibility policy.

**Filter sharing**: The canvas group setting that determines whether member
widgets use the group's trial selection or their own individual trial selections.

**Artifact root directory**: A directory used as the root for resolving trial
artifacts, specified independently of the optimization result source. It is not
an individual artifact file.

**Artifact #**: The zero-based index of an artifact entry within a trial, not
the artifact count or the count of unique MIME types.

**DesignExplorer-format CSV**: The CSV output format from the DesignExplorer
application targeted by Tunny Dashboard's parser: one trial per row, with
`in:<name>` parameter columns, `out:<name>` objective columns, and an optional
`img` column containing relative artifact paths.
_Avoid_: Generic CSV or Flat CSV as names for this specific format.
