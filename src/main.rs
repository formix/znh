//! Command line: `znh play <scenario dir>` and `znh check <scenario dir>`.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use znh::{Game, Scenario, Settings};

const USAGE: &str = "usage:
  znh play <scenario-dir> [--seed N] [--load FILE] [--settings FILE]
                                                     play a scenario
  znh check <scenario-dir>                           load and validate only

Game settings (the campaign rules, such as rerolling weak PCs) are read from
--settings FILE, else $ZNH_SETTINGS, else settings.yaml in %APPDATA%\\znh
(Windows) or ~/.config/znh; the file is created with the defaults when
missing. A save keeps the settings its game started with.

In the game, `save [FILE]` writes a save (default: <scenario id>.save.json in
the current directory), `load FILE` restores one, and `exit` (or `quit`) asks
for confirmation, then saves and leaves. Ctrl+C saves and leaves at once.
Exiting saves to the file last loaded or saved, else the default; resume with
`--load FILE`.";

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct SaveFile {
    znh_save: u32,
    scenario: String,
    seed: u64,
    /// The game settings the game started with (older saves: defaults).
    #[serde(default)]
    settings: Settings,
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
        if preformatted(l) {
            println!("{l}");
        } else {
            println!("{}", wrap(l, 78));
        }
    }
}

/// Box-drawn lines (the character sheet) are laid out already: no rewrap.
fn preformatted(line: &str) -> bool {
    line.starts_with(|c: char| ('\u{2500}'..='\u{257F}').contains(&c))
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
    let mut settings_file: Option<String> = None;
    let mut it = opts.iter();
    while let Some(o) = it.next() {
        match o.as_str() {
            "--seed" => seed = it.next().and_then(|s| s.parse().ok()),
            "--load" => load_file = it.next().cloned(),
            "--settings" => settings_file = it.next().cloned(),
            _ => {
                eprintln!("{USAGE}");
                return 2;
            }
        }
    }
    if load(dir).is_none() {
        return 1;
    }
    let mut game = match &load_file {
        Some(f) => match restore(dir, f) {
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
            let settings = match settings_file
                .map(std::path::PathBuf::from)
                .or_else(Settings::default_path)
            {
                Some(path) => match Settings::load(&path) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("{e}");
                        return 1;
                    }
                },
                None => Settings::default(),
            };
            let mut g = Game::with_settings(load(dir).unwrap(), seed, settings);
            print(&g.start());
            g
        }
    };
    // Where exiting saves: the file last loaded or saved, else the default.
    let mut save_to = load_file.unwrap_or_else(|| default_save(&game));
    // What Ctrl+C saves: refreshed after every command, written by the
    // handler thread, which then ends the process.
    let autosave = Arc::new(Mutex::new((save_to.clone(), snapshot(&game))));
    {
        let autosave = Arc::clone(&autosave);
        let dir = dir.to_string();
        let handler = ctrlc::set_handler(move || {
            let guard = autosave.lock().unwrap_or_else(|e| e.into_inner());
            println!();
            save_and_report(&dir, &guard.0, &guard.1);
            io::stdout().flush().ok();
            std::process::exit(0);
        });
        if let Err(e) = handler {
            eprintln!("(Ctrl+C will not save: {e})");
        }
    }
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    let read = |line: &mut String| stdin.lock().read_line(line).unwrap_or(0);
    loop {
        *autosave.lock().unwrap_or_else(|e| e.into_inner()) = (save_to.clone(), snapshot(&game));
        print!("\n> ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if read(&mut line) == 0 {
            println!();
            // End of input typed at a terminal (Ctrl+D, Ctrl+Z) leaves like
            // `exit`; a piped script that runs out just stops.
            if interactive {
                save_and_report(dir, &save_to, &snapshot(&game));
            }
            return 0;
        }
        let cmd = line.trim();
        let mut words = cmd.split_whitespace();
        match words.next() {
            Some("exit" | "quit" | "q") if words.next().is_none() => {
                print!("Save and exit? (y/n) ");
                io::stdout().flush().ok();
                let mut answer = String::new();
                let eof = read(&mut answer) == 0;
                match answer.trim().to_lowercase().as_str() {
                    "y" | "yes" => {}
                    _ if eof => println!(),
                    _ => {
                        println!("Carrying on.");
                        continue;
                    }
                }
                return if save_and_report(dir, &save_to, &snapshot(&game)) {
                    0
                } else {
                    1
                };
            }
            Some("save") => {
                let file = words
                    .next()
                    .map(String::from)
                    .unwrap_or_else(|| save_to.clone());
                if write_save(&file, &snapshot(&game)) {
                    println!("Saved to {file}.");
                    save_to = file;
                }
            }
            Some("load") => match words.next() {
                Some(f) => match restore(dir, f) {
                    Ok(g) => {
                        game = g;
                        save_to = f.to_string();
                    }
                    Err(e) => println!("{e}"),
                },
                None => println!("load <file>"),
            },
            _ => print(&game.command(cmd)),
        }
    }
}

fn default_save(game: &Game) -> String {
    format!("{}.save.json", game.scenario().id)
}

fn snapshot(game: &Game) -> SaveFile {
    SaveFile {
        znh_save: 1,
        scenario: game.scenario().id.clone(),
        seed: game.seed(),
        settings: game.settings().clone(),
        commands: game.journal().to_vec(),
    }
}

fn write_save(file: &str, save: &SaveFile) -> bool {
    match std::fs::write(file, serde_json::to_string_pretty(save).unwrap()) {
        Ok(()) => true,
        Err(e) => {
            println!("Could not save to {file}: {e}");
            false
        }
    }
}

/// Save on the way out and say how to pick the game up again.
fn save_and_report(dir: &str, file: &str, save: &SaveFile) -> bool {
    if !write_save(file, save) {
        return false;
    }
    let shown = std::fs::canonicalize(file)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| file.to_string());
    println!("Saved to {shown}.");
    println!("Resume with: znh play {dir} --load {file}");
    true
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
    let mut g = Game::replay_with(sc, save.seed, save.settings.clone(), &save.commands);
    println!("Restored {} commands.", save.commands.len());
    print(&g.look());
    Ok(g)
}
