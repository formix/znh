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
        .env("ZNH_SETTINGS", dir.join("settings.yaml"))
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
    assert!(out.contains("Resume with: znh play"));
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
        .env("ZNH_SETTINGS", dir.join("settings.yaml"))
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

/// Sum of the modifiers on each sheet's two ability rows, per sheet.
fn sheet_totals(out: &str) -> Vec<i32> {
    let mut totals = Vec::new();
    let mut cur: Option<i32> = None;
    for l in out.lines() {
        if l.contains("│ Str ") || l.contains("│ Per ") {
            let sum: i32 = l
                .split('(')
                .skip(1)
                .filter_map(|p| p.split(')').next()?.parse::<i32>().ok())
                .sum();
            cur = Some(cur.unwrap_or(0) + sum);
            if l.contains("│ Per ") {
                totals.push(cur.take().unwrap());
            }
        }
    }
    totals
}

#[test]
fn game_settings_are_created_read_and_kept_in_the_save() {
    let dir = workdir("settings");
    // First run writes the default settings file.
    znh(&dir, &["--seed", "1"], "look\n");
    let text = std::fs::read_to_string(dir.join("settings.yaml")).expect("settings created");
    assert!(text.contains("min_total_modifier: 0"), "{text}");
    // A stricter campaign rule applies to new games.
    std::fs::write(dir.join("settings.yaml"), "min_total_modifier: 4\n").unwrap();
    for seed in ["1", "2", "3"] {
        let out = znh(&dir, &["--new-campaign", "--seed", seed], "sheet\nsave\n");
        let totals = sheet_totals(&out);
        assert_eq!(totals.len(), 4, "{out}");
        assert!(totals.iter().all(|t| *t >= 4), "{totals:?}\n{out}");
    }
    let save = std::fs::read_to_string(dir.join(SAVE)).unwrap();
    assert!(save.contains("\"min_total_modifier\": 4"), "{save}");
    // Loading replays with the save's settings, not the file's.
    std::fs::write(dir.join("settings.yaml"), "min_total_modifier: -18\n").unwrap();
    let out = znh(&dir, &["--load", SAVE], "sheet\n");
    let totals = sheet_totals(&out);
    assert!(totals.iter().all(|t| *t >= 4), "{totals:?}\n{out}");
    // A typo in the file is an error, not silently ignored.
    std::fs::write(dir.join("settings.yaml"), "min_total: 4\n").unwrap();
    let st = Command::new(env!("CARGO_BIN_EXE_znh"))
        .args(["play", SCENARIO])
        .current_dir(&dir)
        .env("ZNH_SETTINGS", dir.join("settings.yaml"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!st.success());
}

#[test]
fn the_campaign_continues_from_the_last_save_unless_new_campaign() {
    let dir = workdir("legacy");
    znh(&dir, &["--seed", "3"], "look\nexit\ny\n");
    // Plain `play` picks up the last save.
    let out = znh(&dir, &[], "time\nexit\ny\n");
    assert!(out.contains("Continuing the campaign from"), "{out}");
    assert!(out.contains("Restored 1 commands."), "{out}");
    assert_eq!(saved_commands(&dir), vec!["look", "time"]);
    // The last save follows `save FILE`.
    znh(&dir, &[], "save other.json\nwait 10\nexit\ny\n");
    let out = znh(&dir, &[], "exit\ny\n");
    assert!(out.contains("other.json"), "{out}");
    assert!(out.contains("Restored 3 commands."), "{out}");
    // --new-campaign starts over.
    let out = znh(&dir, &["--new-campaign", "--seed", "5"], "exit\ny\n");
    assert!(!out.contains("Continuing"), "{out}");
    assert!(saved_commands(&dir).is_empty());
    let out = znh(&dir, &[], "exit\ny\n");
    assert!(out.contains("Restored 0 commands."), "{out}");
}
