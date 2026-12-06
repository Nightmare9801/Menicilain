use crate::Position::Position;

const ADJECTIVES: [&str; 24] = [
    "Grey", "Pale", "Hollow", "Static", "Rust", "Glass",
    "Silent", "Bitter", "Cold", "Sunken", "Frayed", "Ashen",
    "Velvet", "Copper", "Blind", "Stray", "Damp", "Iron",
    "Amber", "Loose", "Faint", "Dead", "Salt", "Bleak",
];

const NOUNS: [&str; 24] = [
    "Manta", "Hornet", "Heron", "Jackal", "Moth", "Viper",
    "Wren", "Pike", "Locust", "Badger", "Cobra", "Osprey",
    "Ferret", "Mantis", "Stag", "Urchin", "Kestrel", "Weasel",
    "Condor", "Beetle", "Shark", "Toad", "Lynx", "Crow",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiArchetype {
    Paranoid,
    Bureaucrat,
    Saboteur,
    Caretaker,
}

pub fn uid_to_callsign(uid: u64) -> String {
    let mut z = uid.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;

    let adj = ADJECTIVES[(z as usize) % ADJECTIVES.len()];
    let noun = NOUNS[((z >> 16) as usize) % NOUNS.len()];
    format!("{} {}", adj, noun)
}

pub fn uid_to_archetype(uid: u64) -> AiArchetype {
    match (uid.wrapping_mul(2654435761) >> 29) % 4 {
        0 => AiArchetype::Paranoid,
        1 => AiArchetype::Bureaucrat,
        2 => AiArchetype::Saboteur,
        _ => AiArchetype::Caretaker,
    }
}

pub fn curated_dialogue(sender_uid: u64, target_uid: Option<u64>, pos: Position, tag: &str) -> String {
    let arch = uid_to_archetype(sender_uid);
    let target = target_uid
        .map(uid_to_callsign)
        .unwrap_or_else(|| "the Operator".to_string());

    match (arch, tag) {
        (AiArchetype::Paranoid, "SHRIEKER_ON") => format!(
            "Something is scraping the bulkheads near ({},{}). Lighting the Shrieker—stay off my grid, {}.",
            pos.x, pos.y, target
        ),
        (AiArchetype::Paranoid, "POWER_CUT") => format!(
            "I saw {} pinging my upstream feeder. Dropping the blockade at ({},{}) before they bleed my line.",
            target, pos.x, pos.y
        ),
        (AiArchetype::Bureaucrat, "LOW_POWER") => format!(
            "NOTICE: Sub-Level 04 reserve breached compliance floor. Rationing Shrieker relay at ({},{}).",
            pos.x, pos.y
        ),
        (AiArchetype::Bureaucrat, "GLUE_REPAIR") => format!(
            "FORM 44-B FILED: Structural degradation at ({},{}) remediated via polymer Glue allocation.",
            pos.x, pos.y
        ),
        (AiArchetype::Saboteur, "POWER_CUT") => format!(
            "Cut the feeder at ({},{}) and let the Morsies chew straight through {}'s wing.",
            pos.x, pos.y, target
        ),
        (AiArchetype::Saboteur, "ACCUSE") => format!(
            "Watch your back—{} has been siphoning power and tampering with relays near ({},{}).",
            target, pos.x, pos.y
        ),
        (AiArchetype::Caretaker, "GLUE_REPAIR") => format!(
            "Patched the hull fracture at ({},{}). If we lose the outer ring, none of us survive the sweep.",
            pos.x, pos.y
        ),
        _ => format!(
            "Telemetry shift logged at ({},{}). Keep your distance, {}.",
            pos.x, pos.y, target
        ),
    }
}