use crate::Direction::Direction;
use crate::Position::Position;
use crate::Type::Type;
use crate::profile::{DOOR_AUTO_CLOSE_TICKS, HEIGHT, WIDTH};

pub struct Sector {
    pub uid: u16,
    pub pos: Position,
    pub kind: Type,
    pub doors: [bool; 4],
    pub door_open_timers: [u8; 4],
    pub door_structural_integrity: [f64; 4],
    pub shriekers: bool,
    pub noise_value: f64,
    pub is_electricity_supplied: bool,
    pub electricity_supplier: Position,
    pub blocked: bool,
    pub access_level: u16,
}

impl Sector {
    pub fn new(x: u16, y: u16, _type: Type, access_level: u16) -> Self {
        let uid = (x << 6) | y;
        Self {
            uid,
            pos: Position { x, y },
            kind: _type,
            doors: [false; 4],
            door_open_timers: [0; 4],
            door_structural_integrity: [100.0; 4],
            shriekers: false,
            noise_value: 0.0,
            is_electricity_supplied: false,
            electricity_supplier: Position { x: 0, y: 0 },
            blocked: false,
            access_level,
        }
    }

    pub fn set_door_open(&mut self, dir: Direction, open: bool) {
        let idx = dir.index();
        self.doors[idx] = open;
        self.door_open_timers[idx] = if open { DOOR_AUTO_CLOSE_TICKS } else { 0 };
    }

    pub fn take_structural_damage(&mut self, dir: Direction, damage: f64) {
        let idx = dir.index();
        self.door_structural_integrity[idx] =
            (self.door_structural_integrity[idx] - damage).clamp(0.0, 100.0);
        if self.door_structural_integrity[idx] == 0.0 {
            self.doors[idx] = true;
            self.door_open_timers[idx] = 0;
        }
    }

    pub fn repair_with_glue(&mut self, total_hp: f64) -> f64 {
        let before = self.get_total_integrity();
        let mut remaining = total_hp;
        while remaining > 0.01 {
            let mut lowest_idx = None;
            let mut lowest_val = 100.0;
            for i in 0..4 {
                if self.door_structural_integrity[i] < lowest_val {
                    lowest_val = self.door_structural_integrity[i];
                    lowest_idx = Some(i);
                }
            }
            let Some(idx) = lowest_idx else { break };
            let add = remaining.min(100.0 - self.door_structural_integrity[idx]).min(10.0);
            self.door_structural_integrity[idx] += add;
            if self.door_structural_integrity[idx] > 0.0 && self.door_open_timers[idx] == 0 {
                self.doors[idx] = false;
            }
            remaining -= add;
        }
        self.get_total_integrity() - before
    }

    pub fn is_functional(&self) -> bool {
        self.get_total_integrity() != 0.0
    }

    pub fn get_total_integrity(&self) -> f64 {
        self.door_structural_integrity.iter().sum()
    }

    pub fn min_integrity(&self) -> f64 {
        self.door_structural_integrity
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min)
    }
}