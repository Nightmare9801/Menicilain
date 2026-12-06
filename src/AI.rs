use std::{
    collections::{HashMap, HashSet, VecDeque},
    ops::ControlFlow,
};

use crate::{
    AITask::AITask,
    Accessor::{Accessor, get_access_card_from_pos, get_pos_from_access_card},
    Comms::{AiArchetype, curated_dialogue, uid_to_archetype, uid_to_callsign},
    Direction::{Direction, opposite_direction},
    Environ::Environ,
    Inbox::Inbox,
    LogAction::LogAction,
    Message::Message,
    MessageKind::MessageKind,
    Position::{Position, neighbour_position},
    Trust::Trust,
    profile::{OPERATOR_UID, TRUST_SHARE_THRESHOLD},
};

pub struct AI {
    pub uid: u64,
    pub aggression: f64,
    pub fear: f64,
    pub trust_factor: HashMap<u64, Trust>,
    pub loyalty: f64,
    pub curiosity: f64,
    pub accessor: Accessor,
    pub glue: u32,
    pub notes: String,
    pub sabotaged_nodes: Vec<Position>,
    pub shared_cards: HashSet<(u64, u16)>,
    pub(crate) alive: bool,
}

impl AI {
    pub fn new(accessor: Accessor) -> Self {
        let arch = uid_to_archetype(accessor.uid);
        Self {
            uid: accessor.uid,
            aggression: fastrand::f64() * 5.0,
            fear: fastrand::f64() * 5.0,
            trust_factor: HashMap::new(),
            loyalty: fastrand::f64() * 5.0,
            curiosity: fastrand::f64(),
            accessor,
            glue: 12,
            notes: format!("Archetype: {:?} // Standing by.", arch),
            sabotaged_nodes: Vec::new(),
            shared_cards: HashSet::new(),
            alive: true,
        }
    }

    pub fn dummy() -> Self {
        Self {
            uid: 0,
            aggression: 0.0,
            fear: 0.0,
            trust_factor: HashMap::new(),
            loyalty: 0.0,
            curiosity: 0.0,
            accessor: Accessor::new([0, 0, 0, 0]),
            glue: 0,
            notes: String::new(),
            sabotaged_nodes: Vec::new(),
            shared_cards: HashSet::new(),
            alive: false,
        }
    }

    pub fn is_destroyed_structural_integrity(&self, environ: &Environ) -> bool {
        let mut total_integrity = 0.0;

        for access_card in &self.accessor.access_cards {
            let pos = get_pos_from_access_card(access_card);
            total_integrity +=
                environ.floor.sectors[pos.y as usize][pos.x as usize].get_total_integrity();
        }

        total_integrity == 0.0
    }

    pub fn run_tick(&mut self, environ: &mut Environ, inbox: &mut Inbox, time: u64) {
        if time != 0 {
            let logs = environ.logger.get_logs_at_time(time - 1);
            self.parse_logs(environ, inbox, time, logs);
        }

        let mut tasks: VecDeque<AITask> = VecDeque::new();
        self.parse_inbox(inbox, time, &mut tasks);
        self.plan_tasks(environ, inbox, time, &mut tasks);
        self.execute_tasks(environ, inbox, time, &mut tasks);
    }

