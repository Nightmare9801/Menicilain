struct Floor {
    sectors: Vec<Vec<Sector>>,
}

impl Floor {
    pub fn init(&mut self, shriekers: &[Shriekers]) {
        let mut k: Vec<Vec<Sector>> = Vec::new();

        let mut is_assigned_generator = false;

        let mut generators : Vec<Position> = Vec::new();

        let mut qw = FastRng::new();

        for i in 0..WIDTH {
            let mut z: Vec<Sector> = Vec::new();

            for j in 0..HEIGHT {
                let prob = qw.range_f64(0.0, 1.0);
                if (prob <= GENERATOR_SPAWN_PROBABILITY) {
                    z.push(Sector::new(i, j, Type::GENERATOR));
                    generators.push(Position{x : i, y : i});
                    is_assigned_generator = true;
                } else {
                    z.push(Sector::new(i, j, Type::FREE));
                }
            }

            k.push(z);
        }

        if !is_assigned_generator {
            k[12][23] = Sector::new(12, 23, Type::GENERATOR);
            generators.push(Position{x : 12, y : 23});
        }

        let mut dist : Vec<Vec<u64>> = vec![vec![99999; HEIGHT as usize]; WIDTH as usize];;

        for generator in generators {
            let mut q : VecDeque<Position> = VecDeque::new();

            q.push_back(generator);

            while q.len() != 0 {
                let n = get_neighbours(q.pop_front().unwrap());

                let mut prev = generator;

                for p in n {
                    let d = distance_squared(&generator, &p) as u64;
                    let posx = p.x as usize;
                    let posy = p.y as usize;

                    if dist[posx][posy] >= d {
                        dist[posx][posy] = d;
                        k[posx][posy].electricity_supplier = pos;
                        q.push_back(p);
                    }

                }
            }
        }

        for shrieker in shriekers {
            let x = shrieker.pos.x as usize;
            let y = shrieker.pos.y as usize;

            if x < WIDTH as usize && y < HEIGHT as usize {
                k[x][y].shriekers = true;
                k[x][y].noiseValue = shrieker.noiseValue as f64;

                let mut visited: HashSet<u16> = HashSet::new();
                visited.insert(((x << 6) | y) as u16);
                let mut q : VecDeque<Position> = VecDeque::new();

                q.push_back(Position { x : x as u16, y : y as u16});

                while q.len() != 0 {
                    let t = get_neighbours(q.pop_front().unwrap());

                    for p in t {
                        let px = p.x as usize;
                        let py = p.y as usize;

                        let uid = (p.x << 6) | p.y;

                        // Skip already visited sectors
                        if !visited.insert(uid) {
                            continue;
                        }
                        k[px][py].noiseValue += NOISE_DECAY.powf(distance_squared(&shrieker.pos, &p)) * shrieker.noiseValue as f64;

                        q.push_back(p);
                    }
                }
            }
        }

        self.sectors = k;
    }
}