//! Seedable dice: `NdS±M` expressions, the DCC dice chain and a small
//! deterministic RNG (SplitMix64) so that a seed plus a command journal
//! always replays the same game.

use std::fmt;

/// The DCC dice chain (data/tables/character.yaml `dice_chain`).
pub const DICE_CHAIN: [u32; 14] = [3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 30, 100];

/// Deterministic random number generator (SplitMix64).
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (n > 0).
    pub fn below(&mut self, n: u64) -> u64 {
        // Rejection sampling keeps the distribution exact.
        let zone = u64::MAX - (u64::MAX % n);
        loop {
            let v = self.next_u64();
            if v < zone {
                return v % n;
            }
        }
    }

    /// Roll one die with `sides` faces.
    pub fn die(&mut self, sides: u32) -> i32 {
        self.below(sides.max(1) as u64) as i32 + 1
    }

    /// A float in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }

    /// Index chosen with the given weights; `None` when they sum to 0.
    pub fn weighted(&mut self, weights: &[u32]) -> Option<usize> {
        let total: u64 = weights.iter().map(|w| *w as u64).sum();
        if total == 0 {
            return None;
        }
        let mut roll = self.below(total);
        for (i, w) in weights.iter().enumerate() {
            if roll < *w as u64 {
                return Some(i);
            }
            roll -= *w as u64;
        }
        None
    }

    pub fn roll(&mut self, dice: &Dice) -> Roll {
        let rolls: Vec<i32> = (0..dice.count).map(|_| self.die(dice.sides)).collect();
        let total = rolls.iter().sum::<i32>() + dice.modifier;
        Roll {
            dice: dice.clone(),
            rolls,
            total,
        }
    }

    /// Roll an expression that is already known to be valid.
    pub fn roll_expr(&mut self, expr: &str) -> Roll {
        let dice = Dice::parse(expr).unwrap_or(Dice {
            count: 0,
            sides: 1,
            modifier: 0,
        });
        self.roll(&dice)
    }
}

/// A dice expression: `NdS±M`, `dS`, `d%` or a plain integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

impl Dice {
    pub fn parse(text: &str) -> Result<Dice, String> {
        let t: String = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase();
        if t.is_empty() {
            return Err("empty dice expression".into());
        }
        if let Ok(n) = t.parse::<i32>() {
            return Ok(Dice {
                count: 0,
                sides: 1,
                modifier: n,
            });
        }
        let Some(dpos) = t.find('d') else {
            return Err(format!("`{text}` is not a dice expression"));
        };
        let count = if dpos == 0 {
            1
        } else {
            t[..dpos]
                .parse::<u32>()
                .map_err(|_| format!("bad dice count in `{text}`"))?
        };
        let rest = &t[dpos + 1..];
        let (sides_txt, modifier) = match rest.find(['+', '-']) {
            Some(p) => {
                let m = rest[p..]
                    .parse::<i32>()
                    .map_err(|_| format!("bad modifier in `{text}`"))?;
                (&rest[..p], m)
            }
            None => (rest, 0),
        };
        let sides = if sides_txt == "%" {
            100
        } else {
            sides_txt
                .parse::<u32>()
                .map_err(|_| format!("bad die size in `{text}`"))?
        };
        if sides == 0 || count == 0 {
            return Err(format!("`{text}` rolls no dice"));
        }
        Ok(Dice {
            count,
            sides,
            modifier,
        })
    }
}

impl fmt::Display for Dice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.count == 0 {
            return write!(f, "{}", self.modifier);
        }
        write!(f, "{}d{}", self.count, self.sides)?;
        if self.modifier != 0 {
            write!(f, "{:+}", self.modifier)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Roll {
    pub dice: Dice,
    pub rolls: Vec<i32>,
    pub total: i32,
}

impl fmt::Display for Roll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.dice, self.rolls)?;
        if self.dice.modifier != 0 {
            write!(f, "{:+}", self.dice.modifier)?;
        }
        write!(f, " = {}", self.total)
    }
}

/// Move a die along the dice chain, clamped at both ends.
pub fn step_die(sides: u32, steps: i32) -> Result<u32, String> {
    let idx = DICE_CHAIN
        .iter()
        .position(|s| *s == sides)
        .ok_or_else(|| format!("d{sides} is not on the dice chain"))?;
    let new = (idx as i32 + steps).clamp(0, DICE_CHAIN.len() as i32 - 1);
    Ok(DICE_CHAIN[new as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_expressions() {
        assert_eq!(
            Dice::parse("1d8+2").unwrap(),
            Dice {
                count: 1,
                sides: 8,
                modifier: 2
            }
        );
        assert_eq!(
            Dice::parse("d6").unwrap(),
            Dice {
                count: 1,
                sides: 6,
                modifier: 0
            }
        );
        assert_eq!(
            Dice::parse("1d6-1").unwrap(),
            Dice {
                count: 1,
                sides: 6,
                modifier: -1
            }
        );
        assert_eq!(
            Dice::parse("3D8").unwrap(),
            Dice {
                count: 3,
                sides: 8,
                modifier: 0
            }
        );
        assert_eq!(Dice::parse("d%").unwrap().sides, 100);
        assert_eq!(Dice::parse("4").unwrap().modifier, 4);
        assert!(Dice::parse("x").is_err());
        assert!(Dice::parse("2d").is_err());
        assert_eq!(Dice::parse("2d6+1").unwrap().to_string(), "2d6+1");
    }

    #[test]
    fn rolls_stay_in_range_and_replay() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        let d = Dice::parse("3d6+1").unwrap();
        for _ in 0..1000 {
            let r = a.roll(&d);
            assert!((4..=19).contains(&r.total));
            assert_eq!(r.total, b.roll(&d).total);
        }
    }

    #[test]
    fn dice_chain_steps_and_clamps() {
        assert_eq!(step_die(20, -1).unwrap(), 16);
        assert_eq!(step_die(20, 1).unwrap(), 24);
        assert_eq!(step_die(3, -2).unwrap(), 3);
        assert_eq!(step_die(100, 5).unwrap(), 100);
        assert!(step_die(9, 1).is_err());
    }
}