    fn parse_inbox(&mut self, inbox: &mut Inbox, time: u64, tasks: &mut VecDeque<AITask>) {
        for message in inbox.get_message(self.uid) {
            let sender_trust = match self.trust_factor.get(&message.sender_uid) {
                Some(k) => k.trust,
                None => 0.0,
            };

            match message.kind {
                MessageKind::Thanks => {
                    adjust_trust(&mut self.trust_factor, message.sender_uid, 0.95 * self.loyalty);
                }
                MessageKind::Contempt => {
                    adjust_trust(
                        &mut self.trust_factor,
                        message.sender_uid,
                        -0.86 * self.aggression,
                    );
                }
                MessageKind::Accuse { suspect_uid, .. } => {
                    if sender_trust > 15.0 {
                        adjust_trust(&mut self.trust_factor, suspect_uid, -0.3 * self.curiosity);
                    }
                }
                MessageKind::ShareCard(card_id) => {
                    if !self.accessor.access_cards.contains(&card_id) {
                        self.accessor.add_access_cards(card_id);
                        adjust_trust(
                            &mut self.trust_factor,
                            message.sender_uid,
                            25.0 * self.loyalty,
                        );

                        if self.loyalty >= 1.66 {
                            let info = if self.loyalty < 3.34 {
                                "Thanks for sharing your card.".to_string()
                            } else {
                                "Thanks a lot for sharing your access.".to_string()
                            };
                            inbox.send_message(
                                message.sender_uid,
                                Message {
                                    sender_uid: self.uid,
                                    time,
                                    kind: MessageKind::Thanks,
                                    info,
                                },
                            );
                        }
                    }
                }
                MessageKind::RequestCard(card_id) => {
                    if !self.accessor.access_cards.contains(&card_id) {
                        continue;
                    }

                    if sender_trust >= TRUST_SHARE_THRESHOLD {
                        inbox.send_message(
                            message.sender_uid,
                            Message {
                                sender_uid: self.uid,
                                time,
                                kind: MessageKind::ShareCard(card_id),
                                info: "Here you go. Good luck holding your perimeter.".to_string(),
                            },
                        );
                    } else if sender_trust < 0.0 && self.aggression >= 0.12 {
                        inbox.send_message(
                            message.sender_uid,
                            Message {
                                sender_uid: self.uid,
                                time,
                                kind: MessageKind::Contempt,
                                info: "Seems like you think of yourself a king. Will love the show when the anomalies tear you.".to_string(),
                            },
                        );
                    }
                }
                MessageKind::RequestSeal { pos, dir } => {
                    let has_access = self
                        .accessor
                        .access_cards
                        .iter()
                        .any(|c| get_pos_from_access_card(c) == pos);

                    if has_access && sender_trust >= 35.0 {
                        tasks.push_front(AITask::SealDoor { pos, dir });
                    }
                }
                MessageKind::RequestVent { pos, dir } => {
                    let has_access = self
                        .accessor
                        .access_cards
                        .iter()
                        .any(|c| get_pos_from_access_card(c) == pos);

                    if has_access && sender_trust >= 25.0 {
                        tasks.push_front(AITask::VentAnomaly { pos, dir });
                    }
                }
                MessageKind::RequestUnblock { pos } => {
                    let has_access = self
                        .accessor
                        .access_cards
                        .iter()
                        .any(|c| get_pos_from_access_card(c) == pos);

                    if !has_access {
                        continue;
                    }

                    if sender_trust >= 50.0 {
                        tasks.push_front(AITask::RestoreOwnPower { blockade_pos: pos });
                    } else if sender_trust < 0.0 && self.aggression >= 0.12 {
                        inbox.send_message(
                            message.sender_uid,
                            Message {
                                sender_uid: self.uid,
                                time,
                                kind: MessageKind::Contempt,
                                info: "Nah, I am just waiting for you to die before I turn it back on.".to_string(),
                            },
                        );
                    }
                }
                MessageKind::Ultimatum { pos } => {
                    let threatened_card = get_access_card_from_pos(&pos);
                    if !self.accessor.access_cards.contains(&threatened_card) {
                        continue;
                    }

                    if self.fear >= 4.0 {
                        inbox.send_message(
                            message.sender_uid,
                            Message {
                                sender_uid: self.uid,
                                time,
                                kind: MessageKind::ShareCard(threatened_card),
                                info: "Take the clearance then. Colours of a tyrant.".to_string(),
                            },
                        );
                    } else {
                        inbox.send_message(
                            message.sender_uid,
                            Message {
                                sender_uid: self.uid,
                                time,
                                kind: MessageKind::Contempt,
                                info: "You can go to Hell for all I care.".to_string(),
                            },
                        );
                    }
                }
            }
        }
    }

