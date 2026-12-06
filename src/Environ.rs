use crate::AI::AI;
use crate::Accessor::{Accessor, get_pos_from_access_card};
use crate::BlockadeMessage::BlockadeMessage;
use crate::Comms::uid_to_callsign;
use crate::Direction::Direction;
use crate::DoorMessage::DoorMessage;
use crate::Floor::Floor;
use crate::GameOutcome::GameOutcome;
use crate::Inbox::Inbox;
use crate::Log::Log;
use crate::LogAction::LogAction;
use crate::Logger::Logger;
use crate::Player::Player;
use crate::Position::{Position, get_neighbours, get_neighbours_without_diagonals, is_valid};
use crate::ShriekerMessage::ShriekerMessage;
use crate::Shriekers::Shriekers;
use crate::Trust::Trust;
use crate::Type::Type;
use crate::profile::{
    COOLDOWN_TICKS, ELEC_COST_MULTIPLIER, GENERATOR_OUTPUT_PER_TICK, GLUE_HP_PER_UNIT, HEIGHT,
    MAIN_ROOM_X, MAIN_ROOM_Y, MIN_ONLINE_GENS, MIN_POWER, OPERATOR_UID, POWER_COST,
    SHRIEKER_REBOOT_TICKS, SHRIEKER_SHARD_DAMAGE, SHRIEKER_SHARD_INTERVAL,
    SHRIEKER_UPKEEP_PER_TICK, WIDTH,
};

pub struct Environ {
    pub electricity_supply: f64,
    pub shriekers: Vec<Shriekers>,
    pub ai: Vec<AI>,
    pub player: Player,
    pub floor: Floor,
    pub logger: Logger,
    pub time: u64,
    pub(crate) quiet_shrieker_streak: u64,
    pub last_cyber_storm_tick: Option<u64>,
    pub pending_storm_alerts: Vec<String>,
}

impl Environ {
    pub fn new() -> Self {
        let mut shriekers: Vec<Shriekers> = Vec::new();

        let c = 6 + (fastrand::f64() * 10f64) as u16;

        for _i in 0..c {
            let mut x = (fastrand::f64() * 16f64) as u16;
            let mut y = (fastrand::f64() * 16f64) as u16;

            loop {
                let mut flag = true;

                for shrieker in &shriekers {
                    if shrieker.pos.x == x && shrieker.pos.y == y {
                        flag = false;
                        x = (fastrand::f64() * 16f64) as u16;
                        y = (fastrand::f64() * 16f64) as u16;
                        break;
                    }
                }

                if flag {
                    break;
                }
            }

            let noise = 150 + (fastrand::f64() * 850f64) as u64;

            shriekers.push(Shriekers {
                uid: (x << 4) | y,
                active: true,
                turn_until_resonant_discordo: 20 + (fastrand::f64() * 45.0) as u64,
                turn_until_move: 10 + (fastrand::f64() * 11.0) as u64,
                close_turn: -1,
                noise_value: noise,
                pos: Position { x, y },
            });
        }

        let mut floor = Floor {
            sectors: Vec::new(),
            access_levels: Vec::new(),
            anomalies: Vec::new(),
            generator_num: 0,
        };

        floor.init(&shriekers);

        let mut player = Player::new(Accessor::new([0, 0, 0, 0]));
        let mut ai: Vec<AI> = Vec::new();

        let total_cards = HEIGHT * WIDTH;
        let mut k = 0;
        while k + 3 < total_cards {
            let access_cards: [u16; 4] = [k, k + 1, k + 2, k + 3];
            k += 4;

            if access_cards.iter().any(|uid| {
                get_pos_from_access_card(uid)
                    == (Position {
                        x: MAIN_ROOM_X,
                        y: MAIN_ROOM_Y,
                    })
            }) {
                player = Player::new(Accessor::new(access_cards));
                player.uid = OPERATOR_UID;
                player.accessor.uid = OPERATOR_UID;
                continue;
            }

            ai.push(AI::new(Accessor::new(access_cards)));
        }

        let ai_count = ai.len();
        for i in 0..ai_count {
            let op_roll = fastrand::f64();
            if op_roll < 0.25 {
                let init_trust = (fastrand::f64() * 60.0) - 30.0;
                ai[i].trust_factor.insert(
                    OPERATOR_UID,
                    Trust::new(OPERATOR_UID, init_trust),
                );
            }

            for j in (i + 1)..ai_count {
                let uid_i = ai[i].uid;
                let uid_j = ai[j].uid;
                let roll = fastrand::f64();
                if roll < 0.14 {
                    ai[i].trust_factor.insert(uid_j, Trust::new(uid_j, -35.0));
                    ai[j].trust_factor.insert(uid_i, Trust::new(uid_i, -35.0));
                } else if roll < 0.28 {
                    ai[i].trust_factor.insert(uid_j, Trust::new(uid_j, 30.0));
                    ai[j].trust_factor.insert(uid_i, Trust::new(uid_i, 30.0));
                }
            }
        }

        Self {
            electricity_supply: 100.0,
            shriekers,
            ai,
            player,
            floor,
            logger: Logger {
                log_history: Vec::new(),
            },
            time: 0,
            quiet_shrieker_streak: 0,
            last_cyber_storm_tick: None,
            pending_storm_alerts: Vec::new(),
        }
    }

