use std::collections::{HashSet, VecDeque};

use crate::Anomaly::Anomaly;
use crate::BlockadeMessage::BlockadeMessage;
use crate::Direction::{Direction, opposite_direction};
use crate::DoorMessage::DoorMessage;
use crate::Position::{
    Position, distance_squared, get_direction_adjacent, get_neighbours,
    get_neighbours_without_diagonals, is_valid, neighbour_position,
};
use crate::Sector::Sector;
use crate::Shriekers::Shriekers;
use crate::Type::Type;
use crate::profile::{
    GENERATOR_SPAWN_PROBABILITY, HEIGHT, MAIN_ROOM_X, MAIN_ROOM_Y, MAX_DAMAGE, NOISE_DECAY, WIDTH,
};

pub struct Floor {
    pub(crate) sectors: Vec<Vec<Sector>>,
    pub(crate) access_levels: Vec<Vec<u16>>,
    pub anomalies: Vec<Anomaly>,
    pub generator_num: u64,
}

impl Floor {
    pub fn init(&mut self, shriekers: &[Shriekers]) {
        let mut k: Vec<Vec<Sector>> = Vec::new();
        let k1 = self.set_access_levels();
        let generators = set_generators(&mut k, k1);
        self.generator_num = generators.len() as u64;

        build_electric_network(&mut k, generators);
        propagate_noise(shriekers, &mut k);

        self.sectors = k;
        self.anomalies = set_anomalies();
    }

    fn set_access_levels(&mut self) -> Vec<Vec<u16>> {
        let mut access = 0;
        let mut k1 = Vec::new();
        for _i in 0..HEIGHT {
            let mut z = Vec::new();
            for _j in 0..WIDTH {
                z.push(access);
                access += 1;
            }
            k1.push(z);
        }

        self.access_levels = k1.clone();
        k1
    }

    pub fn tick_doors(&mut self) -> Vec<(u16, Position, Direction)> {
        let dirs = [
            Direction::WEST,
            Direction::NORTH,
            Direction::EAST,
            Direction::SOUTH,
        ];
        let mut auto_closed = Vec::new();
        for y in 0..HEIGHT as usize {
            for x in 0..WIDTH as usize {
                let sec = &mut self.sectors[y][x];
                for dir in dirs {
                    let idx = dir.index();
                    if sec.doors[idx] && sec.door_structural_integrity[idx] > 0.0 {
                        if sec.door_open_timers[idx] > 1 {
                            sec.door_open_timers[idx] -= 1;
                        } else {
                            sec.doors[idx] = false;
                            sec.door_open_timers[idx] = 0;
                            auto_closed.push((sec.uid, sec.pos.clone(), dir));
                        }
                    }
                }
            }
        }
        auto_closed
    }

