use crate::Position::Position;

pub struct Anomaly {
    pub(crate) pos : Position,
    pub(crate) strength : f64,
    pub(crate) annoyance_factor : f64,
    pub(crate) aggressiveness : f64
}