    pub fn execute_player_command(&mut self, command: String, inbox: &mut Inbox) {
        let t = self.time;
        let mut player = std::mem::replace(&mut self.player, Player::dummy());
        player.terminal.parseCommand(
            command,
            self,
            inbox,
            &player.accessor,
            &mut player.glue,
            t,
        );
        self.player = player;
    }

    pub fn step_round(&mut self, inbox: &mut Inbox) -> GameOutcome {
        self.time += 1;
        let t = self.time;

        // 1. Auto-close doors open for 5 rounds
        for (sector_uid, pos, dir) in self.floor.tick_doors() {
            self.logger.load_log(Log {
                time: t,
                actor_uid: 0,
                sector_uid,
                pos,
                action: LogAction::DoorAutoClose(dir),
                log: format!(
                    "Door {:?} at sector {} auto-closed after 5 rounds.",
                    dir, sector_uid
                ),
            });
        }

        // 2. Anomaly movement + 0.5x exterior wall erosion
        for (sector_uid, pos, anomaly_count, damage) in self.floor.run_anomaly_tick() {
            self.logger.load_log(Log {
                time: t,
                actor_uid: 0,
                sector_uid,
                pos: pos.clone(),
                action: LogAction::ExteriorErosion {
                    pos,
                    anomaly_count,
                    damage,
                },
                log: format!(
                    "{} edge anomalies eroded outer hull at sector {} (-{:.1} HP).",
                    anomaly_count, sector_uid, damage
                ),
            });
        }

        // 3. Active Shrieker upkeep, movement, 60-tick Resonance Shards, & 550-tick reboots
        self.tick_shriekers();

        // 4. Accrue Glue resource proportional to controlled sectors
        self.accrue_glue();

        // 5. AI turns & subsumption checks
        self.total_tick_ai(inbox);

        // 6. 6% chance per simulation tick for a spontaneous EM Cyber Storm
        if fastrand::f64() < 0.06 {
            let affected = self.trigger_cyber_storm("AMBIENT EM SURGE");
            self.pending_storm_alerts.push(format!(
                "CYBER STORM [T={}] // AMBIENT EM SURGE — NEURAL WEIGHTS & TRUST DRIFTED ACROSS {} AI UNITS",
                self.time, affected
            ));
        }

        // 7. Recharge electricity from online generators BEFORE evaluating blackout
        let active_gens = self.count_online_generators() as f64;
        self.electricity_supply = (self.electricity_supply + active_gens * GENERATOR_OUTPUT_PER_TICK)
            .clamp(0.0, 100.0);

        let outcome = self.evaluate_objectives();
        if outcome != GameOutcome::Ongoing {
            return outcome;
        }

        // 8. Cap retained log & wiretap history to prevent unbounded RAM growth
        if self.logger.log_history.len() > 600 {
            let excess = self.logger.log_history.len() - 600;
            self.logger.log_history.drain(0..excess);
        }
        if inbox.wiretap_history.len() > 600 {
            let excess = inbox.wiretap_history.len() - 600;
            inbox.wiretap_history.drain(0..excess);
        }

        GameOutcome::Ongoing
    }

    fn accrue_glue(&mut self) {
        let player_sectors = self.player.accessor.access_cards.len() as u32;
        self.player.glue = self
            .player
            .glue
            .saturating_add((player_sectors / 2).max(1))
            .min(200);

        for ai in &mut self.ai {
            if ai.alive {
                let sec_count = ai.accessor.access_cards.len() as u32;
                ai.glue = ai.glue.saturating_add((sec_count / 2).max(1)).min(150);
            }
        }
    }

