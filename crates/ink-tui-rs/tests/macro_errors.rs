//! Locks in the messages for mistakes in `jsx!` and `#[component]`.
//!
//! After changing one, run `TRYBUILD=overwrite cargo test --test macro_errors` and review the diff.

#[test]
fn mistakes_get_helpful_messages() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
