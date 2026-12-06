pub struct FastRng {
    state: u64,
}

impl FastRng {

    pub fn new() -> Self {
        Self { state: 1534536 }
    }
    /// Creates an RNG with a fixed seed (completely deterministic across all hardware).
    pub const fn with_seed(seed: u64) -> Self {
        // SplitMix64 scramble so simple seeds like 0, 1, or 42 work cleanly
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Self { state: z ^ (z >> 31) }
    }

    /// Creates an RNG seeded from the stack memory address (no OS clock needed).
    pub fn from_stack_address() -> Self {
        let dummy = 0u8;
        let addr = &dummy as *const u8 as usize as u64;
        Self::with_seed(addr)
    }

    /// Generates a raw 64-bit unsigned integer via WyRand.
    #[inline(always)]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0xa076_1d64_78bd_642f);
        let t = (self.state as u128).wrapping_mul((self.state ^ 0xe703_7ed1_a0b4_28db) as u128);
        ((t >> 64) ^ t) as u64
    }

    /// Generates an `f64` in [0.0, 1.0).
    #[inline(always)]
    pub fn f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / ((1u64 << 53) as f64);
        ((self.next_u64() >> 11) as f64) * SCALE
    }

    /// Generates an `f32` in [0.0, 1.0).
    #[inline(always)]
    pub fn f32(&mut self) -> f32 {
        const SCALE: f32 = 1.0 / ((1u32 << 24) as f32);
        (((self.next_u64() >> 40) as u32) as f32) * SCALE
    }

    /// Generates an `f64` in [min, max).
    #[inline(always)]
    pub fn range_f64(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.f64()
    }
}