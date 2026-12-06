use dioxus::html::RtExtension;

use crate::{Direction::Direction, profile::{HEIGHT, WIDTH}};

#[derive(Clone, PartialEq, Debug)]
pub struct Position {
    pub x: u16,
    pub y: u16,
}

pub fn get_neighbours(pos : &Position) -> Vec<Position> {
    let indices  = [-1, 0, 1];

    let mut k : Vec<Position> = Vec::new();

    for i in indices {
        for j in indices {
            if i == 0 && j == 0 {
                continue;
            } else if pos.x as i16 + i < 0 || pos.y as i16 + j < 0 {
                    continue;
            } else {
                let z = Position { x: (pos.x as i16 + i) as u16, y: (pos.y as i16 + j) as u16 };
                if is_valid(&z) {
                    k.push(z);
                }
            }
        }
    }

    k
}

pub fn is_valid(pos : &Position) -> bool {
    pos.x < WIDTH && pos.y < HEIGHT && pos.x >= 0 && pos.y >= 0
}

pub fn distance_squared(pos1 : &Position, pos2 : &Position) -> f64 {
    let f1 = (pos1.x as f64 - pos2.x as f64);
    let f2 = (pos1.y as f64 - pos2.y as f64);

    f1 * f1 + f2 * f2
}

pub fn neighbour_position(
    pos: &Position,
    dir: Direction,
) -> Option<Position> {
    let (x, y) = match dir {
        Direction::NORTH => (pos.x as i32, pos.y as i32 - 1),
        Direction::WEST  => (pos.x as i32 - 1, pos.y as i32),
        Direction::SOUTH => (pos.x as i32, pos.y as i32 + 1),
        Direction::EAST  => (pos.x as i32 + 1, pos.y as i32),
    };

    if x < 0 || y < 0 || x >= WIDTH as i32 || y >= HEIGHT as i32 {
        None
    } else {
        Some(Position {
            x: x as u16,
            y: y as u16,
        })
    }
}

pub fn get_neighbours_without_diagonals(pos: &Position) -> Vec<Position> {
    const OFFSETS: [(i16, i16); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    let mut neighbours = Vec::with_capacity(4);

    for (dx, dy) in OFFSETS {
        if let (Some(x), Some(y)) = (
            pos.x.checked_add_signed(dx),
            pos.y.checked_add_signed(dy),
        ) {
            let candidate = Position { x, y };
            if is_valid(&candidate) {
                neighbours.push(candidate);
            }
        }
    }

    neighbours
}

pub fn get_direction_adjacent(root: &Position, target: &Position) -> Direction {
    let dx = target.x as i32 - root.x as i32;
    let dy = target.y as i32 - root.y as i32;

    match (dx, dy) {
        (0, -1) => Direction::NORTH,
        (0, 1) => Direction::SOUTH,
        (-1, 0) => Direction::WEST,
        (1, 0) => Direction::EAST,
        _ => panic!("Positions {:?} and {:?} are not orthogonally adjacent", root, target),
    }
}

pub fn is_adjacent(pos1: &Position, pos2: &Position) -> bool {
    let dx = (pos1.x as i32 - pos2.x as i32).abs();
    let dy = (pos1.y as i32 - pos2.y as i32).abs();

    dx + dy == 1
}

pub fn is_adjoining(pos1: &Position, pos2: &Position) -> bool {
    let dx = (pos1.x as i32 - pos2.x as i32).abs();
    let dy = (pos1.y as i32 - pos2.y as i32).abs();

    dx <= 1 && dy <= 1 && !(dx == 0 && dy == 0)
}