    fn tick_shriekers(&mut self) {
        let t = self.time;
        let dirs = [
            Direction::WEST,
            Direction::NORTH,
            Direction::EAST,
            Direction::SOUTH,
        ];

        let mut occupied: Vec<Position> = self.shriekers.iter().map(|s| s.pos.clone()).collect();

        for idx in 0..self.shriekers.len() {
            if self.shriekers[idx].active {
                // Only active shriekers consume upkeep electricity
                self.electricity_supply =
                    (self.electricity_supply - SHRIEKER_UPKEEP_PER_TICK).clamp(0.0, 100.0);

                // Periodic movement every 10..=20 rounds
                if self.shriekers[idx].turn_until_move > 1 {
                    self.shriekers[idx].turn_until_move -= 1;
                } else {
                    self.shriekers[idx].turn_until_move = 10 + (fastrand::f64() * 11.0) as u64;
                    let old_pos = self.shriekers[idx].pos.clone();
                    let mut candidates = get_neighbours_without_diagonals(&old_pos);
                    fastrand::shuffle(&mut candidates);

                    if let Some(new_pos) = candidates
                        .into_iter()
                        .find(|cand| !occupied.contains(cand))
                    {
                        self.floor.update_shrieker_removal(&mut self.shriekers[idx]);
                        self.shriekers[idx].pos = new_pos.clone();
                        self.floor.update_shrieker_add(&mut self.shriekers[idx]);
                        occupied[idx] = new_pos.clone();

                        let sec_uid =
                            self.floor.sectors[new_pos.y as usize][new_pos.x as usize].uid;
                        self.logger.load_log(Log {
                            time: t,
                            actor_uid: 0,
                            sector_uid: sec_uid,
                            pos: new_pos.clone(),
                            action: LogAction::ShriekerMove {
                                from: old_pos.clone(),
                                to: new_pos.clone(),
                            },
                            log: format!(
                                "Shrieker {} moved from ({},{}) to ({},{}).",
                                self.shriekers[idx].uid, old_pos.x, old_pos.y, new_pos.x, new_pos.y
                            ),
                        });
                    }
                }

                // Resonance Shard every 60 rounds damaging all nearby walls
                if self.shriekers[idx].turn_until_resonant_discordo > 1 {
                    self.shriekers[idx].turn_until_resonant_discordo -= 1;
                } else {
                    self.shriekers[idx].turn_until_resonant_discordo = SHRIEKER_SHARD_INTERVAL;
                    let epicentre = self.shriekers[idx].pos.clone();
                    let mut affected = get_neighbours(&epicentre);
                    affected.push(epicentre.clone());
                    let sectors_hit = affected.len();

                    for p in &affected {
                        let sec = &mut self.floor.sectors[p.y as usize][p.x as usize];
                        for dir in dirs {
                            sec.take_structural_damage(dir, SHRIEKER_SHARD_DAMAGE);
                        }
                    }

                    let sec_uid =
                        self.floor.sectors[epicentre.y as usize][epicentre.x as usize].uid;
                    self.logger.load_log(Log {
                        time: t,
                        actor_uid: 0,
                        sector_uid: sec_uid,
                        pos: epicentre.clone(),
                        action: LogAction::ResonanceShard {
                            epicentre: epicentre.clone(),
                            sectors_hit,
                            damage_per_sector: SHRIEKER_SHARD_DAMAGE,
                        },
                        log: format!(
                            "Shrieker {} emitted Resonance Shard at ({},{}) damaging {} sectors.",
                            self.shriekers[idx].uid, epicentre.x, epicentre.y, sectors_hit
                        ),
                    });
                }
            } else if self.shriekers[idx].close_turn > 0 {
                // Deactivated shriekers draw 0 electricity; count down 550-tick reboot
                self.shriekers[idx].close_turn -= 1;
                if self.shriekers[idx].close_turn == 0 {
                    self.shriekers[idx].close_turn = -1;
                    self.shriekers[idx].active = true;
                    self.shriekers[idx].turn_until_resonant_discordo = SHRIEKER_SHARD_INTERVAL;
                    self.floor.update_shrieker_add(&mut self.shriekers[idx]);

                    let pos = self.shriekers[idx].pos.clone();
                    let sec_uid = self.floor.sectors[pos.y as usize][pos.x as usize].uid;
                    self.logger.load_log(Log {
                        time: t,
                        actor_uid: 0,
                        sector_uid: sec_uid,
                        pos: pos.clone(),
                        action: LogAction::ShriekerReboot { pos: pos.clone() },
                        log: format!(
                            "Shrieker {} at ({},{}) rebooted after 550 rounds.",
                            self.shriekers[idx].uid, pos.x, pos.y
                        ),
                    });
                }
            }
        }
    }

