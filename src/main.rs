//! Command line: `znh play <scenario dir>` and `znh check <scenario dir>`.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use znh::{Game, Scenario};

const USAGE: &str = "usage:
  znh play <scenario-dir> [--seed N] [--load FILE]   play a scenario
  znh check <scenario-dir>                           load and validate only

In the game, `save [FILE]` writes a save (default: <scenario id>.save.json),
`load FILE` restores one and `quit` leaves.";

#[derive(serde::Serialize, serde::Deserialize)]
struct SaveFile {
    znh_save: u32,
    scenario: String,
    seed: u64,
    /// The change log: every command since the start, replayed on load.
    commands: Vec<String>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(|s| s.as_str()) {
        Some("check") if args.len() == 2 => check(&args[1]),
        Some("play") if args.len() >= 2 => play(&args[1], &args[2..]),
        Some(dir) if !dir.starts_with('-') && Path::new(dir).is_dir() => play(dir, &args[1..]),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}

fn load(dir: &str) -> Option<Scenario> {
    match Scenario::load_dir(dir) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("{e}");
            None
        }
    }
}

fn check(dir: &str) -> i32 {
    let Some(sc) = load(dir) else { return 1 };
    let objects = sc.objects.len();
    println!(
        "{} ({}): OK. {} scenes, {} transitions, {} objects, {} encounters, {} npcs, {} endings.",
        sc.title,
        sc.id,
        sc.scenes.len(),
        sc.transitions.len(),
        objects,
        sc.encounters.len(),
        sc.npcs.len(),
        sc.endings.len()
    );
    0
}

fn print(lines: &[String]) {
    for l in lines {
        println!("{}", wrap(l, 78));
    }
}

fn wrap(text: &str, width: usize) -> String {
    let indent: String = text.chars().take_while(|c| *c == ' ').collect();
    let mut out = String::new();
    let mut line = indent.clone();
    for word in text.split_whitespace() {
        if line.len() > indent.len() && line.len() + 1 + word.len() > width {
            out.push_str(&line);
            out.push('\n');
            line = indent.clone();
        }
        if line.len() > indent.len() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push_str(&line);
    out
}

fn play(dir: &str, opts: &[String]) -> i32 {
    let mut seed: Option<u64> = None;
    let mut load_file: Option<String> = None;
    let mut it = opts.iter();
    while let Some(o) = it.next() {
        match o.as_str() {
            "--seed" => seed = it.next().and_then(|s| s.parse().ok()),
            "--load" => load_file = it.next().cloned(),
            _ => {
                eprintln!("{USAGE}");
                return 2;
            }
        }
    }
    if load(dir).is_none() {
        return 1;
    }
    let mut game = match load_file {
        Some(f) => match restore(dir, &f) {
            Ok(g) => g,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        },
        None => {
            let seed = seed.unwrap_or_else(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(1)
            });
            let mut g = Game::new(load(dir).unwrap(), seed);
            print(&g.start());
            g
        }
    };
    let stdin = io::stdin();
    loop {
        print!("\n> ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            println!();
            return 0;
        }
        let cmd = line.trim();
        let mut words = cmd.split_whitespace();
        match words.next() {
            Some("quit" | "q") => return 0,
            Some("save") => {
                let file = words
                    .next()
                    .map(String::from)
                    .unwrap_or_else(|| format!("{}.save.json", game.scenario().id));
                let save = SaveFile {
                    znh_save: 1,
                    scenario: game.scenario().id.clone(),
                    seed: game.seed(),
                    commands: game.journal().to_vec(),
                };
                match std::fs::write(&file, serde_json::to_string_pretty(&save).unwrap()) {
                    Ok(()) => println!("Saved to {file}."),
                    Err(e) => println!("Could not save: {e}"),
                }
            }
            Some("load") => match words.next() {
                Some(f) => match restore(dir, f) {
                    Ok(g) => game = g,
                    Err(e) => println!("{e}"),
                },
                None => println!("load <file>"),
            },
            _ => print(&game.command(cmd)),
        }
    }
}

fn restore(dir: &str, file: &str) -> Result<Game, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let save: SaveFile = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    let sc = Scenario::load_dir(dir).map_err(|e| e.to_string())?;
    if save.scenario != sc.id {
        return Err(format!(
            "{file} is a save for `{}`, not `{}`",
            save.scenario, sc.id
        ));
    }
    let mut g = Game::replay(sc, save.seed, &save.commands);
    println!("Restored {} commands.", save.commands.len());
    print(&g.look());
    Ok(g)
}