    pub fn run_anomaly_tick(&mut self) -> Vec<(u16, Position, usize, f64)> {
        let mut anomalies = std::mem::take(&mut self.anomalies);
        let mut edge_hits: Vec<(u16, Position, usize, f64)> = Vec::new();

        for anomaly in &mut anomalies {
            let pos = anomaly.pos.clone();

            // Exterior wall erosion: anomalies on map edges deal 0.5x damage to exterior walls
            let mut exterior_dirs = Vec::new();
            if pos.x == 0 {
                exterior_dirs.push(Direction::WEST);
            }
            if pos.x == WIDTH - 1 {
                exterior_dirs.push(Direction::EAST);
            }
            if pos.y == 0 {
                exterior_dirs.push(Direction::NORTH);
            }
            if pos.y == HEIGHT - 1 {
                exterior_dirs.push(Direction::SOUTH);
            }
            if !exterior_dirs.is_empty() {
                let ext_dmg = 0.5 * (0.4 + 0.6 * fastrand::f64()) * anomaly.strength;
                for &ed in &exterior_dirs {
                    self.sectors[pos.y as usize][pos.x as usize]
                        .take_structural_damage(ed, ext_dmg);
                }
                let sec_uid = self.sectors[pos.y as usize][pos.x as usize].uid;
                if let Some(existing) = edge_hits.iter_mut().find(|e| e.1 == pos) {
                    existing.2 += 1;
                    existing.3 += ext_dmg;
                } else {
                    edge_hits.push((sec_uid, pos.clone(), 1, ext_dmg));
                }
            }

            let neighbours = get_neighbours_without_diagonals(&pos);
            let mut target = pos.clone();
            let mut highest_noise = f64::MIN;

            for neighbour in neighbours {
                let noise = self.sectors[neighbour.y as usize][neighbour.x as usize].noise_value;
                if highest_noise <= noise {
                    target = neighbour;
                    highest_noise = noise;
                }
            }

            if target == pos {
                continue;
            }

            let dir = get_direction_adjacent(&pos, &target);
            if !self.can_pass(&pos, dir) {
                let p = self.get_obstructing_pos(&pos, dir).unwrap();
                let hit_dir = if p == pos {
                    dir
                } else {
                    opposite_direction(dir)
                };
                let hit_dmg = (0.6 + 0.6 * fastrand::f64()) * anomaly.strength;
                self.sectors[p.y as usize][p.x as usize].take_structural_damage(hit_dir, hit_dmg);
            } else {
                // Moving through open thresholds still wears down door frames
                let wear = 0.25 * anomaly.strength;
                self.sectors[pos.y as usize][pos.x as usize].take_structural_damage(dir, wear);
                anomaly.pos = target;
            }
        }

        self.anomalies = anomalies;
        edge_hits
    }

    pub fn update_shrieker_removal(&mut self, shrieker: &mut Shriekers) {
        let pos = &shrieker.pos;
        let x = shrieker.pos.x as usize;
        let y = shrieker.pos.y as usize;

        if !is_valid(pos) {
            return;
        }

        self.sectors[y][x].shriekers = false;
        self.sectors[y][x].noise_value -= shrieker.noise_value as f64;

        let mut visited: HashSet<u16> = HashSet::new();
        visited.insert(((x << 4) | y) as u16);

        let mut q: VecDeque<Position> = VecDeque::new();
        q.push_back(Position {
            x: x as u16,
            y: y as u16,
        });

        while let Some(pos) = q.pop_front() {
            for p in get_neighbours(&pos) {
                let px = p.x as usize;
                let py = p.y as usize;

                if !is_valid(&Position {
                    x: px as u16,
                    y: py as u16,
                }) {
                    continue;
                }

                let uid = (p.x << 4) | p.y;
                if !visited.insert(uid) {
                    continue;
                }

                self.sectors[py][px].noise_value -=
                    NOISE_DECAY.powf(distance_squared(&shrieker.pos, &p))
                        * shrieker.noise_value as f64;

                q.push_back(p);
            }
        }
    }

    pub fn update_shrieker_add(&mut self, shrieker: &mut Shriekers) {
        let pos = &shrieker.pos;
        let x = shrieker.pos.x as usize;
        let y = shrieker.pos.y as usize;

        if !is_valid(pos) {
            return;
        }

        self.sectors[y][x].shriekers = true;
        self.sectors[y][x].noise_value += shrieker.noise_value as f64;

        let mut visited: HashSet<u16> = HashSet::new();
        visited.insert(((x << 4) | y) as u16);

        let mut q: VecDeque<Position> = VecDeque::new();
        q.push_back(Position {
            x: x as u16,
            y: y as u16,
        });

        while let Some(pos) = q.pop_front() {
            for p in get_neighbours(&pos) {
                let px = p.x as usize;
                let py = p.y as usize;

                if !is_valid(&Position {
                    x: px as u16,
                    y: py as u16,
                }) {
                    continue;
                }

                let uid = (p.x << 4) | p.y;
                if !visited.insert(uid) {
                    continue;
                }

                self.sectors[py][px].noise_value +=
                    NOISE_DECAY.powf(distance_squared(&shrieker.pos, &p))
                        * shrieker.noise_value as f64;

                q.push_back(p);
            }
        }
    }

