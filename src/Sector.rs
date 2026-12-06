struct Sector {
    uid : u16,
    pos: Position,
    kind: Type,
    doors: [bool; 4],
    shriekers: bool,
    noise_value: f64,
    is_electricity_supplied : bool,
    electricity_supplier : Position,

}

impl Sector {
    pub fn new(x: u16, y: u16, _type : Type) -> Self {
        let mut z = [false, false, false, false];

        let uid = (x << 6) | y;

        if x == 0 {
            z[1] = true;
        }

        if x == WIDTH - 1 {
            z[3] = true;
        }

        if y == 0 {
            z[0] = true;
        }

        if y == HEIGHT - 1 {
            z[2] = true;
        }

        Self {
            uid,
            pos: Position { x, y },
            kind: _type,
            doors: z,
            shriekers: false,
            noise_value: 0.0,
            is_electricity_supplied : false,
            electricity_supplier : Position { x : 0, y : 0 },
        }
    }
}