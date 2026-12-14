use std::process::{Command, Output};

fn sculta(args: &[&str], env_root: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sculta"));
    cmd.args(args).env_remove("SCULTA_MCP_ROOT");
    if let Some(root) = env_root {
        cmd.env("SCULTA_MCP_ROOT", root);
    }
    cmd.output().expect("run sculta doctor")
}

fn temp_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sculta_doctor_{label}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn doctor_reports_cli_and_unrestricted_mcp_root() {
    let output = sculta(&["doctor"], None);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("doctor"), "{text}");
    assert!(text.contains("cli"), "{text}");
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
    assert!(text.contains("mcp-root"), "{text}");
    assert!(text.contains("unrestricted"), "{text}");
    assert!(text.contains("No errors"), "{text}");
}

#[test]
fn doctor_json_is_machine_readable() {
    let output = sculta(&["doctor", "--json"], None);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid doctor json");
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(report["platform"]["os"], std::env::consts::OS);
    let checks = report["checks"].as_array().expect("checks array");
    for name in ["cli", "wasm", "node", "npm", "mcp-root"] {
        assert!(
            checks.iter().any(|check| check["name"] == name),
            "missing {name}: {report}"
        );
    }
    let cli = checks.iter().find(|check| check["name"] == "cli").unwrap();
    assert_eq!(cli["status"], "ok");
}

#[test]
fn doctor_fails_on_an_invalid_mcp_root() {
    let dir = temp_dir("invalid_root");
    let file = dir.join("not-a-directory");
    std::fs::write(&file, b"x").expect("write file");

    let output = sculta(&["doctor"], Some(file.to_str().unwrap()));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("ERROR"), "{text}");
    assert!(text.contains("not a folder"), "{text}");

    let output = sculta(&["doctor", "--json"], Some(file.to_str().unwrap()));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid doctor json");
    assert_eq!(report["ok"], false, "{report}");
    let root = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == "mcp-root")
        .unwrap();
    assert_eq!(root["status"], "error", "{report}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn doctor_accepts_a_valid_mcp_root_and_rejects_unknown_flags() {
    let dir = temp_dir("valid_root");
    let output = sculta(&["doctor", "--json"], Some(dir.to_str().unwrap()));
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid doctor json");
    let root = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == "mcp-root")
        .unwrap();
    assert_eq!(root["status"], "ok", "{report}");
    assert!(
        root["detail"]
            .as_str()
            .unwrap()
            .contains(&dir.display().to_string()),
        "{report}"
    );

    let output = sculta(&["doctor", "--nope"], None);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--nope"),
        "{output:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
