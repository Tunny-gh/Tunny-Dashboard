#[derive(Debug, Clone, Default)]
pub struct SensitivityResult {
    pub param_names: Vec<String>,
    /// Nominal parameters excluded from Spearman/Ridge, not measured zero effects.
    pub unsupported_categorical: Vec<String>,
    pub objective_names: Vec<String>,
    pub spearman: Vec<Vec<f64>>, // [param][objective]
    pub ridge: Vec<RidgeResult>,
    pub rf_anova: Option<TreeImportanceResult>,
    pub mdi: Option<TreeImportanceResult>,
    pub shap: Option<TreeImportanceResult>,
    pub permutation: Option<TreeImportanceResult>,
    pub ard: Option<ArdResult>,
}

#[derive(Debug, Clone)]
pub struct TreeImportanceResult {
    pub importances: Vec<Vec<f64>>, // [param][objective]
    pub r_squared: Vec<f64>,        // [objective]
}

/// ARD importance for one objective, in the same parameter order as `SensitivityResult`.
#[derive(Debug, Clone)]
pub struct ArdResult {
    pub importances: Vec<f64>,
    pub r_squared: f64,
}

#[derive(Debug, Clone)]
pub struct RidgeResult {
    pub beta: Vec<f64>,
    pub r_squared: f64,
}

#[derive(Debug, Clone)]
pub struct SobolResult {
    pub param_names: Vec<String>,
    pub objective_names: Vec<String>,
    pub first_order: Vec<Vec<f64>>,
    pub total_effect: Vec<Vec<f64>>,
    pub r_squared: Vec<f64>, // surrogate fit per objective
    pub n_samples: usize,
}
