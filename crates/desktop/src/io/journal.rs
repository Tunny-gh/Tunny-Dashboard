use crate::state::app_state::StudyMeta;

use tdashboard_io::journal::parser;

/// Converts I/O scan metadata into screen metadata.
pub fn convert_study_meta(meta: parser::StudyMeta) -> StudyMeta {
    StudyMeta {
        study_id: meta.study_id,
        name: meta.name,
        directions: meta.directions,
        completed_trials: meta.completed_trials as usize,
        param_names: meta.param_names,
        objective_names: meta.objective_names,
        param_bounds: meta.param_bounds,
    }
}

/// Converts the acquired analysis projection directly into screen metadata.
pub fn convert_projection_meta(meta: tdashboard_analysis::projection::StudyMeta) -> StudyMeta {
    StudyMeta {
        study_id: meta.study_id,
        name: meta.name,
        directions: meta.directions,
        completed_trials: meta.completed_trials as usize,
        param_names: meta.param_names,
        objective_names: meta.objective_names,
        param_bounds: meta.param_bounds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tdashboard_study::Direction;

    #[test]
    fn convert_minimize_direction() {
        let core_meta = parser::StudyMeta {
            study_id: 0,
            name: "test".to_string(),
            directions: vec![Direction::Minimize, Direction::Maximize],
            completed_trials: 5,
            total_trials: 10,
            param_names: vec!["x".to_string()],
            objective_names: vec!["y".to_string()],
            user_attr_names: vec![],
            has_constraints: false,
            param_bounds: Default::default(),
        };
        let app_meta = convert_study_meta(core_meta);
        assert_eq!(app_meta.directions[0], Direction::Minimize);
        assert_eq!(app_meta.directions[1], Direction::Maximize);
        assert_eq!(app_meta.completed_trials, 5usize);
    }
}
