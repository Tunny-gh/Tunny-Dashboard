use super::*;
use crate::dataframe::TrialRow;

const METHODS: [Method; 5] = [
    Method::MaxMin,
    Method::Dpp,
    Method::FacilityLocation,
    Method::ProtoDash,
    Method::KMedoids,
];

fn study(xs: &[f64]) -> DataFrame {
    let rows: Vec<_> = xs
        .iter()
        .enumerate()
        .map(|(i, &x)| TrialRow {
            trial_number: i as u32 + 10,
            trial_id: 80 + 3 * i as u32,
            objective_values: vec![x],
            ..Default::default()
        })
        .collect();
    DataFrame::from_trials(&rows, &[], &["x".into()], &[], &[], 0)
}

#[test]
fn all_methods_keep_pins_outside_the_front_and_add_distinct_designs() {
    let df = study(&[0., 0., 0.01, 0.5, 0.51, 0.99, 1.]);
    for method in METHODS {
        let settings = Settings {
            method,
            population: Population::Pareto,
            additional: 2,
            ..Default::default()
        };
        let run = || select(&df, settings, Some(&[1, 2, 3, 4, 5, 6]), None, &[80, 83]).unwrap();
        let result = run();
        assert_eq!(result.rows, run().rows);
        assert_eq!(&result.rows[..2], &[0, 1]);
        assert_eq!(result.rows.len(), 4);
        assert_eq!(result.candidates, 6);
        assert_eq!(result.separation, Some(0.0));
        assert!(result.coverage.unwrap() > 0.98, "{method:?} {result:?}");
        assert!(result.rows.iter().any(|r| [3, 4].contains(r)));
        assert!(result.rows.iter().any(|r| [5, 6].contains(r)));
    }
}

#[test]
fn spread_and_population_coverage_give_different_recommendations() {
    let df = study(&[0., 0.45, 0.5, 0.55, 1.]);
    for method in METHODS {
        let settings = Settings {
            method,
            additional: 1,
            population: Population::All,
            ..Default::default()
        };
        let result = select(&df, settings, None, None, &[]).unwrap();
        assert_eq!(result.separation, None);
        assert_eq!(
            result.rows,
            match method {
                Method::MaxMin => [4],
                Method::Dpp => [0],
                _ => [2],
            }
        );
    }
    let result = select(
        &df,
        Settings {
            additional: 1,
            population: Population::All,
            ..Default::default()
        },
        None,
        None,
        &[80],
    )
    .unwrap();
    assert_eq!(result.rows, [0, 4]);
    assert_eq!(result.separation, Some(1.0));
    assert!((result.coverage.unwrap() - 0.72).abs() < 1e-10);
}

#[test]
fn feasibility_and_selection_use_trial_ids_while_the_front_uses_rows() {
    let rows: Vec<_> = [-1., 1., f64::NAN, 0.]
        .into_iter()
        .enumerate()
        .map(|(i, c)| TrialRow {
            trial_id: i as u32 + 20,
            constraint_values: vec![c],
            objective_values: vec![i as f64],
            ..Default::default()
        })
        .collect();
    let df = DataFrame::from_trials(&rows, &[], &["x".into()], &[], &[], 1);
    let mut settings = Settings {
        population: Population::All,
        ..Default::default()
    };
    assert_eq!(select(&df, settings, None, None, &[]).unwrap().rows, [0, 3]);
    settings.population = Population::Pareto;
    assert_eq!(
        select(&df, settings, Some(&[1, 2, 3]), None, &[21])
            .unwrap()
            .rows,
        [1, 3]
    );
    settings.population = Population::Selected;
    assert_eq!(
        select(
            &df,
            settings,
            None,
            Some(&HashSet::from([20, 21, 22])),
            &[23]
        )
        .unwrap()
        .rows,
        [3, 0]
    );
    let empty = HashSet::new();
    assert!(select(&df, settings, None, Some(&empty), &[]).is_err());
    let only_pin = select(&df, settings, None, Some(&empty), &[21]).unwrap();
    assert_eq!(only_pin.rows, [1]);
    assert_eq!(only_pin.coverage, None);
    assert_eq!(select(&df, settings, None, None, &[]).unwrap().rows, [0, 3]);
}

#[test]
fn mixed_distance_preserves_category_types_and_conditional_presence() {
    let mut rows = vec![TrialRow::default(); 3];
    for (i, row) in rows.iter_mut().enumerate() {
        row.trial_id = i as u32;
        row.objective_values = vec![i as f64 * 1000.];
    }
    rows[0].param_display.insert("p".into(), 0.);
    rows[0]
        .distribution_metadata
        .categories
        .insert("c".into(), serde_json::json!(1));
    rows[1]
        .distribution_metadata
        .categories
        .insert("c".into(), serde_json::json!("1"));
    rows[2]
        .distribution_metadata
        .categories
        .insert("c".into(), serde_json::json!("1"));
    let df = DataFrame::from_trials(&rows, &["p".into(), "c".into()], &["x".into()], &[], &[], 0);
    let distance = |weight, a, b| Space::new(&df, &[0, 1, 2], weight).unwrap().distance(a, b);
    assert_eq!(distance(0, 0, 1), 1.0);
    assert_eq!(distance(0, 1, 2), 0.0);
    assert_eq!(distance(50, 0, 1), 0.75);
    assert_eq!(distance(100, 0, 1), 0.5);
    assert_eq!(distance(20, 1, 2), 0.1);
}

#[test]
fn identical_designs_can_fill_the_request_without_repeating_ids() {
    let df = study(&[3.; 8]);
    for method in METHODS {
        let settings = Settings {
            additional: 3,
            population: Population::All,
            method,
            ..Default::default()
        };
        let result = select(&df, settings, None, None, &[89]).unwrap();
        assert_eq!(result.rows.iter().collect::<HashSet<_>>().len(), 4);
        assert_eq!(result.separation, Some(0.0));
        assert_eq!(result.coverage, Some(1.0));
    }
}
