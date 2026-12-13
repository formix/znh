//! The command line's exit paths: `exit`/`quit` confirm then save, Ctrl+C
//! saves at once, and `--load` resumes the save.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SCENARIO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios/delian_tomb");
const SAVE: &str = "delian_tomb.save.json";

/// A fresh, empty working directory per test.
fn workdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("znh-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn znh(dir: &Path, args: &[&str], input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_znh"))
        .args(["play", SCENARIO])
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "znh failed");
    String::from_utf8(out.stdout).unwrap()
}

fn saved_commands(dir: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join(SAVE)).expect("save written");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn exit_asks_then_saves_and_load_resumes() {
    let dir = workdir("exit");
    let out = znh(&dir, &["--seed", "3"], "look\nexit\nn\nquit\ny\n");
    assert!(out.contains("Save and exit? (y/n) Carrying on."));
    assert!(out.contains("Resume with: znh play"));
    assert!(out.contains(&format!("--load {SAVE}")));
    assert_eq!(saved_commands(&dir), vec!["look"]);

    // Resume, play on, exit again: the same file grows.
    let out = znh(&dir, &["--load", SAVE], "time\nq\nyes\n");
    assert!(out.contains("Restored 1 commands."));
    assert_eq!(saved_commands(&dir), vec!["look", "time"]);
}

#[test]
fn piped_input_running_out_does_not_save() {
    let dir = workdir("eof");
    znh(&dir, &["--seed", "3"], "look\n");
    assert!(!dir.join(SAVE).exists());
}

#[test]
fn exit_saves_to_the_file_last_saved() {
    let dir = workdir("saveas");
    znh(
        &dir,
        &["--seed", "3"],
        "look\nsave mine.json\ntime\nexit\ny\n",
    );
    assert!(!dir.join(SAVE).exists());
    let text = std::fs::read_to_string(dir.join("mine.json")).unwrap();
    assert!(text.contains("\"time\""));
}

#[cfg(unix)]
#[test]
fn ctrl_c_saves_and_exits() {
    let dir = workdir("sigint");
    let mut child = Command::new(env!("CARGO_BIN_EXE_znh"))
        .args(["play", SCENARIO, "--seed", "3"])
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    stdin.write_all(b"look\ntime\n").unwrap();
    stdin.flush().unwrap();
    // Wait until both commands ran: their output is followed by a prompt.
    let mut seen = String::new();
    while !seen.contains("It is ") {
        let mut l = String::new();
        if stdout.read_line(&mut l).unwrap() == 0 {
            break;
        }
        seen.push_str(&l);
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    let ok = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(ok.success());
    let status = child.wait().unwrap();
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    assert!(status.success(), "exit status {status:?}");
    assert!(rest.contains("Resume with:"), "output: {rest}");
    assert_eq!(saved_commands(&dir), vec!["look", "time"]);
}
