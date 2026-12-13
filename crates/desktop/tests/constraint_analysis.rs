use std::collections::BTreeMap;
use std::num::NonZeroU32;

use tdashboard_analysis::constraints::{
    automatic_scales, effective_scales, history, intervals, Division,
};
use tdashboard_analysis::projection::project;
use tdashboard_io::journal::parser::study::read_full;
use tdashboard_study::{
    FeasibilityState, IdentityAllocator, LoadKind, StudyInput, StudyKey, StudyManager,
};

fn read_study(journal: &str) -> StudyInput {
    let key = StudyKey {
        source: IdentityAllocator::new().unwrap().source().unwrap(),
        stored_id: 0,
    };
    let mut manager = StudyManager::new(key);
    let ticket = manager.begin(LoadKind::Initial).unwrap();
    let receipt = manager
        .apply(
            manager.header(ticket).unwrap(),
            read_full(journal.as_bytes(), key).unwrap(),
        )
        .unwrap();
    manager.finish(ticket, receipt.next_sequence).unwrap();
    manager.acquire().unwrap()
}

#[test]
fn only_recorded_constraints_determine_the_best_trial() {
    let input = read_study(
        r#"
        {"op_code":0,"study_name":"mixed","directions":[1]}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"values":[3],"system_attrs":{"constraints":[-1]}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"values":[2]}
        {"op_code":9,"trial_id":1,"system_attr":{"constraints:width":0}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"values":[1],"system_attrs":{"constraints":[1],"constraints:0":-1,"constraints:width":0}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"values":[0],"system_attrs":{"constraints:width":1}}
    "#,
    );
    let projection = project(&input);
    assert_eq!(projection.history.unwrap(), [(0, 3.0), (1, 2.0), (2, 1.0)]);
    let frame = projection.dataframe;
    assert_eq!(
        frame.feasibility().partition_indices(4),
        (vec![0, 1, 2], vec![3], vec![])
    );
    assert!(frame.get_numeric_column("c1").unwrap()[1].is_nan());
    let mode = Division::Fixed(NonZeroU32::new(4).unwrap());
    let widths = intervals(input.data(), Some("width"), mode).unwrap();
    assert_eq!(widths.counts[&0].unverified, 1);
}

#[test]
fn mixed_format_constraint_analysis_matches_the_trial_evidence() {
    let input = read_study(
        r#"
        {"op_code":0,"study_name":"constraints","directions":[1]}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"values":[9],"system_attrs":{"constraints":[99],"constraints:0":2,"constraints:stress":-10}}
        {"op_code":4,"study_id":0,"system_attrs":{"constraints":[-1]}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"system_attrs":{"constraints":[0],"constraints:stress":-5}}
        {"op_code":6,"trial_id":1,"state":1,"values":[1]}
        {"op_code":9,"trial_id":1,"system_attr":{"constraints:stress":20}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"values":[4],"system_attrs":{"constraints":[1],"constraints:stress":Infinity}}
        {"op_code":4,"study_id":0,"distributions":{},"state":3,"system_attrs":{"constraints:stress":10}}
    "#,
    );
    let data = input.data();
    assert_eq!(data.constraint_schema().ids, ["0", "stress"]);
    let scales = BTreeMap::from([("0".to_owned(), 1.0), ("stress".to_owned(), 10.0)]);
    let points = |constraint, scales| {
        history(data, constraint, scales)
            .iter()
            .map(|point| (point.number, point.value))
            .collect::<Vec<_>>()
    };
    assert_eq!(points(None, None), [(0, 2.0), (1, 20.0), (2, 0.0)]);
    assert_eq!(points(None, Some(&scales)), [(0, 2.0), (1, 2.0), (2, 0.0)]);
    let automatic = automatic_scales(data);
    assert_eq!(automatic, scales);
    let mixed = effective_scales(&automatic, &BTreeMap::from([("stress".into(), 20.0)]));
    assert_eq!(points(None, Some(&mixed)), [(0, 2.0), (1, 1.0), (2, 0.0)]);
    assert_eq!(
        points(Some("0"), None),
        [(0, 2.0), (1, -1.0), (2, 0.0), (3, 1.0)]
    );
    assert_eq!(
        points(Some("stress"), None),
        [(0, -10.0), (1, 20.0), (2, -5.0)]
    );

    let mode = Division::Fixed(NonZeroU32::new(5).unwrap());
    let all = intervals(data, None, mode).unwrap();
    let all = &all.counts[&0];
    assert_eq!(
        (
            all.feasible,
            all.infeasible,
            all.unverified,
            all.excluded.failed
        ),
        (1, 3, 0, 1)
    );
    let stress = intervals(data, Some("stress"), mode).unwrap();
    let stress = &stress.counts[&0];
    assert_eq!(
        (
            stress.feasible,
            stress.infeasible,
            stress.unverified,
            stress.completed()
        ),
        (2, 2, 0, 4)
    );

    let projection = project(&input);
    let states: BTreeMap<_, _> = (0..projection.dataframe.row_count())
        .map(|row| {
            (
                projection.dataframe.get_trial_number(row).unwrap(),
                projection.dataframe.feasibility().state(row),
            )
        })
        .collect();
    assert_eq!(states[&1], FeasibilityState::Infeasible);
    assert_eq!(states[&2], FeasibilityState::Feasible);
}

