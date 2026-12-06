use crate::{Direction::Direction, Position::Position};

#[derive(Clone, Debug)]
pub enum MessageKind {
    Thanks,
    Contempt,
    ShareCard(u16),
    RequestCard(u16),
    RequestVent { pos: Position, dir: Direction },
    RequestSeal { pos: Position, dir: Direction },
    RequestUnblock { pos: Position },
    Accuse { suspect_uid: u64, sector_uid: u16 },
    Ultimatum { pos: Position },
}