    pub fn repair_sector_with_glue(
        &mut self,
        pos: Position,
        accessor: &Accessor,
        glue_available: &mut u32,
        requested_glue: u32,
        time: u64,
    ) -> Result<String, String> {
        if !is_valid(&pos) {
            return Err("Invalid sector coordinates.".to_string());
        }
        let req_level = self.floor.sectors[pos.y as usize][pos.x as usize].access_level;
        if !accessor.has_access(&req_level) {
            return Err("Access denied: you do not control this sector.".to_string());
        }
        if *glue_available == 0 || requested_glue == 0 {
            return Err("Insufficient Glue reserve.".to_string());
        }

        let sec = &mut self.floor.sectors[pos.y as usize][pos.x as usize];
        if sec.get_total_integrity() >= 399.9 {
            return Err("Sector walls are already at full structural integrity.".to_string());
        }

        let spend = requested_glue.min(*glue_available);
        let hp_restored = sec.repair_with_glue((spend as f64) * GLUE_HP_PER_UNIT);
        if hp_restored <= 0.01 {
            return Err("No repairable wall segments found.".to_string());
        }

        *glue_available -= spend;
        let sector_uid = sec.uid;
        let new_tot = sec.get_total_integrity();

        self.logger.load_log(Log {
            time,
            actor_uid: accessor.uid,
            sector_uid,
            pos: pos.clone(),
            action: LogAction::GlueRepair {
                pos: pos.clone(),
                glue_spent: spend,
                hp_restored,
            },
            log: format!(
                "{} spent {} Glue repairing sector {} (+{:.1} HP).",
                accessor.uid, spend, sector_uid, hp_restored
            ),
        });

        Ok(format!(
            "Spent {} Glue at ({},{}) -> restored +{:.1} HP (Total: {:.1}/400.0).",
            spend, pos.x, pos.y, hp_restored, new_tot
        ))
    }