    pub fn toggle_blockade(&mut self, pos: &Position, access_level: u16) -> BlockadeMessage {
        if !is_valid(pos) {
            return BlockadeMessage {
                success: false,
                notes: "Invalid Position".to_string(),
            };
        }

        if access_level != self.sector(pos).access_level {
            return BlockadeMessage {
                success: false,
                notes: "Invalid access level".to_string(),
            };
        }

        self.mut_sector(pos).blocked = !self.sector(pos).blocked;

        BlockadeMessage {
            success: true,
            notes: "Succesfully toggled the blockade".to_string(),
        }
    }

    fn sector(&self, pos: &Position) -> &Sector {
        &self.sectors[pos.y as usize][pos.x as usize]
    }

    fn mut_sector(&mut self, pos: &Position) -> &mut Sector {
        &mut self.sectors[pos.y as usize][pos.x as usize]
    }

    pub fn open_doors(&mut self, pos: &Position, dir: Direction, access_level: u16) -> DoorMessage {
        if !is_valid(pos) {
            return DoorMessage {
                success: false,
                notes: "Invalid Position".to_string(),
            };
        }

        if access_level != self.sector(pos).access_level {
            return DoorMessage {
                success: false,
                notes: "Invalid access level".to_string(),
            };
        }

        let success;
        let message;

        if self.is_blocked_child(&self.sectors[pos.y as usize][pos.x as usize]) {
            success = false;
            message = "Power Outage.";
        } else if self.sectors[pos.y as usize][pos.x as usize].door_structural_integrity
            [dir.index()]
            == 0.0
        {
            success = false;
            message = "Door is destroyed";
        } else {
            let sector = self.mut_sector(pos);
            success = true;
            if sector.doors[dir.index()] {
                message = "Door already Open";
            } else {
                sector.set_door_open(dir, true);
                message = "Door successfully opened (auto-closes in 5 rounds)";
            }
        }

        DoorMessage {
            success,
            notes: message.to_string(),
        }
    }

    pub fn close_doors(
        &mut self,
        pos: &Position,
        dir: Direction,
        access_level: u16,
    ) -> DoorMessage {
        if !is_valid(pos) {
            return DoorMessage {
                success: false,
                notes: "Invalid Position".to_string(),
            };
        }

        if access_level != self.sector(pos).access_level {
            return DoorMessage {
                success: false,
                notes: "Invalid access level".to_string(),
            };
        }

        let success;
        let message;

        if self.is_blocked_child(&self.sectors[pos.y as usize][pos.x as usize]) {
            success = false;
            message = "Power Outage.";
        } else if self.sectors[pos.y as usize][pos.x as usize].door_structural_integrity
            [dir.index()]
            == 0.0
        {
            success = false;
            message = "Door is destroyed";
        } else {
            let sector = self.mut_sector(pos);
            success = true;
            if !sector.doors[dir.index()] {
                message = "Door already Closed";
            } else {
                sector.set_door_open(dir, false);
                message = "Door successfully closed";
            }
        }

        DoorMessage {
            success,
            notes: message.to_string(),
        }
    }

    pub fn can_pass(&self, pos: &Position, dir: Direction) -> bool {
        if !is_valid(pos) {
            return false;
        }

        let Some(neighbour) = neighbour_position(pos, dir) else {
            return false;
        };

        let current = self.sector(pos);
        let next = self.sector(&neighbour);

        current.doors[dir.index()] && next.doors[opposite_direction(dir).index()]
    }

    pub fn get_obstructing_pos(&self, pos: &Position, dir: Direction) -> Option<Position> {
        if !is_valid(pos) {
            return Some(pos.clone());
        }

        let Some(neighbour) = neighbour_position(pos, dir) else {
            return Some(pos.clone());
        };

        if !self.sector(pos).doors[dir.index()] {
            Some(pos.clone())
        } else if !self.sector(&neighbour).doors[opposite_direction(dir).index()] {
            Some(neighbour)
        } else {
            None
        }
    }

    pub fn is_blocked_child(&self, sector: &Sector) -> bool {
        let mut s = sector;

        loop {
            if s.blocked {
                return true;
            }

            if s.kind == Type::GENERATOR {
                return s.blocked;
            }

            let p = &s.electricity_supplier;
            s = self.sector(p);
        }
    }

