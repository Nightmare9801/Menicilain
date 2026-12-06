use crate::Comms::uid_to_callsign;
use crate::Direction::Direction;
use crate::Position::Position;
use crate::profile::OPERATOR_UID;

#[derive(Clone, Debug, PartialEq)]
pub enum LogAction {
    OpenDoor(Direction),
    CloseDoor(Direction),
    DoorAutoClose(Direction),
    EnableShrieker,
    DisableShrieker,
    ToggleBlockade,
    ShriekerMove {
        from: Position,
        to: Position,
    },
    ResonanceShard {
        epicentre: Position,
        sectors_hit: usize,
        damage_per_sector: f64,
    },
    ShriekerReboot {
        pos: Position,
    },
    GlueRepair {
        pos: Position,
        glue_spent: u32,
        hp_restored: f64,
    },
    ExteriorErosion {
        pos: Position,
        anomaly_count: usize,
        damage: f64,
    },
    AiSubsumed {
        victim_uid: u64,
        absorber_uid: u64,
    },
}

impl LogAction {
    pub fn short_tag(&self) -> &'static str {
        match self {
            LogAction::OpenDoor(_) | LogAction::CloseDoor(_) => "DOOR",
            LogAction::DoorAutoClose(_) => "AUTOLOCK",
            LogAction::ToggleBlockade => "POWER",
            LogAction::EnableShrieker | LogAction::DisableShrieker => "SHRIEKER",
            LogAction::ShriekerMove { .. } => "DRIFT",
            LogAction::ResonanceShard { .. } => "SHARD",
            LogAction::ShriekerReboot { .. } => "REBOOT",
            LogAction::GlueRepair { .. } => "REPAIR",
            LogAction::ExteriorErosion { .. } => "EROSION",
            LogAction::AiSubsumed { .. } => "SUBSUMED",
        }
    }

    pub fn describe_causal(&self, actor_uid: u64, sector_uid: u16, pos: Position) -> String {
        let actor = if actor_uid == OPERATOR_UID {
            "OPERATOR".to_string()
        } else if actor_uid == 0 {
            "FACILITY_BUS".to_string()
        } else {
            uid_to_callsign(actor_uid)
        };

        match self {
            LogAction::OpenDoor(dir) => format!(
                "{} unsealed {:?} door at ({},{}) [Sec {}] — auto-locks in 5 ticks.",
                actor, dir, pos.x, pos.y, sector_uid
            ),
            LogAction::CloseDoor(dir) => format!(
                "{} sealed {:?} door at ({},{}) [Sec {}].",
                actor, dir, pos.x, pos.y, sector_uid
            ),
            LogAction::DoorAutoClose(dir) => format!(
                "{:?} door at ({},{}) [Sec {}] auto-locked after 5 ticks.",
                dir, pos.x, pos.y, sector_uid
            ),
            LogAction::ToggleBlockade => format!(
                "{} toggled power blockade at ({},{}) [Sec {}] — downstream power inverted.",
                actor, pos.x, pos.y, sector_uid
            ),
            LogAction::EnableShrieker => format!(
                "{} activated Shrieker at ({},{}) — draining 10 elec/tick & resetting silence!",
                actor, pos.x, pos.y
            ),
            LogAction::DisableShrieker => format!(
                "{} silenced Shrieker at ({},{}) — reboots in 550 ticks.",
                actor, pos.x, pos.y
            ),
            LogAction::ShriekerMove { from, to } => format!(
                "Shrieker drifted from ({},{}) -> ({},{}).",
                from.x, from.y, to.x, to.y
            ),
            LogAction::ResonanceShard {
                epicentre,
                sectors_hit,
                damage_per_sector,
            } => format!(
                "RESONANCE SHARD fired at ({},{}) -> damaged {} nearby sectors (-{:.1} HP each)!",
                epicentre.x, epicentre.y, sectors_hit, damage_per_sector
            ),
            LogAction::ShriekerReboot { pos } => format!(
                "Dormant Shrieker at ({},{}) completed 550-tick reboot and is ACTIVE again!",
                pos.x, pos.y
            ),
            LogAction::GlueRepair {
                pos,
                glue_spent,
                hp_restored,
            } => format!(
                "{} spent {} Glue at ({},{}) -> restored +{:.1} structural integrity.",
                actor, glue_spent, pos.x, pos.y, hp_restored
            ),
            LogAction::ExteriorErosion {
                pos,
                anomaly_count,
                damage,
            } => format!(
                "{} edge anomalies eroded exterior hull at ({},{}) (-{:.1} HP).",
                anomaly_count, pos.x, pos.y, damage
            ),
            LogAction::AiSubsumed {
                victim_uid,
                absorber_uid,
            } => {
                let victim = uid_to_callsign(*victim_uid);
                let absorber = if *absorber_uid == OPERATOR_UID {
                    "OPERATOR (Main Terminal)".to_string()
                } else {
                    uid_to_callsign(*absorber_uid)
                };
                format!(
                    "SUBSUMPTION // {} absorbed all original clearance of {} — remaining cards & Glue transferred.",
                    absorber, victim
                )
            }
        }
    }
}