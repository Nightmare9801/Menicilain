use crate::Position::Position;

#[derive(Clone, Debug)]
pub struct Shriekers {
    pub uid: u16,
    pub active: bool,
    pub turn_until_resonant_discordo: u64,
    pub turn_until_move: u64,
    pub close_turn: i64,
    pub noise_value: u64,
    pub pos: Position,
}