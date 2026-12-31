use std::{fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "timespot-test-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        Self(path)
    }
    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_timespot"))
            .env("TIMESPOT_STATE", &self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
#[test]
fn cli_clock_json_and_ambiguous_names() {
    let f = Fixture::new();
    let output = f.ok(&["--home", "UTC", "now", "Asia/Kathmandu", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["utc_offset"], "+05:45");
    assert_eq!(value["difference"], "+05:45");
    assert!(!f.run(&["now", "London"]).status.success());
}
#[test]
fn bookmark_and_event_persistence() {
    let f = Fixture::new();
    f.ok(&["bookmark", "add", "Tokyo"]);
    f.ok(&["bookmark", "add", "Tokyo"]);
    assert_eq!(
        f.ok(&["bookmark", "list"]).matches("Tokyo, Japan").count(),
        1
    );
    f.ok(&[
        "event",
        "add",
        "Demo",
        "--location",
        "Tokyo",
        "--start",
        "2030-01-15 20:00",
    ]);
    assert!(f
        .ok(&["--home", "UTC", "event", "list"])
        .contains("2030-01-15 11:00:00"));
    f.ok(&["event", "remove", "Demo"]);
    f.ok(&["bookmark", "remove", "Tokyo"]);
    assert!(f.ok(&["bookmark", "list"]).contains("No bookmarks"));
    assert!(f.ok(&["event", "list"]).contains("No events"));
}
#[test]
fn damaged_state_is_not_overwritten() {
    let f = Fixture::new();
    if let Some(parent) = f.0.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&f.0, "not json").unwrap();
    assert!(!f.run(&["bookmark", "add", "Tokyo"]).status.success());
    assert_eq!(fs::read_to_string(&f.0).unwrap(), "not json");
}