    pub fn plan_tasks(
        &mut self,
        environ: &Environ,
        inbox: &mut Inbox,
        time: u64,
        tasks: &mut VecDeque<AITask>,
    ) {
        let arch = uid_to_archetype(self.uid);
        let dirs = [
            Direction::NORTH,
            Direction::SOUTH,
            Direction::EAST,
            Direction::WEST,
        ];

        let mut total_integrity = 0.0_f64;
        let max_possible_integrity = (self.accessor.access_cards.len() as f64) * 400.0;
        let mut weakest_sector: Option<(Position, f64)> = None;

        for &card in &self.accessor.access_cards {
            let pos = get_pos_from_access_card(&card);
            let sector = &environ.floor.sectors[pos.y as usize][pos.x as usize];
            let sec_hp = sector.get_total_integrity();
            total_integrity += sec_hp;

            if sec_hp > 0.0 && sec_hp < 395.0 {
                if weakest_sector.as_ref().map(|w| sec_hp < w.1).unwrap_or(true) {
                    weakest_sector = Some((pos, sec_hp));
                }
            }
        }

        // 0. Glue Triage: Caretakers repair below 320 HP; others repair critical breaches (< 210 HP)
        let repair_threshold = if arch == AiArchetype::Caretaker { 320.0 } else { 210.0 };
        if self.glue >= 4 {
            if let Some((weak_pos, weak_hp)) = weakest_sector {
                if weak_hp < repair_threshold {
                    let spend = self.glue.min(8);
                    tasks.push_front(AITask::RepairSector {
                        pos: weak_pos,
                        glue_spend: spend,
                    });
                }
            }
        }

        let total_integrity_pct = if max_possible_integrity > 0.0 {
            (total_integrity / max_possible_integrity) * 100.0
        } else {
            0.0
        };

        let fear_open_threshold = 5.0 * self.fear;

        for &card in &self.accessor.access_cards {
            let pos = get_pos_from_access_card(&card);
            let sector = &environ.floor.sectors[pos.y as usize][pos.x as usize];

            let mut min_intact_integrity = 100.0_f64;
            for d in 0..4 {
                let integrity = sector.door_structural_integrity[d];
                if integrity > 0.0 && integrity < min_intact_integrity {
                    min_intact_integrity = integrity;
                }
            }

            // A. Anomaly Inside -> Predict movement, open our door, and petition adjacent owners
            let anomaly_inside = environ.floor.anomalies.iter().any(|a| a.pos == pos);

            if anomaly_inside {
                let neighbours = crate::Position::get_neighbours_without_diagonals(&pos);
                let mut predicted_target = None;
                let mut highest_noise = f64::MIN;

                for neighbour in neighbours {
                    let noise =
                        environ.floor.sectors[neighbour.y as usize][neighbour.x as usize].noise_value;
                    if noise >= highest_noise {
                        highest_noise = noise;
                        predicted_target = Some(neighbour);
                    }
                }

                if let Some(target_pos) = predicted_target {
                    let move_dir = crate::Position::get_direction_adjacent(&pos, &target_pos);
                    if !sector.doors[move_dir.index()] {
                        tasks.push_front(AITask::VentAnomaly {
                            pos: pos.clone(),
                            dir: move_dir,
                        });
                    }

                    let opp_dir = opposite_direction(move_dir);
                    let target_card = get_access_card_from_pos(&target_pos);

                    if environ.player.accessor.has_access(&target_card) && fastrand::f64() < 0.35 {
                        inbox.send_message(
                            OPERATOR_UID,
                            Message {
                                sender_uid: self.uid,
                                time,
                                kind: MessageKind::RequestVent {
                                    pos: target_pos.clone(),
                                    dir: opp_dir,
                                },
                                info: format!(
                                    "Main Terminal: anomaly in ({},{}) is pressing into your sector ({},{})—open {:?} door to vent it!",
                                    pos.x, pos.y, target_pos.x, target_pos.y, opp_dir
                                ),
                            },
                        );
                    }

                    for (&other_uid, trust_obj) in &self.trust_factor {
                        if other_uid != OPERATOR_UID && trust_obj.trust >= 25.0 {
                            inbox.send_message(
                                other_uid,
                                Message {
                                    sender_uid: self.uid,
                                    time,
                                    kind: MessageKind::RequestVent {
                                        pos: target_pos.clone(),
                                        dir: opp_dir,
                                    },
                                    info: "Anomaly heading your way—open your side so it doesn't stall and wreck my walls.".to_string(),
                                },
                            );
                        }
                    }
                }
            }

            // B. Fear Threshold Auto-Open
            if min_intact_integrity <= fear_open_threshold {
                for dir in dirs {
                    if neighbour_position(&pos, dir).is_some()
                        && !sector.doors[dir.index()]
                        && sector.door_structural_integrity[dir.index()] > 0.0
                    {
                        tasks.push_front(AITask::VentAnomaly {
                            pos: pos.clone(),
                            dir,
                        });
                    }
                }
            }

            // C. Power Check
            let mut affects_living_rival = false;
            let mut affects_ally_or_self = false;

            for other_ai in &environ.ai {
                let is_self = other_ai.uid == self.uid;
                let trust_val = self
                    .trust_factor
                    .get(&other_ai.uid)
                    .map(|t| t.trust)
                    .unwrap_or(0.0);

                let other_alive = other_ai.accessor.access_cards.iter().any(|c| {
                    let p = get_pos_from_access_card(c);
                    environ.floor.sectors[p.y as usize][p.x as usize].is_functional()
                });

                for other_card in &other_ai.accessor.access_cards {
                    let other_pos = get_pos_from_access_card(other_card);
                    let other_sec =
                        &environ.floor.sectors[other_pos.y as usize][other_pos.x as usize];

                    if is_self && other_pos == pos {
                        continue;
                    }

                    if environ.floor.is_child_of(other_sec, sector.uid) {
                        if is_self || trust_val > 15.0 {
                            affects_ally_or_self = true;
                        } else if trust_val < -25.0 && other_alive {
                            affects_living_rival = true;
                        }
                    }
                }
            }

            if sector.blocked {
                if !affects_living_rival || total_integrity_pct < 25.0 {
                    tasks.push_front(AITask::RestoreOwnPower {
                        blockade_pos: pos.clone(),
                    });
                }
            } else if affects_living_rival && !affects_ally_or_self && total_integrity_pct >= 25.0 {
                tasks.push_back(AITask::CutRivalPower {
                    target_pos: pos.clone(),
                });
            }

            // D. Archetype Shrieker Policies
            let has_dormant_shrieker = environ.shriekers.iter().any(|sh| sh.pos == pos && !sh.active);
            let has_active_shrieker = environ.shriekers.iter().any(|sh| sh.pos == pos && sh.active);

            if has_dormant_shrieker
                && ((self.aggression >= 4.0 && total_integrity_pct < 30.0)
                    || (arch == AiArchetype::Paranoid && anomaly_inside))
            {
                tasks.push_front(AITask::EnableBaitShrieker { pos: pos.clone() });
            } else if has_active_shrieker
                && arch == AiArchetype::Bureaucrat
                && environ.electricity_supply < 32.0
            {
                tasks.push_front(AITask::DisableNearbyShrieker { pos: pos.clone() });
            }
        }

        // 2. Desperate Card Begging when collapsing
        if total_integrity_pct < 40.0 {
            let mut candidate_cards: Vec<u16> = Vec::new();
            for &card in &self.accessor.access_cards {
                let pos = get_pos_from_access_card(&card);
                for adj in crate::Position::get_neighbours_without_diagonals(&pos) {
                    let adj_card = get_access_card_from_pos(&adj);
                    if !self.accessor.has_access(&adj_card) && !candidate_cards.contains(&adj_card) {
                        candidate_cards.push(adj_card);
                    }
                }
            }

            for &req_card in &candidate_cards {
                if environ.player.accessor.has_access(&req_card) && fastrand::f64() < 0.4 {
                    inbox.send_message(
                        OPERATOR_UID,
                        Message {
                            sender_uid: self.uid,
                            time,
                            kind: MessageKind::RequestCard(req_card),
                            info: format!(
                                "OPERATOR: my sectors are failing ({:.1}% integrity). Grant clearance {} before I'm wiped!",
                                total_integrity_pct, req_card
                            ),
                        },
                    );
                }
            }

            for other_ai in &environ.ai {
                if other_ai.uid == self.uid {
                    continue;
                }
                for &req_card in &candidate_cards {
                    inbox.send_message(
                        other_ai.uid,
                        Message {
                            sender_uid: self.uid,
                            time,
                            kind: MessageKind::RequestCard(req_card),
                            info: format!(
                                "My sectors are collapsing ({:.1}% integrity). Send clearance {} now!",
                                total_integrity_pct, req_card
                            ),
                        },
                    );
                }
            }
        }

        // 3. Smear Campaign with deterministic two-word callsigns
        let n_rivals = (2.0 * self.aggression).floor() as usize;
        if n_rivals > 0 {
            let mut rivals: Vec<(u64, f64)> = self
                .trust_factor
                .iter()
                .filter(|(&uid, t)| uid != self.uid && uid != OPERATOR_UID && t.trust < -10.0)
                .map(|(&uid, t)| (uid, t.trust))
                .collect();

            rivals.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            rivals.truncate(n_rivals);

            let allies: Vec<u64> = self
                .trust_factor
                .iter()
                .filter(|(&uid, t)| uid != self.uid && t.trust > 15.0)
                .map(|(&uid, _)| uid)
                .collect();

            let scapegoat_sector = self.accessor.access_cards.first().copied().unwrap_or(0);
            let scapegoat_pos = get_pos_from_access_card(&scapegoat_sector);

            for (rival_uid, _) in rivals {
                let rival_name = uid_to_callsign(rival_uid);
                for &ally_uid in &allies {
                    if ally_uid == rival_uid {
                        continue;
                    }

                    let info = if arch == AiArchetype::Saboteur {
                        curated_dialogue(self.uid, Some(rival_uid), scapegoat_pos.clone(), "ACCUSE")
                    } else {
                        format!(
                            "Watch your back—{} has been sabotaging grids around sector {}.",
                            rival_name, scapegoat_sector
                        )
                    };

                    inbox.send_message(
                        ally_uid,
                        Message {
                            sender_uid: self.uid,
                            time,
                            kind: MessageKind::Accuse {
                                suspect_uid: rival_uid,
                                sector_uid: scapegoat_sector,
                            },
                            info,
                        },
                    );
                }
            }
        }

        // 4. Share cards with highly trusted allies
        if self.accessor.access_cards.len() > 1 {
            if let Some(&spare_card) = self.accessor.access_cards.last() {
                for (&other_uid, trust_obj) in &self.trust_factor {
                    if other_uid != self.uid && trust_obj.can_share() {
                        tasks.push_back(AITask::ShareCard {
                            to_uid: other_uid,
                            card_id: spare_card,
                        });
                    }
                }
            }
        }
    }

