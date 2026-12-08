//! Error text of the unsupported constraint kind and setting (FR-015).

use loop_common_core::CoreError;

#[test]
fn unsupported_constraint_text_names_kind_and_method() {
    let error = CoreError::UnsupportedConstraint {
        kind: "gradient_norm".into(),
        method: "fdi".into(),
    };
    assert_eq!(
        error.to_string(),
        "method fdi does not support the constraint kind gradient_norm"
    );
}

#[test]
fn unsupported_setting_text_names_setting_and_method() {
    let error = CoreError::UnsupportedSetting {
        setting: "constant_norm".into(),
        method: "fdi".into(),
    };
    assert_eq!(
        error.to_string(),
        "method fdi does not support the setting constant_norm"
    );
}
