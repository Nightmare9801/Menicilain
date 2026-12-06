use crate::Accessor::{Accessor, get_pos_from_access_card};
use crate::Comms::{uid_to_archetype, uid_to_callsign};
use crate::Direction::Direction;
use crate::Environ::Environ;
use crate::Inbox::Inbox;
use crate::Message::Message;
use crate::MessageKind::MessageKind;
use crate::Position::{Position, is_valid};
use crate::profile::{
    GENERATOR_OUTPUT_PER_TICK, HEIGHT, MAIN_ROOM_X, MAIN_ROOM_Y, OPERATOR_UID,
    SHRIEKER_UPKEEP_PER_TICK, WIDTH,
};

pub struct Terminal {
    pub messageHistory: Vec<String>,
    pub commandHistory: Vec<String>,
    pub validCommands: Vec<String>,
}

impl Terminal {
    pub fn parseCommand(
        &mut self,
        command: String,
        environ: &mut Environ,
        inbox: &mut Inbox,
        accessor: &Accessor,
        player_glue: &mut u32,
        time: u64,
    ) {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return;
        }
        self.commandHistory.push(trimmed.to_string());

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        let cmd = parts[0].to_ascii_lowercase();

        match cmd.as_str() {
            "help" => {
                self.println("=== TACTICAL & DIAGNOSTICS ===");
                self.println("sitrep                                      -> Prioritized brief: net power, Glue, Shrieker timers & weak walls");
                self.println("status                                      -> Round, silence streak, facility hull %, Main Room, Glue, AIs");
                self.println("check-electricity                           -> Remaining facility electricity % & net drain");
                self.println("check-grid                                  -> Power outages & electrical tree");
                self.println("check-cards                                 -> Access cards held by Main Terminal");
                self.println("check-sector <x> <y>                        -> Inspect owner, doors, auto-lock timers, integrity, noise");
                self.println("check-shriekers                             -> List shriekers, shard countdowns & 550t reboot timers");
                self.println("check-anomalies                             -> List active anomalies and exterior erosion threats");
                self.println("check-ai                                    -> List AIs by callsign, territory coordinates, Glue & notes");
                self.println("check-logs [n]                              -> Show last n causal log entries (default 12)");
                self.println("trace-block <x> <y>                         -> Find which node/generator is blocking sector (x,y)");
                self.println("=== OVERRIDES & REPAIRS ===");
                self.println("repair <x> <y> [glue]                       -> Spend Glue to restore wall integrity (default 6 Glue)");
                self.println("open-door <x> <y> <N|S|E|W>                 -> Open sector door (auto-closes after 5 rounds)");
                self.println("close-door <x> <y> <N|S|E|W>                -> Seal sector door");
                self.println("toggle-blockade <x> <y>                     -> Toggle blockade (shutting off a GENERATOR triggers a Cyber Storm)");
                self.println("enable-shrieker <x> <y>                     -> Activate shrieker at sector");
                self.println("disable-shrieker <x> <y>                    -> Silence shrieker (0 elec drain; reboots after 550 rounds)");
                self.println("cyber-storm                                 -> Manual EM overload (requires >=65% power, >=2 gens, 150t cooldown)");
                self.println("=== DIPLOMACY & LOOP ===");
                self.println("check-inbox                                 -> Read messages sent to Main Terminal");
                self.println("gift-card <ai_uid> <card_id>                -> Gift a held access card to an AI");
                self.println("request-card <ai_uid> <card_id>             -> Request an access card from an AI");
                self.println("request-unblock <ai_uid> <x> <y>            -> Ask an AI to lift a blockade");
                self.println("accuse <target_uid> <suspect_uid> <sec_uid> -> Sow distrust between two AIs");
                self.println("note <ai_uid> <text...>                     -> Save custom notes on an AI");
                self.println("outlock                                     -> End operator turn & advance round");
            }

            "sitrep" => {
                environ.player.glue = *player_glue;
                for line in environ.build_sitrep_lines() {
                    self.println(&line);
                }
            }

            "status" => {
                let main_room = &environ.floor.sectors[MAIN_ROOM_Y as usize][MAIN_ROOM_X as usize];
                let living_ais = environ.ai.iter().filter(|a| a.alive).count();
                let active_shriekers = environ.shriekers.iter().filter(|s| s.active).count();
                let glue_gain = ((accessor.access_cards.len() as u32) / 2).max(1);
                let (fac_hp, fac_max) = environ.facility_integrity();
                let fac_pct = if fac_max > 0.0 {
                    (fac_hp / fac_max) * 100.0
                } else {
                    0.0
                };

                self.println(&format!(
                    "Round: {}/7000 | Silent Streak: {}/500 | Power: {:.2}% (Online Gens: {}) | Glue: {} (+{}/tick)",
                    time,
                    environ.quiet_shrieker_streak,
                    environ.electricity_supply,
                    environ.count_online_generators(),
                    *player_glue,
                    glue_gain
                ));
                self.println(&format!(
                    "Facility Hull: {:.0}/{:.0} [{:.1}%] | Main Room ({},{}): {:.1}/400 | Living AIs: {}/{} | Active Shriekers: {}/{}",
                    fac_hp,
                    fac_max,
                    fac_pct,
                    MAIN_ROOM_X,
                    MAIN_ROOM_Y,
                    main_room.get_total_integrity(),
                    living_ais,
                    environ.ai.len(),
                    active_shriekers,
                    environ.shriekers.len()
                ));
            }

            "repair" => {
                let Some(pos) = parse_pos(&parts, 1) else {
                    self.println("Usage: repair <x> <y> [glue_amount]");
                    return;
                };
                let amount = parts
                    .get(3)
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(6);

                match environ.repair_sector_with_glue(pos, accessor, player_glue, amount, time) {
                    Ok(msg) => self.println(&format!("repair: {}", msg)),
                    Err(err) => self.println(&format!("repair: FAILED — {}", err)),
                }
            }

            "check-electricity" => {
                let active_shriekers = environ.shriekers.iter().filter(|s| s.active).count();
                let online_gens = environ.count_online_generators();
                self.println(&format!(
                    "Electricity Supply: {:.2}% | Online Gens: {}/{} (+{:.1}/t) | Active Shriekers: {} (-{:.1}/t)",
                    environ.electricity_supply,
                    online_gens,
                    environ.floor.generator_num,
                    (online_gens as f64) * GENERATOR_OUTPUT_PER_TICK,
                    active_shriekers,
                    (active_shriekers as f64) * SHRIEKER_UPKEEP_PER_TICK
                ));
            }

            "check-grid" => {
                environ.floor.see_electricity_outage();
                environ.floor.print_electrical_network();
                self.println("Printed electrical outage and network tree to stdout.");
            }

            "check-cards" => {
                let mut sorted_cards = accessor.access_cards.clone();
                sorted_cards.sort_unstable();
                let formatted: Vec<String> = sorted_cards
                    .iter()
                    .map(|c| {
                        let p = get_pos_from_access_card(c);
                        format!("{} ({},{})", c, p.x, p.y)
                    })
                    .collect();
                self.println(&format!(
                    "Held Cards ({}): {}",
                    formatted.len(),
                    formatted.join(", ")
                ));
            }

            "check-sector" => {
                let Some(pos) = parse_pos(&parts, 1) else {
                    self.println("Usage: check-sector <x> <y>");
                    return;
                };
                let s = &environ.floor.sectors[pos.y as usize][pos.x as usize];
                let owner = environ.describe_sector_owner(&pos);
                let anom_count = environ
                    .floor
                    .anomalies
                    .iter()
                    .filter(|a| a.pos == pos)
                    .count();

                self.println(&format!(
                    "Sector {} ({},{}) | Controller: {} | Kind: {:?} | Access: {} | Blocked: {} (Outage: {}) | Noise: {:.1} | Anomalies: {}",
                    s.uid,
                    pos.x,
                    pos.y,
                    owner,
                    s.kind,
                    s.access_level,
                    s.blocked,
                    environ.floor.is_blocked_child(s),
                    s.noise_value,
                    anom_count
                ));
                self.println(&format!(
                    "Doors [W, N, E, S]: {:?} (AutoLock Timers: {:?}) | Integrity: [{:.1}, {:.1}, {:.1}, {:.1}]",
                    s.doors,
                    s.door_open_timers,
                    s.door_structural_integrity[0],
                    s.door_structural_integrity[1],
                    s.door_structural_integrity[2],
                    s.door_structural_integrity[3]
                ));
            }

            "check-shriekers" => {
                if environ.shriekers.is_empty() {
                    self.println("No shriekers in facility.");
                    return;
                }
                for sh in &environ.shriekers {
                    let owner = environ.describe_sector_owner(&sh.pos);
                    if sh.active {
                        self.println(&format!(
                            "Shrieker #{} at ({},{}) [Owner: {} | ACTIVE | -{:.1} elec/t] -> Shard in {}t | Moves in {}t | Noise: {}",
                            sh.uid,
                            sh.pos.x,
                            sh.pos.y,
                            owner,
                            SHRIEKER_UPKEEP_PER_TICK,
                            sh.turn_until_resonant_discordo,
                            sh.turn_until_move,
                            sh.noise_value
                        ));
                    } else {
                        let rem = sh.close_turn.max(0);
                        self.println(&format!(
                            "Shrieker #{} at ({},{}) [Owner: {} | SILENCED | 0 elec/t] -> Reboots in {}t",
                            sh.uid, sh.pos.x, sh.pos.y, owner, rem
                        ));
                    }
                }
            }

            "check-anomalies" => {
                if environ.floor.anomalies.is_empty() {
                    self.println("No anomalies detected.");
                    return;
                }
                for (idx, a) in environ.floor.anomalies.iter().enumerate() {
                    let on_edge =
                        a.pos.x == 0 || a.pos.x == WIDTH - 1 || a.pos.y == 0 || a.pos.y == HEIGHT - 1;
                    let edge_tag = if on_edge {
                        " [EXTERIOR EROSION 0.5x]"
                    } else {
                        ""
                    };
                    self.println(&format!(
                        "Anomaly #{} at ({},{}) -> strength: {:.1} | aggr: {:.1}{}",
                        idx, a.pos.x, a.pos.y, a.strength, a.aggressiveness, edge_tag
                    ));
                }
            }

            "check-ai" => {
                for line in environ.ai_territory_lines() {
                    self.println(&line);
                }
                for ai in &environ.ai {
                    let state = if ai.alive { "ALIVE" } else { "DEAD/SUBSUMED" };
                    let callsign = uid_to_callsign(ai.uid);
                    let arch = uid_to_archetype(ai.uid);
                    self.println(&format!(
                        "  {} (UID {}) [{:?} | {}] -> {}",
                        callsign, ai.uid, arch, state, ai.notes
                    ));
                }
            }

            "check-logs" => {
                let count: usize = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(12);
                let total = environ.logger.log_history.len();
                let start = total.saturating_sub(count);
                if total == 0 {
                    self.println("Log history is empty.");
                    return;
                }
                for entry in &environ.logger.log_history[start..] {
                    let causal = entry.action.describe_causal(
                        entry.actor_uid,
                        entry.sector_uid,
                        entry.pos.clone(),
                    );
                    self.println(&format!(
                        "[T={:04} | {}] {}",
                        entry.time,
                        entry.action.short_tag(),
                        causal
                    ));
                }
            }

            "open-door" => {
                let (Some(pos), Some(dir)) =
                    (parse_pos(&parts, 1), parts.get(3).and_then(|d| parse_dir(d)))
                else {
                    self.println("Usage: open-door <x> <y> <N|S|E|W>");
                    return;
                };
                let res = environ.open_doors(pos, dir, accessor, time);
                self.println(&format!("open-door: success={} ({})", res.success, res.notes));
            }

            "close-door" => {
                let (Some(pos), Some(dir)) =
                    (parse_pos(&parts, 1), parts.get(3).and_then(|d| parse_dir(d)))
                else {
                    self.println("Usage: close-door <x> <y> <N|S|E|W>");
                    return;
                };
                let res = environ.close_doors(pos, dir, accessor, time);
                self.println(&format!("close-door: success={} ({})", res.success, res.notes));
            }

            "toggle-blockade" => {
                let Some(pos) = parse_pos(&parts, 1) else {
                    self.println("Usage: toggle-blockade <x> <y>");
                    return;
                };
                let res = environ.toggle_blockade(pos, accessor, time);
                self.println(&format!(
                    "toggle-blockade: success={} ({})",
                    res.success, res.notes
                ));
            }

            "enable-shrieker" => {
                let Some(pos) = parse_pos(&parts, 1) else {
                    self.println("Usage: enable-shrieker <x> <y>");
                    return;
                };
                let res = environ.enable_shrieker(pos, accessor, time);
                self.println(&format!(
                    "enable-shrieker: success={} ({})",
                    res.success, res.notes
                ));
            }

            "disable-shrieker" => {
                let Some(pos) = parse_pos(&parts, 1) else {
                    self.println("Usage: disable-shrieker <x> <y>");
                    return;
                };
                let res = environ.disable_shrieker(pos, accessor, time);
                self.println(&format!(
                    "disable-shrieker: success={} ({})",
                    res.success, res.notes
                ));
            }

            "cyber-storm" => match environ.try_manual_cyber_storm() {
                Ok(affected) => {
                    self.println(&format!(
                        "cyber-storm: EM overload discharged (-20.0% power). {} AI units mutated.",
                        affected
                    ));
                }
                Err(reason) => {
                    self.println(&format!("cyber-storm: DENIED — {}", reason));
                }
            },

            "check-inbox" => {
                let msgs = inbox.get_message(accessor.uid);
                if msgs.is_empty() {
                    self.println("Inbox empty.");
                    return;
                }
                for m in msgs {
                    let from = if m.sender_uid == OPERATOR_UID {
                        "OPERATOR".to_string()
                    } else {
                        format!("{} ({})", uid_to_callsign(m.sender_uid), m.sender_uid)
                    };
                    self.println(&format!(
                        "[T={} | From {} | {:?}] {}",
                        m.time, from, m.kind, m.info
                    ));
                }
            }

            "gift-card" => {
                let (Some(target_uid), Some(card_id)) = (
                    parts.get(1).and_then(|s| s.parse::<u64>().ok()),
                    parts.get(2).and_then(|s| s.parse::<u16>().ok()),
                ) else {
                    self.println("Usage: gift-card <ai_uid> <card_id>");
                    return;
                };
                if !accessor.has_access(&card_id) {
                    self.println(&format!("Main Terminal does not hold card {}.", card_id));
                    return;
                }
                inbox.send_message(
                    target_uid,
                    Message {
                        sender_uid: accessor.uid,
                        time,
                        kind: MessageKind::ShareCard(card_id),
                        info: format!(
                            "Operator authorized clearance transfer for sector {}.",
                            card_id
                        ),
                    },
                );
                self.println(&format!(
                    "Sent card {} to {} ({}).",
                    card_id,
                    uid_to_callsign(target_uid),
                    target_uid
                ));
            }

            "request-card" => {
                let (Some(target_uid), Some(card_id)) = (
                    parts.get(1).and_then(|s| s.parse::<u64>().ok()),
                    parts.get(2).and_then(|s| s.parse::<u16>().ok()),
                ) else {
                    self.println("Usage: request-card <ai_uid> <card_id>");
                    return;
                };
                inbox.send_message(
                    target_uid,
                    Message {
                        sender_uid: accessor.uid,
                        time,
                        kind: MessageKind::RequestCard(card_id),
                        info: format!("Main Terminal requests clearance card {}.", card_id),
                    },
                );
                self.println(&format!(
                    "Requested card {} from {} ({}).",
                    card_id,
                    uid_to_callsign(target_uid),
                    target_uid
                ));
            }

            "request-unblock" => {
                let (Some(target_uid), Some(pos)) = (
                    parts.get(1).and_then(|s| s.parse::<u64>().ok()),
                    parse_pos(&parts, 2),
                ) else {
                    self.println("Usage: request-unblock <ai_uid> <x> <y>");
                    return;
                };
                inbox.send_message(
                    target_uid,
                    Message {
                        sender_uid: accessor.uid,
                        time,
                        kind: MessageKind::RequestUnblock { pos: pos.clone() },
                        info: format!(
                            "Main Terminal orders blockade lifted at ({},{}).",
                            pos.x, pos.y
                        ),
                    },
                );
                self.println(&format!(
                    "Sent unblock request to {} ({}) for ({},{}).",
                    uid_to_callsign(target_uid),
                    target_uid,
                    pos.x,
                    pos.y
                ));
            }

            "accuse" => {
                let (Some(target_uid), Some(suspect_uid), Some(sector_uid)) = (
                    parts.get(1).and_then(|s| s.parse::<u64>().ok()),
                    parts.get(2).and_then(|s| s.parse::<u64>().ok()),
                    parts.get(3).and_then(|s| s.parse::<u16>().ok()),
                ) else {
                    self.println("Usage: accuse <target_uid> <suspect_uid> <sector_uid>");
                    return;
                };
                inbox.send_message(
                    target_uid,
                    Message {
                        sender_uid: accessor.uid,
                        time,
                        kind: MessageKind::Accuse {
                            suspect_uid,
                            sector_uid,
                        },
                        info: format!(
                            "Telemetry indicates {} tampered with relays in sector {}.",
                            uid_to_callsign(suspect_uid),
                            sector_uid
                        ),
                    },
                );
                self.println(&format!(
                    "Dispatched telemetry smear against {} to {}.",
                    uid_to_callsign(suspect_uid),
                    uid_to_callsign(target_uid)
                ));
            }

            "note" => {
                let Some(target_uid) = parts.get(1).and_then(|s| s.parse::<u64>().ok()) else {
                    self.println("Usage: note <ai_uid> <text...>");
                    return;
                };
                if parts.len() < 3 {
                    self.println("Usage: note <ai_uid> <text...>");
                    return;
                }
                let note_text = parts[2..].join(" ");
                if let Some(ai) = environ.ai.iter_mut().find(|a| a.uid == target_uid) {
                    ai.notes = note_text;
                    self.println(&format!(
                        "Updated notes for {} ({}).",
                        uid_to_callsign(target_uid),
                        target_uid
                    ));
                } else {
                    self.println(&format!("AI {} not found.", target_uid));
                }
            }

            "trace-block" => {
                let Some(pos) = parse_pos(&parts, 1) else {
                    self.println("Usage: trace-block <x> <y>");
                    return;
                };
                for line in environ.floor.trace_blockers(&pos) {
                    self.println(&line);
                }
            }

            _ => {
                self.println("Command not recognized. Type help for information on available commands.");
            }
        }
    }

    pub fn println(&mut self, message: &str) {
        self.messageHistory.push(message.to_string());
        println!("{}", message);
    }
}

fn parse_pos(parts: &[&str], start_idx: usize) -> Option<Position> {
    let x = parts.get(start_idx)?.parse::<u16>().ok()?;
    let y = parts.get(start_idx + 1)?.parse::<u16>().ok()?;
    let pos = Position { x, y };
    if is_valid(&pos) {
        Some(pos)
    } else {
        None
    }
}

fn parse_dir(raw: &str) -> Option<Direction> {
    match raw.to_ascii_uppercase().as_str() {
        "N" | "NORTH" => Some(Direction::NORTH),
        "S" | "SOUTH" => Some(Direction::SOUTH),
        "E" | "EAST" => Some(Direction::EAST),
        "W" | "WEST" => Some(Direction::WEST),
        _ => None,
    }
}