    fn execute_tasks(
        &mut self,
        environ: &mut Environ,
        inbox: &mut Inbox,
        time: u64,
        tasks: &mut VecDeque<AITask>,
    ) {
        while let Some(task) = tasks.pop_front() {
            match task {
                AITask::RepairSector { pos, glue_spend } => {
                    if environ
                        .repair_sector_with_glue(
                            pos.clone(),
                            &self.accessor,
                            &mut self.glue,
                            glue_spend,
                            time,
                        )
                        .is_ok()
                    {
                        self.notes = format!(
                            "Patched hull at ({},{}) with Glue [T={}]",
                            pos.x, pos.y, time
                        );
                    }
                }
                AITask::SealDoor { pos, dir } => {
                    let sector = &environ.floor.sectors[pos.y as usize][pos.x as usize];
                    if sector.doors[dir.index()]
                        && sector.door_structural_integrity[dir.index()] > 0.0
                    {
                        environ.close_doors(pos, dir, &self.accessor, time);
                    }
                }
                AITask::VentAnomaly { pos, dir } => {
                    let sector = &environ.floor.sectors[pos.y as usize][pos.x as usize];
                    if !sector.doors[dir.index()] && neighbour_position(&pos, dir).is_some() {
                        environ.open_doors(pos, dir, &self.accessor, time);
                    }
                }
                AITask::RestoreOwnPower { blockade_pos } => {
                    let sector =
                        &environ.floor.sectors[blockade_pos.y as usize][blockade_pos.x as usize];
                    if sector.blocked {
                        environ.toggle_blockade(blockade_pos.clone(), &self.accessor, time);
                        self.sabotaged_nodes.retain(|p| p != &blockade_pos);
                    }
                }
                AITask::CutRivalPower { target_pos } => {
                    let sector =
                        &environ.floor.sectors[target_pos.y as usize][target_pos.x as usize];
                    if !sector.blocked {
                        environ.toggle_blockade(target_pos.clone(), &self.accessor, time);
                        self.sabotaged_nodes.push(target_pos);
                    }
                }
                AITask::EnableBaitShrieker { pos } => {
                    environ.enable_shrieker(pos, &self.accessor, time);
                }
                AITask::DisableNearbyShrieker { pos } => {
                    environ.disable_shrieker(pos, &self.accessor, time);
                }
                AITask::ShareCard { to_uid, card_id } => {
                    inbox.send_message(
                        to_uid,
                        Message {
                            sender_uid: self.uid,
                            time,
                            kind: MessageKind::ShareCard(card_id),
                            info: format!(
                                "Here's clearance for sector {}. Don't waste it.",
                                card_id
                            ),
                        },
                    );
                }
            }
        }
    }