#[test]
fn automatic_scales_use_finite_nonzero_completed_values() {
    let input = read_study(
        r#"
        {"op_code":0,"study_name":"scales","directions":[1]}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"system_attrs":{"constraints":[0,-4,null]}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"system_attrs":{"constraints":[0,12,NaN]}}
        {"op_code":4,"study_id":0,"distributions":{},"state":1,"system_attrs":{"constraints":[0,Infinity,null]}}
        {"op_code":4,"study_id":0,"distributions":{},"state":3,"system_attrs":{"constraints":[99,200,1]}}
    "#,
    );
    let automatic = automatic_scales(input.data());
    assert_eq!(
        automatic,
        BTreeMap::from([("0".into(), 1.0), ("1".into(), 8.0), ("2".into(), 1.0)])
    );
    let invalid = BTreeMap::from([
        ("0".into(), 0.0),
        ("1".into(), -1.0),
        ("2".into(), f64::INFINITY),
    ]);
    assert_eq!(effective_scales(&automatic, &invalid), automatic);
}

#[test]
fn automatic_intervals_include_the_full_span_and_late_constraint_evidence() {
    let mut journal =
        String::from("{\"op_code\":0,\"study_name\":\"intervals\",\"directions\":[1]}\n");
    for number in 0..40 {
        let state = if number < 35 { 1 } else { 3 };
        journal.push_str(&format!("{{\"op_code\":4,\"study_id\":0,\"distributions\":{{}},\"state\":{state},\"values\":[1],\"system_attrs\":{{\"constraints\":[0]}}}}\n"));
    }
    journal.push_str(
        "{\"op_code\":9,\"trial_id\":39,\"system_attr\":{\"constraints:stress\":null}}\n",
    );
    let input = read_study(&journal);
    let data = input.data();
    assert!(history(data, None, None).is_empty());
    let automatic = intervals(data, None, Division::Automatic).unwrap();
    assert_eq!(automatic.range_at(0), 0..13);
    assert_eq!(automatic.range_at(13), 13..26);
    assert_eq!(automatic.range_at(39), 26..40);
    assert_eq!(automatic.counts[&26].feasible, 9);
    assert_eq!(automatic.counts[&26].excluded.failed, 5);
    let fixed = intervals(data, None, Division::Fixed(NonZeroU32::new(20).unwrap())).unwrap();
    assert_eq!(fixed.range_at(19), 0..20);
    assert_eq!(fixed.range_at(20), 20..40);
}
