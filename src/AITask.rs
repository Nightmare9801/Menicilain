use crate::{Direction::Direction, Position::Position};

#[derive(Clone, Debug)]
pub enum AITask {
    VentAnomaly { pos: Position, dir: Direction },
    SealDoor { pos: Position, dir: Direction },
    RestoreOwnPower { blockade_pos: Position },
    CutRivalPower { target_pos: Position },
    EnableBaitShrieker { pos: Position },
    DisableNearbyShrieker { pos: Position },
    RepairSector { pos: Position, glue_spend: u32 },
    ShareCard { to_uid: u64, card_id: u16 },
}