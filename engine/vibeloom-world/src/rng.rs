//! SplitMix64：单 u64 状态，位置即完整状态，纳入快照可精确回退（DH-05）。
//! wrapping_* 是算法本身的模 2^64 语义，与"求值禁 wrap"不冲突（docs/22 §10）。
use crate::codec::LeU64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitMix64 {
    pub state: LeU64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: LeU64::new(seed) }
    }
    pub const fn from_state(state: u64) -> Self {
        Self { state: LeU64::new(state) }
    }
    pub fn next_u64(&mut self) -> u64 {
        let s = self.state.value().wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.state = LeU64::new(s);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splitmix64_known_values() {
        // 标准 SplitMix64 从 seed=0 的前两个输出（Python 独立复核）
        let mut r = SplitMix64::new(0);
        assert_eq!(r.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(r.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(r.state.value(), 0x3C6E_F372_FE94_F82A);
    }
    #[test]
    fn save_restore_exact() {
        let mut a = SplitMix64::new(12345);
        let seq1: Vec<u64> = (0..10).map(|_| a.next_u64()).collect();
        let mut b = SplitMix64::from_state(a.state.value());
        let seq2: Vec<u64> = (0..10).map(|_| b.next_u64()).collect();
        let mut c = SplitMix64::new(12345);
        let full: Vec<u64> = (0..20).map(|_| c.next_u64()).collect();
        assert_eq!(seq1, full[0..10]);
        assert_eq!(seq2, full[10..20]);
    }
}