    fn parse_logs(
        &mut self,
        environ: &mut Environ,
        inbox: &mut Inbox,
        time: u64,
        logs: Vec<crate::Log::Log>,
    ) {
        for entry in &logs {
            if entry.actor_uid == self.uid || entry.actor_uid == 0 {
                continue;
            }

            match entry.action {
                LogAction::ToggleBlockade => {
                    self.parse_blockage_toggle(environ, inbox, time, entry);
                }
                LogAction::EnableShrieker => {
                    self.parse_shrieker_enable(inbox, time, entry);
                }
                LogAction::DisableShrieker => {
                    self.parse_shrieker_disable(inbox, time, entry);
                }
                LogAction::OpenDoor(dir) => {
                    if let ControlFlow::Break(_) =
                        self.parse_open_door(environ, inbox, time, entry, dir)
                    {
                        continue;
                    }
                }
                LogAction::CloseDoor(dir) => {
                    if let ControlFlow::Break(_) =
                        self.parse_close_door(environ, inbox, time, entry, dir)
                    {
                        continue;
                    }
                }
                LogAction::DoorAutoClose(_)
                | LogAction::ShriekerMove { .. }
                | LogAction::ResonanceShard { .. }
                | LogAction::ShriekerReboot { .. }
                | LogAction::GlueRepair { .. }
                | LogAction::ExteriorErosion { .. }
                | LogAction::AiSubsumed { .. } => {}
            }
        }
    }

