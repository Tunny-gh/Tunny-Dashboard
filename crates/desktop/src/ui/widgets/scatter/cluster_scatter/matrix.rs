use crate::state::types::StudyView;

pub(super) fn compute_obj_axes_2d(view: &StudyView, obj_names: &[String]) -> Vec<[f64; 2]> {
    let col0 = obj_names.first().and_then(|name| view.numeric_column(name));
    let col1 = obj_names.get(1).and_then(|name| view.numeric_column(name));
    (0..view.row_count())
        .map(|i| {
            [
                col0.and_then(|c| c.get(i)).copied().unwrap_or(0.0),
                col1.and_then(|c| c.get(i)).copied().unwrap_or(0.0),
            ]
        })
        .collect()
}
