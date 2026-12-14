//! Classic text-adventure parser (no LLM): tokenizer, longest-match verb
//! phrases (with split phrasal verbs such as `put the fire out`), a noun
//! phrase and an optional preposition with a second noun phrase.

use std::collections::HashMap;

/// Built-in verbs: canonical name, then every phrase that means it.
pub const BUILTIN: &[(&str, &[&str])] = &[
    ("look", &["look", "l", "look around"]),
    (
        "examine",
        &[
            "examine", "x", "look at", "inspect", "check", "describe", "read", "study",
        ],
    ),
    ("take", &["take", "get", "grab", "pick up", "collect"]),
    ("drop", &["drop", "put down", "discard"]),
    ("inventory", &["inventory", "inv", "i"]),
    ("status", &["status", "party", "group"]),
    (
        "sheet",
        &["sheet", "sheets", "stats", "character sheet", "character"],
    ),
    (
        "search",
        &[
            "search",
            "look under",
            "look behind",
            "look in",
            "rummage",
            "search for",
        ],
    ),
    (
        "go",
        &[
            "go",
            "walk",
            "move",
            "head",
            "enter",
            "climb",
            "travel",
            "go to",
            "walk to",
            "go through",
            "proceed",
        ],
    ),
    ("open", &["open"]),
    ("close", &["close", "shut"]),
    ("unlock", &["unlock"]),
    ("lock", &["lock"]),
    ("light", &["light", "ignite", "kindle"]),
    ("douse", &["douse", "extinguish", "snuff", "put out"]),
    (
        "talk",
        &[
            "talk",
            "talk to",
            "talk with",
            "speak to",
            "speak with",
            "greet",
            "hail",
        ],
    ),
    ("ask", &["ask"]),
    ("recruit", &["recruit", "hire", "enlist"]),
    ("dismiss", &["dismiss", "release", "send away"]),
    ("order", &["order", "march", "marching order"]),
    ("wait", &["wait", "rest", "z"]),
    (
        "camp",
        &["camp", "make camp", "pitch camp", "sleep", "bed down"],
    ),
    (
        "attack",
        &["attack", "hit", "fight", "kill", "strike", "charge"],
    ),
    ("flee", &["flee", "run", "retreat", "run away", "escape"]),
    ("parley", &["parley", "negotiate"]),
    ("surrender", &["surrender", "yield"]),
    ("time", &["time", "clock"]),
    ("help", &["help", "?", "commands"]),
    ("break", &["break", "smash"]),
    ("give", &["give", "hand"]),
    ("put", &["put", "place", "insert"]),
    ("use", &["use"]),
    ("say", &["say", "shout"]),
];

pub const DIRECTIONS: &[(&str, &[&str])] = &[
    ("north", &["n", "north"]),
    ("south", &["s", "south"]),
    ("east", &["e", "east"]),
    ("west", &["w", "west"]),
    ("northeast", &["ne", "northeast"]),
    ("northwest", &["nw", "northwest"]),
    ("southeast", &["se", "southeast"]),
    ("southwest", &["sw", "southwest"]),
    ("up", &["u", "up", "upstairs"]),
    ("down", &["d", "down", "downstairs"]),
];

const ARTICLES: &[&str] = &["the", "a", "an", "some", "my", "our", "this", "that"];
const PREPOSITIONS: &[&str] = &[
    "with", "in", "into", "on", "onto", "to", "about", "at", "from", "under", "using", "inside",
    "for",
];

/// Canonical direction for a word (`n` -> `north`).
pub fn direction(word: &str) -> Option<&'static str> {
    DIRECTIONS
        .iter()
        .find(|(_, ws)| ws.contains(&word))
        .map(|(d, _)| *d)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// The verb phrase as typed, normalized (`put out`).
    pub phrase: String,
    /// The built-in canonical verb, or the phrase for an authored verb.
    pub verb: String,
    pub builtin: bool,
    pub direct: Vec<String>,
    pub prep: Option<String>,
    pub indirect: Vec<String>,
}

pub struct Parser {
    /// phrase words -> canonical built-in verb (None for authored verbs).
    phrases: HashMap<Vec<String>, Option<String>>,
}

pub fn tokenize(input: &str) -> Vec<String> {
    let cleaned: String = input
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' || c == '?' {
                c
            } else {
                ' '
            }
        })
        .collect();
    cleaned
        .split_whitespace()
        .filter(|w| !ARTICLES.contains(w))
        .map(|w| w.to_string())
        .collect()
}