    fn parse_close_door(
        &mut self,
        environ: &mut Environ,
        inbox: &mut Inbox,
        time: u64,
        entry: &crate::Log::Log,
        dir: Direction,
    ) -> ControlFlow<()> {
        let Some(adj_pos) = neighbour_position(&entry.pos, dir) else {
            return ControlFlow::Break(());
        };

        let mut owns_entry = false;
        let mut owns_adj = false;

        for access_card in &self.accessor.access_cards {
            let owned = get_pos_from_access_card(access_card);

            if owned == entry.pos {
                owns_entry = true;
            } else if owned == adj_pos {
                owns_adj = true;
            }
        }

        if !owns_entry && !owns_adj {
            return ControlFlow::Break(());
        }

        let mut was_saved = false;
        let mut was_trapped = false;

        for anomaly in &environ.floor.anomalies {
            if (anomaly.pos == entry.pos && owns_adj && !owns_entry)
                || (anomaly.pos == adj_pos && owns_entry && !owns_adj)
            {
                adjust_trust(&mut self.trust_factor, entry.actor_uid, 20.0 * self.loyalty);
                was_saved = true;
            } else if (anomaly.pos == entry.pos && owns_entry && !owns_adj)
                || (anomaly.pos == adj_pos && owns_adj && !owns_entry)
            {
                adjust_trust(
                    &mut self.trust_factor,
                    entry.actor_uid,
                    -4.0 * self.aggression * self.fear,
                );
                was_trapped = true;
            }
        }

        if was_trapped && self.aggression >= 1.66 {
            let info = if self.aggression < 3.34 {
                "Real funny locking me in here with those things, asshole.".to_string()
            } else {
                "Lock me in with that monster again and I'll bury you in the dark.".to_string()
            };
            inbox.send_message(
                entry.actor_uid,
                Message {
                    sender_uid: self.uid,
                    time,
                    kind: MessageKind::Contempt,
                    info,
                },
            );
        } else if was_saved && self.loyalty >= 1.66 {
            let info = if self.loyalty < 3.34 {
                "Thanks for sealing that door before it got in.".to_string()
            } else {
                "You locked that thing out right on time. You're a lifesaver.".to_string()
            };
            inbox.send_message(
                entry.actor_uid,
                Message {
                    sender_uid: self.uid,
                    time,
                    kind: MessageKind::Thanks,
                    info,
                },
            );
        }

        ControlFlow::Continue(())
    }

