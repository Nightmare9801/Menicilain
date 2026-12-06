// Log.rs
use crate::{LogAction::LogAction, Position::Position};

#[derive(Clone, Debug)]
pub struct Log {
    pub time: u64,
    pub actor_uid: u64,
    pub sector_uid: u16,
    pub pos: Position,
    pub action: LogAction,
    pub log: String,
}