    pub fn is_child_of(&self, sector: &Sector, uid: u16) -> bool {
        let mut s = sector;

        loop {
            if s.uid == uid {
                return true;
            }

            if s.kind == Type::GENERATOR {
                return s.uid == uid;
            }

            let p = &s.electricity_supplier;
            s = self.sector(p);
        }
    }

    pub fn trace_blockers(&self, target_pos: &Position) -> Vec<String> {
        let mut reasons = Vec::new();
        let target = &self.sectors[target_pos.y as usize][target_pos.x as usize];

        if target.blocked {
            reasons.push(format!(
                "Sector {} ({},{}) [Kind: {:?}] has a direct blockade active (blocked=true).",
                target.uid, target_pos.x, target_pos.y, target.kind
            ));
        }

        let mut curr = target;
        let mut steps = 0usize;
        loop {
            if curr.kind == Type::GENERATOR {
                if curr.blocked && curr.uid != target.uid {
                    reasons.push(format!(
                        "Generator {} ({},{}) is shut off (blocked=true), cutting upstream power to sector {} ({},{}).",
                        curr.uid, curr.pos.x, curr.pos.y, target.uid, target_pos.x, target_pos.y
                    ));
                }
                break;
            }

            let next = self.sector(&curr.electricity_supplier);
            if next.uid == curr.uid {
                break;
            }
            curr = next;

            if curr.blocked && curr.uid != target.uid {
                reasons.push(format!(
                    "Upstream sector {} ({},{}) [Kind: {:?}] is blocked (blocked=true) on the supply path to {} ({},{}).",
                    curr.uid, curr.pos.x, curr.pos.y, curr.kind, target.uid, target_pos.x, target_pos.y
                ));
            }

            steps += 1;
            if steps > 512 {
                reasons.push(format!(
                    "Warning: electrical parent chain exceeded 512 hops while tracing sector {} ({},{}).",
                    target.uid, target_pos.x, target_pos.y
                ));
                break;
            }
        }

        if reasons.is_empty() {
            reasons.push(format!(
                "No blocked upstream node or generator found for sector {} ({},{}).",
                target.uid, target_pos.x, target_pos.y
            ));
        }

        reasons
    }

    pub fn is_blocked_root(&self, sector: &Sector) -> bool {
        sector.blocked
    }

    pub fn see_electricity_outage(&self) {
        for i in 0..(HEIGHT as usize) {
            for j in 0..(WIDTH as usize) {
                if self.is_blocked_child(&self.sectors[i][j]) {
                    print!(" B ");
                } else {
                    print!(" O ");
                }
            }
            println!();
        }
    }

    pub fn print_electrical_network(&self) {
        let w = WIDTH as usize;
        let h = HEIGHT as usize;

        let canvas_w = w * 2 - 1;
        let canvas_h = h * 2 - 1;

        let mut canvas = vec![vec![' '; canvas_w]; canvas_h];

        for y in 0..h {
            for x in 0..w {
                let sector = &self.sectors[y][x];
                let parent = &sector.electricity_supplier;

                let px = parent.x as usize;
                let py = parent.y as usize;

                if px == x && py == y {
                    canvas[y * 2][x * 2] = 'G';
                    continue;
                }

                if px >= w || py >= h {
                    continue;
                }

                let mx = x + px;
                let my = y + py;

                let dx = px as isize - x as isize;
                let dy = py as isize - y as isize;

                let wire = if dx == 0 {
                    '│'
                } else if dy == 0 {
                    '─'
                } else if dx * dy > 0 {
                    '╲'
                } else {
                    '╱'
                };

                canvas[my][mx] = wire;
            }
        }

        for y in 0..h {
            for x in 0..w {
                let sector = &self.sectors[y][x];
                let parent = &sector.electricity_supplier;

                if parent.x as usize == x && parent.y as usize == y {
                    canvas[y * 2][x * 2] = 'G';
                } else {
                    canvas[y * 2][x * 2] = '·';
                }
            }
        }

        for row in canvas {
            println!("{}", row.into_iter().collect::<String>());
        }
    }
}