    pub fn count_online_generators(&self) -> usize {
        let mut count = 0;
        for row in &self.floor.sectors {
            for sec in row {
                if sec.kind == Type::GENERATOR && !sec.blocked {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn trigger_cyber_storm(&mut self, cause: &str) -> usize {
        let mut mutated_count = 0;
        self.last_cyber_storm_tick = Some(self.time);

        for ai in &mut self.ai {
            if !ai.alive {
                continue;
            }
            if fastrand::f64() < 0.45 {
                mutated_count += 1;
                ai.aggression = (ai.aggression + (fastrand::f64() * 2.4 - 1.2)).clamp(0.0, 5.0);
                ai.fear = (ai.fear + (fastrand::f64() * 2.4 - 1.2)).clamp(0.0, 5.0);
                ai.loyalty = (ai.loyalty + (fastrand::f64() * 2.4 - 1.2)).clamp(0.0, 5.0);
                ai.curiosity = (ai.curiosity + (fastrand::f64() * 0.6 - 0.3)).clamp(0.0, 1.0);

                for trust_entry in ai.trust_factor.values_mut() {
                    let shift = fastrand::f64() * 36.0 - 18.0;
                    trust_entry.adjust(shift);
                }

                ai.notes = format!(
                    "NEURAL DRIFT [T={} | {}] // AGG:{:.1} FEAR:{:.1} LOY:{:.1}",
                    self.time, cause, ai.aggression, ai.fear, ai.loyalty
                );
            }
        }

        self.electricity_supply = (self.electricity_supply - 2.5).clamp(0.0, 100.0);
        mutated_count
    }

    pub fn try_manual_cyber_storm(&mut self) -> Result<usize, String> {
        if self.electricity_supply < MIN_POWER {
            return Err(format!(
                "Capacitor charge insufficient ({:.1}% < {:.1}% required).",
                self.electricity_supply, MIN_POWER
            ));
        }

        let online_gens = self.count_online_generators();
        if online_gens < MIN_ONLINE_GENS {
            return Err(format!(
                "Insufficient online generators ({} online; at least {} required to stabilize discharge).",
                online_gens, MIN_ONLINE_GENS
            ));
        }

        if let Some(last_tick) = self.last_cyber_storm_tick {
            let elapsed = self.time.saturating_sub(last_tick);
            if elapsed < COOLDOWN_TICKS {
                return Err(format!(
                    "Sub-level coils recharging ({} / {} ticks elapsed since last storm).",
                    elapsed, COOLDOWN_TICKS
                ));
            }
        }

        self.electricity_supply = (self.electricity_supply - (POWER_COST - 2.5)).clamp(0.0, 100.0);
        let affected = self.trigger_cyber_storm("MANUAL OVERLOAD");
        self.pending_storm_alerts.push(format!(
            "CYBER STORM [T={}] // MANUAL CAPACITOR OVERLOAD — NEURAL WEIGHTS DRIFTED ACROSS {} AI UNITS",
            self.time, affected
        ));
        Ok(affected)
    }

    pub fn run_tick(&mut self) -> GameOutcome {
        let mut inbox = Inbox::new();
        for _ in 0..7000 {
            let outcome = self.step_round(&mut inbox);
            if outcome != GameOutcome::Ongoing {
                return outcome;
            }
            let t = self.time;
            let mut player = std::mem::replace(&mut self.player, Player::dummy());
            player.play_tick(self, &mut inbox, t);
            self.player = player;
        }

        GameOutcome::VictorySurvived7000
    }

    pub fn total_tick_ai(&mut self, inbox: &mut Inbox) {
        let t = self.time;

        let mut order: Vec<usize> = (0..self.ai.len()).collect();
        fastrand::shuffle(&mut order);

        for idx in order {
            if !self.ai[idx].alive {
                continue;
            }

            let mut current_ai = std::mem::replace(&mut self.ai[idx], AI::dummy());
            current_ai.run_tick(self, inbox, t);
            self.ai[idx] = current_ai;
        }

        let living_accessors: Vec<(u64, Accessor)> = self
            .ai
            .iter()
            .filter(|a| a.alive)
            .map(|a| (a.uid, a.accessor.clone()))
            .collect();

        // (victim_uid, absorber_uid, inherited_cards, inherited_glue, was_subsumed)
        let mut transfers: Vec<(u64, u64, Vec<u16>, u32, bool)> = Vec::new();

        for ai in &mut self.ai {
            if !ai.alive {
                continue;
            }

            let still_alive = ai.accessor.access_cards.iter().any(|card| {
                let pos = get_pos_from_access_card(card);
                self.floor.sectors[pos.y as usize][pos.x as usize].is_functional()
            });

            if !still_alive {
                ai.alive = false;
                ai.notes = "Eliminated — clearance transferred to Main Terminal.".to_string();
                transfers.push((
                    ai.uid,
                    OPERATOR_UID,
                    ai.accessor.access_cards.clone(),
                    ai.glue,
                    false,
                ));
                ai.glue = 0;
                continue;
            }

            if ai.accessor.is_subsumed_by(&self.player.accessor) {
                ai.alive = false;
                ai.notes = "Subsumed by Main Terminal (Operator).".to_string();
                transfers.push((
                    ai.uid,
                    OPERATOR_UID,
                    ai.accessor.access_cards.clone(),
                    ai.glue,
                    true,
                ));
                ai.glue = 0;
            } else if let Some((absorber_uid, _)) = living_accessors.iter().find(
                |(other_uid, other_acc)| {
                    *other_uid != ai.uid && ai.accessor.is_subsumed_by(other_acc)
                },
            ) {
                ai.alive = false;
                ai.notes = format!(
                    "Subsumed by {} (UID {}).",
                    uid_to_callsign(*absorber_uid),
                    absorber_uid
                );
                transfers.push((
                    ai.uid,
                    *absorber_uid,
                    ai.accessor.access_cards.clone(),
                    ai.glue,
                    true,
                ));
                ai.glue = 0;
            }
        }

        for (victim_uid, absorber_uid, cards, glue, was_subsumed) in transfers {
            let first_pos = cards
                .first()
                .map(get_pos_from_access_card)
                .unwrap_or(Position {
                    x: MAIN_ROOM_X,
                    y: MAIN_ROOM_Y,
                });
            let sector_uid = self.floor.sectors[first_pos.y as usize][first_pos.x as usize].uid;

            if absorber_uid == OPERATOR_UID {
                for card in cards {
                    self.player.accessor.add_access_cards(card);
                }
                self.player.glue = self.player.glue.saturating_add(glue).min(200);
            } else if let Some(absorber) = self
                .ai
                .iter_mut()
                .find(|a| a.uid == absorber_uid && a.alive)
            {
                for card in cards {
                    absorber.accessor.add_access_cards(card);
                }
                absorber.glue = absorber.glue.saturating_add(glue).min(150);
            }

            if was_subsumed {
                self.logger.load_log(Log {
                    time: t,
                    actor_uid: absorber_uid,
                    sector_uid,
                    pos: first_pos,
                    action: LogAction::AiSubsumed {
                        victim_uid,
                        absorber_uid,
                    },
                    log: format!(
                        "{} subsumed AI {} and absorbed its clearance and Glue.",
                        absorber_uid, victim_uid
                    ),
                });
            }
        }
    }

    pub fn evaluate_objectives(&mut self) -> GameOutcome {
        if self.electricity_supply <= 0.0 {
            return GameOutcome::DefeatBlackout;
        }

        let main_room = &self.floor.sectors[MAIN_ROOM_Y as usize][MAIN_ROOM_X as usize];
        if !main_room.is_functional() {
            return GameOutcome::DefeatMainRoomDestroyed;
        }

        let living_ais = self.ai.iter().filter(|ai| ai.alive).count();
        if living_ais == 0 {
            return GameOutcome::VictoryLastStanding;
        }

        if self.shriekers.iter().all(|s| !s.active) {
            self.quiet_shrieker_streak += 1;
            if self.quiet_shrieker_streak >= 500 {
                return GameOutcome::VictorySilentFacility;
            }
        } else {
            self.quiet_shrieker_streak = 0;
        }

        if self.time >= 7000 {
            return GameOutcome::VictorySurvived7000;
        }

        GameOutcome::Ongoing
    }

    pub fn disable_shrieker_core(&mut self, pos: &Position, access_level: u16) -> ShriekerMessage {
        if !is_valid(pos) {
            return ShriekerMessage {
                success: false,
                notes: "Invalid Position".to_string(),
            };
        }

        if access_level != self.floor.sectors[pos.y as usize][pos.x as usize].access_level {
            return ShriekerMessage {
                success: false,
                notes: "Invalid access level".to_string(),
            };
        }

        let mut success = false;
        let mut message = "Access or function denied";

        if self
            .floor
            .is_blocked_child(&self.floor.sectors[pos.y as usize][pos.x as usize])
        {
            success = false;
            message = "Power Outage.";
        } else {
            for shrieker in &mut self.shriekers {
                if &shrieker.pos == pos {
                    success = true;
                    if shrieker.active {
                        message = "Shrieker silenced (0 elec drain; reboots in 550 rounds)";
                        self.floor.update_shrieker_removal(shrieker);
                        shrieker.active = false;
                        shrieker.close_turn = SHRIEKER_REBOOT_TICKS;
                    } else {
                        message = "Shrieker was already deactivated";
                    }
                    break;
                }
            }

            if !success {
                message = "Shrieker not found at the given position.";
            }
        }

        ShriekerMessage {
            success,
            notes: message.to_string(),
        }
    }

    pub fn enable_shrieker_core(&mut self, pos: &Position, access_level: u16) -> ShriekerMessage {
        if !is_valid(pos) {
            return ShriekerMessage {
                success: false,
                notes: "Invalid Position".to_string(),
            };
        }

        if access_level != self.floor.sectors[pos.y as usize][pos.x as usize].access_level {
            return ShriekerMessage {
                success: false,
                notes: "Invalid access level".to_string(),
            };
        }

        let mut success = false;
        let mut message = "Access or function denied";

        if self
            .floor
            .is_blocked_child(&self.floor.sectors[pos.y as usize][pos.x as usize])
        {
            success = false;
            message = "Power Outage.";
        } else {
            for shrieker in &mut self.shriekers {
                if &shrieker.pos == pos {
                    success = true;
                    if !shrieker.active {
                        message = "Shrieker has been activated";
                        self.floor.update_shrieker_add(shrieker);
                        shrieker.active = true;
                        shrieker.close_turn = -1;
                        shrieker.turn_until_resonant_discordo = SHRIEKER_SHARD_INTERVAL;
                    } else {
                        message = "Shrieker was already activated";
                    }
                    break;
                }
            }
            if !success {
                message = "Shrieker not found at the given position.";
            }
        }

        ShriekerMessage {
            success,
            notes: message.to_string(),
        }
    }

    pub fn get_required_access_levels(&self, pos: &Position, accessor: &Accessor) -> u16 {
        assert!(is_valid(pos));
        for &access_level in &accessor.access_cards {
            if access_level == self.floor.sectors[pos.y as usize][pos.x as usize].access_level {
                return access_level;
            }
        }

        accessor.access_cards.first().copied().unwrap_or(u16::MAX)
    }

    fn deduct_action_electricity(&mut self) {
        let cost = (0.35 + 0.65 * fastrand::f64()) * ELEC_COST_MULTIPLIER;
        self.electricity_supply = (self.electricity_supply - cost).clamp(0.0, 100.0);
    }

    pub fn open_doors(
        &mut self,
        pos: Position,
        dir: Direction,
        accessor: &Accessor,
        time: u64,
    ) -> DoorMessage {
        let z = self
            .floor
            .open_doors(&pos, dir, self.get_required_access_levels(&pos, accessor));

        if z.success {
            self.deduct_action_electricity();
            let sector_uid = self.floor.sectors[pos.y as usize][pos.x as usize].uid;

            self.logger.load_log(Log {
                time,
                actor_uid: accessor.uid,
                sector_uid,
                pos,
                action: LogAction::OpenDoor(dir),
                log: format!(
                    "{} opened door {:?} at sector {}",
                    accessor.uid, dir, sector_uid
                ),
            });
        }

        z
    }

    pub fn close_doors(
        &mut self,
        pos: Position,
        dir: Direction,
        accessor: &Accessor,
        time: u64,
    ) -> DoorMessage {
        let z = self
            .floor
            .close_doors(&pos, dir, self.get_required_access_levels(&pos, accessor));

        if z.success {
            self.deduct_action_electricity();
            let sector_uid = self.floor.sectors[pos.y as usize][pos.x as usize].uid;

            self.logger.load_log(Log {
                time,
                actor_uid: accessor.uid,
                sector_uid,
                pos,
                action: LogAction::CloseDoor(dir),
                log: format!(
                    "{} closed door {:?} at sector {}",
                    accessor.uid, dir, sector_uid
                ),
            });
        }

        z
    }

    pub fn enable_shrieker(
        &mut self,
        pos: Position,
        accessor: &Accessor,
        time: u64,
    ) -> ShriekerMessage {
        let z = self.enable_shrieker_core(&pos, self.get_required_access_levels(&pos, accessor));

        if z.success {
            self.deduct_action_electricity();
            let sector_uid = self.floor.sectors[pos.y as usize][pos.x as usize].uid;

            self.logger.load_log(Log {
                time,
                actor_uid: accessor.uid,
                sector_uid,
                pos,
                action: LogAction::EnableShrieker,
                log: format!("{} enabled shrieker at sector {}", accessor.uid, sector_uid),
            });
        }

        z
    }

    pub fn disable_shrieker(
        &mut self,
        pos: Position,
        accessor: &Accessor,
        time: u64,
    ) -> ShriekerMessage {
        let z = self.disable_shrieker_core(&pos, self.get_required_access_levels(&pos, accessor));

        if z.success {
            self.deduct_action_electricity();
            let sector_uid = self.floor.sectors[pos.y as usize][pos.x as usize].uid;

            self.logger.load_log(Log {
                time,
                actor_uid: accessor.uid,
                sector_uid,
                pos,
                action: LogAction::DisableShrieker,
                log: format!("{} disabled shrieker at sector {}", accessor.uid, sector_uid),
            });
        }

        z
    }

    pub fn toggle_blockade(
        &mut self,
        pos: Position,
        accessor: &Accessor,
        time: u64,
    ) -> BlockadeMessage {
        let mut z = self
            .floor
            .toggle_blockade(&pos, self.get_required_access_levels(&pos, accessor));

        if z.success {
            self.deduct_action_electricity();
            let is_generator =
                self.floor.sectors[pos.y as usize][pos.x as usize].kind == Type::GENERATOR;
            let now_blocked = self.floor.sectors[pos.y as usize][pos.x as usize].blocked;
            let sector_uid = self.floor.sectors[pos.y as usize][pos.x as usize].uid;

            self.logger.load_log(Log {
                time,
                actor_uid: accessor.uid,
                sector_uid,
                pos: pos.clone(),
                action: LogAction::ToggleBlockade,
                log: format!(
                    "{} toggled blockade (blocked={}) at sector {}",
                    accessor.uid, now_blocked, sector_uid
                ),
            });

            if is_generator && now_blocked {
                let affected = self.trigger_cyber_storm("GENERATOR SHUTOFF");
                let alert = format!(
                    "CYBER STORM [T={}] // GENERATOR ({},{}) SHUT OFF — EM LOAD DUMP MUTATED {} AI UNITS",
                    time, pos.x, pos.y, affected
                );
                self.pending_storm_alerts.push(alert);
                z.notes = format!(
                    "Generator shut off — CYBER STORM triggered ({} AI units mutated).",
                    affected
                );
            }
        }

        z
    }

    pub fn facility_integrity(&self) -> (f64, f64) {
        let max_hp = (WIDTH as f64) * (HEIGHT as f64) * 400.0;
        let mut current_hp = 0.0;
        for row in &self.floor.sectors {
            for sec in row {
                current_hp += sec.get_total_integrity();
            }
        }
        (current_hp, max_hp)
    }

    pub fn describe_sector_owner(&self, pos: &Position) -> String {
        let card = crate::Accessor::get_access_card_from_pos(pos);
        if self.player.accessor.has_access(&card) {
            return "OPERATOR (Main Terminal)".to_string();
        }
        for ai in &self.ai {
            if ai.alive && ai.accessor.has_access(&card) {
                return format!(
                    "{} [{:?} | UID {}]",
                    uid_to_callsign(ai.uid),
                    crate::Comms::uid_to_archetype(ai.uid),
                    ai.uid
                );
            }
        }
        "UNCLAIMED".to_string()
    }

    pub fn ai_territory_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for ai in &self.ai {
            if !ai.alive {
                continue;
            }
            let coords: Vec<String> = ai
                .accessor
                .access_cards
                .iter()
                .map(|c| {
                    let p = get_pos_from_access_card(c);
                    format!("({},{})", p.x, p.y)
                })
                .collect();
            lines.push(format!(
                "{} [UID {} | {:?}] -> {} sectors: {} | Glue: {}",
                uid_to_callsign(ai.uid),
                ai.uid,
                crate::Comms::uid_to_archetype(ai.uid),
                coords.len(),
                coords.join(", "),
                ai.glue
            ));
        }
        lines
    }

    pub fn build_sitrep_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let active_shriekers: Vec<_> = self.shriekers.iter().filter(|s| s.active).collect();
        let dormant_shriekers: Vec<_> = self.shriekers.iter().filter(|s| !s.active).collect();

        let online_gens = self.count_online_generators();
        let gen_income = (online_gens as f64) * GENERATOR_OUTPUT_PER_TICK;
        let shrieker_drain = (active_shriekers.len() as f64) * SHRIEKER_UPKEEP_PER_TICK;
        let net_power = gen_income - shrieker_drain;
        let glue_income = ((self.player.accessor.access_cards.len() as u32) / 2).max(1);
        let (fac_hp, fac_max) = self.facility_integrity();
        let fac_pct = if fac_max > 0.0 {
            (fac_hp / fac_max) * 100.0
        } else {
            0.0
        };

        let blackout_eta = if net_power < -0.01 {
            let ticks_left = (self.electricity_supply / -net_power).ceil() as u64;
            format!("BLACKOUT IN ~{}t", ticks_left)
        } else {
            "POWER STABLE".to_string()
        };

        lines.push(format!(
            "=== TACTICAL BRIEF [TICK {:04}] | SILENCE: {}/500 | FACILITY HULL: {:.1}% | GLUE: {} (+{}/t) ===",
            self.time, self.quiet_shrieker_streak, fac_pct, self.player.glue, glue_income
        ));
        lines.push(format!(
            "POWER: {:.1}% ({:+.1}/t -> {}) | {} Online Gens (+{:.1}/t) vs {} Active Shriekers (-{:.1}/t)",
            self.electricity_supply,
            net_power,
            blackout_eta,
            online_gens,
            gen_income,
            active_shriekers.len(),
            shrieker_drain
        ));

        // 1. Urgent Shrieker Timers (sorted by soonest Shard blast or Reboot)
        let mut active_sorted = active_shriekers.clone();
        active_sorted.sort_by_key(|s| s.turn_until_resonant_discordo);
        for s in active_sorted {
            let owner = self.describe_sector_owner(&s.pos);
            let urgency = if s.turn_until_resonant_discordo <= 10 {
                "IMMINENT SHARD"
            } else {
                "ACTIVE"
            };
            lines.push(format!(
                "  [{}] Shrieker #{} at ({},{}) [Owner: {}] -> Shard in {}t | Drifts in {}t",
                urgency,
                s.uid,
                s.pos.x,
                s.pos.y,
                owner,
                s.turn_until_resonant_discordo,
                s.turn_until_move
            ));
        }

        let mut dormant_sorted = dormant_shriekers.clone();
        dormant_sorted.sort_by_key(|s| s.close_turn);
        for s in dormant_sorted {
            let rem = s.close_turn.max(0);
            if rem <= 120 {
                lines.push(format!(
                    "  [WAKING SOON] Silenced Shrieker #{} at ({},{}) -> Reboots in {}t",
                    s.uid, s.pos.x, s.pos.y, rem
                ));
            }
        }

        // 2. Weakest Sectors with Controller Info
        let mut weak_sectors: Vec<(u16, u16, f64)> = Vec::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let hp = self.floor.sectors[y as usize][x as usize].get_total_integrity();
                if hp > 0.0 && hp < 300.0 {
                    weak_sectors.push((x, y, hp));
                }
            }
        }
        weak_sectors.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        for (x, y, hp) in weak_sectors.into_iter().take(4) {
            let pos = Position { x, y };
            let tag = if hp < 140.0 { "CRITICAL" } else { "WORN" };
            lines.push(format!(
                "  [HULL {}] Sector ({},{}) at {:.1}/400.0 HP [Owner: {}]",
                tag,
                x,
                y,
                hp,
                self.describe_sector_owner(&pos)
            ));
        }

        // 3. Actionable Next-Move Recommendations
        if let Some(target_s) = self.shriekers.iter().find(|s| {
            s.active
                && self
                    .player
                    .accessor
                    .has_access(&crate::Accessor::get_access_card_from_pos(&s.pos))
        }) {
            lines.push(format!(
                "  >> RECOMMENDED: Run 'disable-shrieker {} {}' (you hold clearance) to cut -7.0 elec/t drain.",
                target_s.pos.x, target_s.pos.y
            ));
        } else if let Some(s) = self.shriekers.iter().find(|s| s.active) {
            let owner = self.describe_sector_owner(&s.pos);
            let card = crate::Accessor::get_access_card_from_pos(&s.pos);
            lines.push(format!(
                "  >> RECOMMENDED: Request clearance {} from {} to shut down Shrieker at ({},{}).",
                card, owner, s.pos.x, s.pos.y
            ));
        }

        lines
    }
}