impl Parser {
    /// A parser knowing the built-in verbs plus the scenario's authored ones.
    pub fn new<'a>(authored: impl IntoIterator<Item = &'a str>) -> Parser {
        let mut phrases = HashMap::new();
        for verb in authored {
            let words = tokenize(verb);
            if !words.is_empty() {
                phrases.insert(words, None);
            }
        }
        // Built-ins win the canonical slot; the engine still matches the
        // literal phrase against authored interactions first.
        for (canon, list) in BUILTIN {
            for p in *list {
                phrases.insert(tokenize(p), Some(canon.to_string()));
            }
        }
        Parser { phrases }
    }

    pub fn parse(&self, input: &str) -> Result<Parsed, String> {
        let tokens = tokenize(input);
        if tokens.is_empty() {
            return Err("Say something.".into());
        }
        // A bare direction is a move.
        if tokens.len() == 1
            && let Some(d) = direction(&tokens[0])
        {
            return Ok(Parsed {
                phrase: "go".into(),
                verb: "go".into(),
                builtin: true,
                direct: vec![d.to_string()],
                prep: None,
                indirect: vec![],
            });
        }
        // Longest verb phrase, contiguous or split around the noun.
        let mut best: Option<(&Vec<String>, bool)> = None;
        for p in self.phrases.keys() {
            let contiguous = tokens.len() >= p.len() && tokens[..p.len()] == p[..];
            let split = !contiguous
                && p.len() >= 2
                && tokens.len() > p.len()
                && tokens[0] == p[0]
                && tokens[tokens.len() - (p.len() - 1)..] == p[1..];
            if !(contiguous || split) {
                continue;
            }
            let better = match best {
                None => true,
                Some((b, bc)) => p.len() > b.len() || (p.len() == b.len() && contiguous && !bc),
            };
            if better {
                best = Some((p, contiguous));
            }
        }
        let Some((phrase, contiguous)) = best else {
            return Err(format!("I don't know how to \"{}\".", tokens[0]));
        };
        let rest: Vec<String> = if contiguous {
            tokens[phrase.len()..].to_vec()
        } else {
            tokens[1..tokens.len() - (phrase.len() - 1)].to_vec()
        };
        let canon = self.phrases[phrase].clone();
        let phrase_text = phrase.join(" ");
        let (direct, prep, indirect) = split_prep(&rest);
        Ok(Parsed {
            verb: canon.clone().unwrap_or_else(|| phrase_text.clone()),
            builtin: canon.is_some(),
            phrase: phrase_text,
            direct,
            prep,
            indirect,
        })
    }

    /// The canonical built-in verb for a phrase, if it is one.
    pub fn builtin_of(&self, phrase: &str) -> Option<String> {
        self.phrases.get(&tokenize(phrase)).cloned().flatten()
    }
}

fn split_prep(rest: &[String]) -> (Vec<String>, Option<String>, Vec<String>) {
    // The first preposition after at least one word splits the phrase; a
    // leading one (`go to inn` handled by phrases) is kept as part of it.
    for (i, w) in rest.iter().enumerate() {
        if i > 0 && PREPOSITIONS.contains(&w.as_str()) {
            return (rest[..i].to_vec(), Some(w.clone()), rest[i + 1..].to_vec());
        }
    }
    let rest: Vec<String> = match rest.first() {
        Some(w) if PREPOSITIONS.contains(&w.as_str()) => rest[1..].to_vec(),
        _ => rest.to_vec(),
    };
    (rest, None, vec![])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Parser {
        Parser::new([
            "put out",
            "sneak past",
            "creep past",
            "swear",
            "jam",
            "wedge shut",
            "read",
        ])
    }

    fn words(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn phrasal_verbs_contiguous_and_split() {
        let a = p().parse("put out the burning barn").unwrap();
        assert_eq!(a.phrase, "put out");
        assert_eq!(a.direct, words("burning barn"));
        let b = p().parse("put the barn out").unwrap();
        assert_eq!(b.phrase, "put out");
        assert_eq!(b.direct, words("barn"));
        let c = p().parse("pick up the spear").unwrap();
        assert_eq!(
            (c.verb.as_str(), c.direct.clone()),
            ("take", words("spear"))
        );
        let d = p().parse("pick the spear up").unwrap();
        assert_eq!(d.verb, "take");
        let e = p().parse("wedge the plate shut").unwrap();
        assert_eq!(
            (e.phrase.as_str(), e.direct.clone()),
            ("wedge shut", words("plate"))
        );
    }

    #[test]
    fn directions_and_synonyms() {
        assert_eq!(p().parse("n").unwrap().direct, words("north"));
        let g = p().parse("go north").unwrap();
        assert_eq!((g.verb.as_str(), g.direct.clone()), ("go", words("north")));
        assert_eq!(p().parse("x statue").unwrap().verb, "examine");
        assert_eq!(p().parse("look at the statue").unwrap().verb, "examine");
        assert_eq!(p().parse("l").unwrap().verb, "look");
    }

    #[test]
    fn prepositions() {
        let a = p().parse("ask Odda about the tomb").unwrap();
        assert_eq!(a.verb, "ask");
        assert_eq!(a.direct, words("odda"));
        assert_eq!(a.prep.as_deref(), Some("about"));
        assert_eq!(a.indirect, words("tomb"));
        let b = p().parse("talk to brannoc").unwrap();
        assert_eq!(
            (b.verb.as_str(), b.direct.clone()),
            ("talk", words("brannoc"))
        );
        let c = p().parse("put coin in brazier").unwrap();
        assert_eq!(
            (c.direct.clone(), c.indirect.clone()),
            (words("coin"), words("brazier"))
        );
    }

    #[test]
    fn authored_verbs_and_unknown_words() {
        let a = p().parse("sneak past the goblins").unwrap();
        assert_eq!((a.phrase.as_str(), a.builtin), ("sneak past", false));
        let r = p().parse("read oath").unwrap();
        assert_eq!((r.phrase.as_str(), r.verb.as_str()), ("read", "examine"));
        assert!(p().parse("frobnicate it").is_err());
    }
}
