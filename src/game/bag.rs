//! 7-bag randomizer (design_spec §6).

use super::piece::PieceKind;
use std::collections::VecDeque;

/// xorshift64* PRNG.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in 0..n
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// Maximum NEXT pieces that can be shown (design_spec §26).
pub const MAX_PREVIEW: usize = 6;

#[derive(Clone, Debug)]
pub struct Bag {
    rng: Rng,
    queue: VecDeque<PieceKind>,
}

impl Bag {
    pub fn new(seed: u64) -> Bag {
        let mut bag = Bag {
            rng: Rng::new(seed),
            queue: VecDeque::new(),
        };
        bag.refill();
        bag
    }

    fn refill(&mut self) {
        while self.queue.len() <= MAX_PREVIEW {
            let mut set = PieceKind::ALL;
            for i in (1..set.len()).rev() {
                let j = self.rng.below(i + 1);
                set.swap(i, j);
            }
            self.queue.extend(set);
        }
    }

    pub fn next(&mut self) -> PieceKind {
        let k = self.queue.pop_front().expect("bag queue never empty");
        self.refill();
        k
    }

    pub fn preview(&self) -> impl Iterator<Item = PieceKind> + '_ {
        self.queue.iter().copied().take(MAX_PREVIEW)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    // T01
    #[test]
    fn every_seven_contains_all_kinds() {
        let mut bag = Bag::new(12345);
        for _ in 0..50 {
            let set: HashSet<_> = (0..7).map(|_| bag.next()).collect();
            assert_eq!(set.len(), 7);
        }
    }

    #[test]
    fn preview_has_max() {
        let bag = Bag::new(1);
        assert_eq!(bag.preview().count(), MAX_PREVIEW);
    }
}
