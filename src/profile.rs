use std::io;

pub const WIDTH: u16 = 16;
pub const HEIGHT: u16 = 16;
pub const NOISE_DECAY: f64 = 0.9899;
pub const GENERATOR_SPAWN_PROBABILITY: f64 = 0.06;
pub const MAIN_ROOM_X: u16 = WIDTH >> 1;
pub const MAIN_ROOM_Y: u16 = HEIGHT >> 1;
pub const MAX_DAMAGE: f64 = 14.0;
pub const OPERATOR_UID: u64 = u64::MAX;
pub const TRUST_SHARE_THRESHOLD: f64 = 75.0;
pub const MIN_POWER: f64 = 65.0;
pub const POWER_COST: f64 = 20.0;
pub const COOLDOWN_TICKS: u64 = 150;
pub const MIN_ONLINE_GENS: usize = 2;

// Balance & Economy Constants
pub const ELEC_COST_MULTIPLIER: f64 = 7.5;
pub const SHRIEKER_UPKEEP_PER_TICK: f64 = 7.0;
pub const GENERATOR_OUTPUT_PER_TICK: f64 = 4.5;
pub const SHRIEKER_SHARD_INTERVAL: u64 = 60;
pub const SHRIEKER_SHARD_DAMAGE: f64 = 35.0;
pub const SHRIEKER_REBOOT_TICKS: i64 = 550;
pub const DOOR_AUTO_CLOSE_TICKS: u8 = 5;
pub const GLUE_HP_PER_UNIT: f64 = 1.0;

pub const name1: [&str; 8] = [
    "BLACK",
    "GREY",
    "HOLLOW",
    "WHITE",
    "OLD",
    "STRAY",
    "LOUD",
    "SILENT",
];

#[allow(dead_code)]
fn read_u16() -> u16 {
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .expect("Failed to read line");

    input
        .trim()
        .parse()
        .expect("Please enter a valid u16 number (0 to 65535)")
}