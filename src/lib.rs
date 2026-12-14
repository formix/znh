//! znh: a scene-based text adventure interpreter (zork + nethack) running
//! scenarios written in the znh scenario format with a modified DCC ruleset.

pub mod dice;
pub mod engine;
pub mod parser;
pub mod party;
pub mod scenario;
pub mod settings;
pub mod tables;

pub use engine::Game;
pub use scenario::Scenario;
pub use settings::Settings;