fn set_anomalies() -> Vec<Anomaly> {
    let mut anomalies: Vec<Anomaly> = Vec::new();
    let c = (fastrand::f64() * WIDTH as f64 * HEIGHT as f64) as u64;

    for _i in 0..c {
        let x = (fastrand::f64() * 16f64) as u16;
        let y = (fastrand::f64() * 16f64) as u16;

        anomalies.push(Anomaly {
            pos: Position { x, y },
            strength: MAX_DAMAGE * (0.35 + 0.65 * fastrand::f64()),
            annoyance_factor: 0.0,
            aggressiveness: fastrand::f64(),
        });
    }
    anomalies
}

fn propagate_noise(shriekers: &[Shriekers], k: &mut Vec<Vec<Sector>>) {
    for shrieker in shriekers {
        let x = shrieker.pos.x as usize;
        let y = shrieker.pos.y as usize;

        if x >= WIDTH as usize || y >= HEIGHT as usize {
            continue;
        }

        k[y][x].shriekers = true;
        k[y][x].noise_value += shrieker.noise_value as f64;

        let mut visited: HashSet<u16> = HashSet::new();
        visited.insert(((x << 4) | y) as u16);

        let mut q: VecDeque<Position> = VecDeque::new();
        q.push_back(Position {
            x: x as u16,
            y: y as u16,
        });

        while let Some(pos) = q.pop_front() {
            for p in get_neighbours(&pos) {
                let px = p.x as usize;
                let py = p.y as usize;

                if px >= WIDTH as usize || py >= HEIGHT as usize {
                    continue;
                }

                let uid = (p.x << 4) | p.y;
                if !visited.insert(uid) {
                    continue;
                }

                k[py][px].noise_value +=
                    NOISE_DECAY.powf(distance_squared(&shrieker.pos, &p))
                        * shrieker.noise_value as f64;

                q.push_back(p);
            }
        }
    }
}

fn build_electric_network(k: &mut Vec<Vec<Sector>>, generators: Vec<Position>) {
    let mut dist: Vec<Vec<u64>> = vec![vec![u64::MAX; WIDTH as usize]; HEIGHT as usize];
    let mut q: VecDeque<Position> = VecDeque::new();

    for generator in &generators {
        let x = generator.x as usize;
        let y = generator.y as usize;

        dist[y][x] = 0;
        k[y][x].electricity_supplier = generator.clone();
        q.push_back(generator.clone());
    }

    while let Some(pos) = q.pop_front() {
        let x = pos.x as usize;
        let y = pos.y as usize;
        let current_dist = dist[y][x];

        for p in get_neighbours(&pos) {
            let px = p.x as usize;
            let py = p.y as usize;

            if px >= WIDTH as usize || py >= HEIGHT as usize {
                continue;
            }

            let new_dist = current_dist + 1;
            if new_dist < dist[py][px] {
                dist[py][px] = new_dist;
                k[py][px].electricity_supplier = pos.clone();
                q.push_back(p);
            }
        }
    }
}

fn set_generators(k: &mut Vec<Vec<Sector>>, k1: Vec<Vec<u16>>) -> Vec<Position> {
    let mut is_assigned_generator = false;
    let mut generators: Vec<Position> = Vec::new();

    for i in 0..HEIGHT {
        let mut z: Vec<Sector> = Vec::new();

        for j in 0..WIDTH {
            let prob = fastrand::f64();

            if i == MAIN_ROOM_Y && j == MAIN_ROOM_X {
                z.push(Sector::new(j, i, Type::MAIN_ROOM, k1[i as usize][j as usize]));
            } else if prob <= GENERATOR_SPAWN_PROBABILITY {
                z.push(Sector::new(j, i, Type::GENERATOR, k1[i as usize][j as usize]));
                generators.push(Position { x: j, y: i });
                is_assigned_generator = true;
            } else {
                z.push(Sector::new(j, i, Type::FREE, k1[i as usize][j as usize]));
            }
        }

        k.push(z);
    }

    if !is_assigned_generator {
        k[5][12] = Sector::new(12, 5, Type::GENERATOR, k1[5][12]);
        generators.push(Position { x: 12, y: 5 });
    }
    generators
}