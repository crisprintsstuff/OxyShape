use std::process::Command;

#[test]
fn version_is_available_without_opening_a_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_oxyshape"))
        .arg("--version")
        .output()
        .expect("run OxyShape");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        concat!("OxyShape ", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}
