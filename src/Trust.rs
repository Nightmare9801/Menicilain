use crate::profile::TRUST_SHARE_THRESHOLD;

#[derive(Clone, Debug)]
pub struct Trust {
    pub(crate) ai_uid : u64,
    pub(crate) trust : f64,
}

impl Trust {
    pub fn new(ai_uid: u64, trust: f64) -> Self {
        Self {
            ai_uid,
            trust: trust.clamp(-100.0, 100.0),
        }
    }

    pub fn adjust(&mut self, delta: f64) {
        self.trust = (self.trust + delta).clamp(-100.0, 100.0);
    }

    pub fn can_share(&self) -> bool {
        self.trust >= TRUST_SHARE_THRESHOLD
    }
}