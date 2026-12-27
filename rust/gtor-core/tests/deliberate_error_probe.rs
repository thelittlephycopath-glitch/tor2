//! Deliberate error probe: this test is intentionally failing.

#[test]
fn deliberate_error_probe() {
    assert!(false, "deliberate probe failure");
}
