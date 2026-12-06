#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    WEST, 
    NORTH,
    EAST,
    SOUTH
}

impl Direction {
    pub fn index(self) -> usize {
        match self {
            Direction::NORTH => 1,
            Direction::WEST => 0,
            Direction::SOUTH => 3,
            Direction::EAST => 2,
        }
    }
}

pub fn opposite_direction(dir: Direction) -> Direction {
    match dir {
        Direction::NORTH => Direction::SOUTH,
        Direction::SOUTH => Direction::NORTH,
        Direction::EAST => Direction::WEST,
        Direction::WEST => Direction::EAST,
    }
}