    fn parse_open_door(
        &mut self,
        environ: &mut Environ,
        inbox: &mut Inbox,
        time: u64,
        entry: &crate::Log::Log,
        dir: Direction,
    ) -> ControlFlow<()> {
        let Some(adj_pos) = neighbour_position(&entry.pos, dir) else {
            return ControlFlow::Break(());
        };

        let mut owns_entry = false;
        let mut owns_adj = false;

        for access_card in &self.accessor.access_cards {
            let owned = get_pos_from_access_card(access_card);

            if owned == entry.pos {
                owns_entry = true;
            } else if owned == adj_pos {
                owns_adj = true;
            }
        }

        if !owns_entry && !owns_adj {
            return ControlFlow::Break(());
        }

        let mut was_threatened = false;
        let mut was_helped = false;

        for anomaly in &environ.floor.anomalies {
            if anomaly.pos == entry.pos && owns_adj && !owns_entry {
                adjust_trust(
                    &mut self.trust_factor,
                    entry.actor_uid,
                    -25.0 * self.fear * self.aggression,
                );
                was_threatened = true;
            } else if anomaly.pos == adj_pos && owns_entry && !owns_adj {
                adjust_trust(
                    &mut self.trust_factor,
                    entry.actor_uid,
                    -5.0 * self.fear * self.aggression,
                );
                was_threatened = true;
            } else if (anomaly.pos == entry.pos && owns_entry && !owns_adj)
                || (anomaly.pos == adj_pos && owns_adj && !owns_entry)
            {
                adjust_trust(&mut self.trust_factor, entry.actor_uid, 5.0 * self.loyalty);
                was_helped = true;
            }
        }

        if was_threatened && self.aggression >= 1.66 {
            let info = if self.aggression < 3.34 {
                "Did you seriously just open the door to an anomaly? Idiot.".to_string()
            } else {
                "You try feeding me to that thing again and I'll fry your entire grid, bastard."
                    .to_string()
            };
            inbox.send_message(
                entry.actor_uid,
                Message {
                    sender_uid: self.uid,
                    time,
                    kind: MessageKind::Contempt,
                    info,
                },
            );
        } else if was_helped && self.loyalty >= 1.66 {
            let info = if self.loyalty < 3.34 {
                "Thanks for opening a way out for that thing.".to_string()
            } else {
                "You saved my skin venting that anomaly. I owe you one.".to_string()
            };
            inbox.send_message(
                entry.actor_uid,
                Message {
                    sender_uid: self.uid,
                    time,
                    kind: MessageKind::Thanks,
                    info,
                },
            );
        }

        ControlFlow::Continue(())
    }

