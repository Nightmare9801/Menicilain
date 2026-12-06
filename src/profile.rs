use std::collections::{HashSet, VecDeque};

const WIDTH: u16 = 64;
const HEIGHT: u16 = 64;
const NOISE_DECAY : f64 = 0.9899;
const GENERATOR_SPAWN_PROBABILITY : f64 = 0.26;

fn main() {
    // Create test shriekers
    let shriekers = vec![
        Shriekers {
            uid: 1,
            active: true,
            turn: 0,
            noiseValue: 100000,
            pos: Position { x: 10, y: 10 },
        },
        Shriekers {
            uid: 2,
            active: true,
            turn: 0,
            noiseValue: 1500,
            pos: Position { x: 30, y: 30 },
        },
        Shriekers {
            uid: 3,
            active: true,
            turn: 0,
            noiseValue: 2000,
            pos: Position { x: 50, y: 50 },
        },
    ];

    // Initialize floor
    let mut floor = Floor {
        sectors: Vec::new(),
    };

    floor.init(&shriekers);

    // Print noise values
    println!("Noise map:");

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let noise = floor.sectors[x as usize][y as usize].noiseValue;

            print!("{:8.2} ", noise);
        }
        println!();
    }

    // Print noise values at shrieker positions
    println!("\nShrieker positions:");

    for shrieker in &shriekers {
        let noise = floor.sectors[shrieker.pos.x as usize]
            [shrieker.pos.y as usize]
            .noiseValue;

        println!(
            "Shrieker {} at ({}, {}): noise = {:.2}",
            shrieker.uid,
            shrieker.pos.x,
            shrieker.pos.y,
            noise
        );
    }
}



