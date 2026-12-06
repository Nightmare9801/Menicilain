#[derive(Clone)]
struct Position {
    x: u16,
    y: u16,
}

pub fn get_neighbours(pos : Position) -> Vec<Position> {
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