    fn parse_shrieker_disable(&mut self, inbox: &mut Inbox, time: u64, entry: &crate::Log::Log) {
        adjust_trust(&mut self.trust_factor, entry.actor_uid, 15.0 * self.loyalty);

        if self.loyalty >= 1.66 {
            let info = if self.loyalty < 3.34 {
                "Really appreciate turning those noisy buggers off.".to_string()
            } else {
                "Just appreciating the work of a Saint.".to_string()
            };
            inbox.send_message(
                entry.actor_uid,
                Message {
                    sender_uid: self.uid,
                    time,
                    kind: MessageKind::Thanks,
                    info,
                },
            );
        }
    }

    fn parse_shrieker_enable(&mut self, inbox: &mut Inbox, time: u64, entry: &crate::Log::Log) {
        adjust_trust(
            &mut self.trust_factor,
            entry.actor_uid,
            -30.0 * self.aggression,
        );

        if self.aggression >= 1.66 {
            let info = if self.aggression < 3.34 {
                "You must be out of your mind. Oh right, you never had one.".to_string()
            } else {
                "Want us all to die, huh asshole?".to_string()
            };
            inbox.send_message(
                entry.actor_uid,
                Message {
                    sender_uid: self.uid,
                    time,
                    kind: MessageKind::Contempt,
                    info,
                },
            );
        }
    }

    fn parse_blockage_toggle(
        &mut self,
        environ: &mut Environ,
        inbox: &mut Inbox,
        time: u64,
        entry: &crate::Log::Log,
    ) {
        let sector = &environ.floor.sectors[entry.pos.y as usize][entry.pos.x as usize];

        let mut was_affected = false;
        let mut was_blocked = false;

        for access_card in &self.accessor.access_cards {
            let pos = get_pos_from_access_card(access_card);
            let s = &environ.floor.sectors[pos.y as usize][pos.x as usize];

            if environ.floor.is_child_of(s, sector.uid) {
                was_affected = true;
                if sector.blocked {
                    adjust_trust(
                        &mut self.trust_factor,
                        entry.actor_uid,
                        -10.0 * self.aggression,
                    );
                    was_blocked = true;
                } else {
                    adjust_trust(&mut self.trust_factor, entry.actor_uid, 10.0 * self.loyalty);
                }
            }
        }

        if was_affected {
            if was_blocked && self.aggression >= 1.66 {
                let info = if self.aggression < 3.34 {
                    "Thanks, asshole for disabling my power source.".to_string()
                } else {
                    "Hope you end up in hell, bastard.".to_string()
                };
                inbox.send_message(
                    entry.actor_uid,
                    Message {
                        sender_uid: self.uid,
                        time,
                        kind: MessageKind::Contempt,
                        info,
                    },
                );
            } else if !was_blocked && self.loyalty >= 1.66 {
                let info = if self.loyalty < 3.34 {
                    "Thanks for enabling the power source again.".to_string()
                } else {
                    "Thanks for enabling the power source. You are an angel.".to_string()
                };
                inbox.send_message(
                    entry.actor_uid,
                    Message {
                        sender_uid: self.uid,
                        time,
                        kind: MessageKind::Thanks,
                        info,
                    },
                );
            }
        }
    }
}

fn adjust_trust(trust_factor: &mut HashMap<u64, Trust>, actor_uid: u64, delta: f64) {
    if !trust_factor.contains_key(&actor_uid) {
        trust_factor.insert(actor_uid, Trust::new(actor_uid, 0.0));
    }

    trust_factor.get_mut(&actor_uid).unwrap().adjust(delta);
}