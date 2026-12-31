#[test]
fn pagination_cannot_override_a_decision_with_a_constant() {
    let layout = include_str!("../src/lib.rs");
    assert!(
        !layout
            .split("||")
            .skip(1)
            .any(|rhs| rhs.trim_start().starts_with("true")),
        "an unconditional || true bypasses the pagination decision"
    );
}
