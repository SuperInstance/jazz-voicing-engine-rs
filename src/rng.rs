//! A bit-exact reimplementation of CPython's `random.Random` (Mersenne
//! Twister MT19937 with Python's integer seeding), so the seeded comping and
//! walking-bass generators produce the *same* sequences as the Python
//! original, which seeds `random.Random(42)` in both places.
//!
//! Only the operations the original uses are provided: [`PythonRng::random`]
//! (float in `[0, 1)`), [`PythonRng::randint`] (inclusive), and
//! [`PythonRng::choice_index`].

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_b0df;
const UPPER_MASK: u32 = 0x8000_0000;
const LOWER_MASK: u32 = 0x7fff_ffff;

/// CPython-compatible seeded RNG.
#[derive(Clone, Debug)]
pub struct PythonRng {
    mt: [u32; N],
    index: usize,
}

impl PythonRng {
    /// Seed exactly as CPython does for a non-negative `int` seed
    /// (`init_by_array` over the little-endian 32-bit chunks of the seed).
    pub fn new(seed: u64) -> Self {
        let mut key = Vec::new();
        let mut s = seed;
        if s == 0 {
            key.push(0);
        }
        while s > 0 {
            key.push((s & 0xffff_ffff) as u32);
            s >>= 32;
        }
        let mut rng = PythonRng {
            mt: [0; N],
            index: N,
        };
        rng.init_genrand(19_650_218);
        // init_by_array
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = N.max(key.len());
        while k > 0 {
            rng.mt[i] = (rng.mt[i]
                ^ ((rng.mt[i - 1] ^ (rng.mt[i - 1] >> 30)).wrapping_mul(1_664_525)))
            .wrapping_add(key[j])
            .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                rng.mt[0] = rng.mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        let mut k = N - 1;
        while k > 0 {
            rng.mt[i] = (rng.mt[i]
                ^ ((rng.mt[i - 1] ^ (rng.mt[i - 1] >> 30)).wrapping_mul(1_566_083_941)))
            .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                rng.mt[0] = rng.mt[N - 1];
                i = 1;
            }
            k -= 1;
        }
        rng.mt[0] = 0x8000_0000;
        rng.index = N;
        rng
    }

    fn init_genrand(&mut self, seed: u32) {
        self.mt[0] = seed;
        for i in 1..N {
            self.mt[i] = 1_812_433_253u32
                .wrapping_mul(self.mt[i - 1] ^ (self.mt[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        self.index = N;
    }

    /// Next raw 32-bit MT19937 output (`genrand_uint32`).
    pub fn next_u32(&mut self) -> u32 {
        if self.index >= N {
            // Twist.
            for i in 0..N {
                let y = (self.mt[i] & UPPER_MASK) | (self.mt[(i + 1) % N] & LOWER_MASK);
                let mut x = self.mt[(i + M) % N] ^ (y >> 1);
                if y & 1 != 0 {
                    x ^= MATRIX_A;
                }
                self.mt[i] = x;
            }
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        // Tempering.
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    /// `getrandbits(k)` for `k <= 32`.
    pub fn getrandbits(&mut self, k: u32) -> u32 {
        debug_assert!(k <= 32);
        if k == 0 {
            return 0;
        }
        self.next_u32() >> (32 - k)
    }

    /// CPython `_randbelow(n)`: uniform in `[0, n)`.
    pub fn randbelow(&mut self, n: u32) -> u32 {
        assert!(n > 0);
        let k = 32 - n.leading_zeros(); // n.bit_length()
        let mut r = self.getrandbits(k);
        while r >= n {
            r = self.getrandbits(k);
        }
        r
    }

    /// CPython `random()`: float in `[0.0, 1.0)` with 53-bit resolution.
    pub fn random(&mut self) -> f64 {
        let a = (self.next_u32() >> 5) as f64;
        let b = (self.next_u32() >> 6) as f64;
        (a * 67_108_864.0 + b) * (1.0 / 9_007_199_254_740_992.0)
    }

    /// CPython `randint(a, b)`: inclusive on both ends.
    pub fn randint(&mut self, a: i64, b: i64) -> i64 {
        a + self.randbelow((b - a + 1) as u32) as i64
    }

    /// CPython `choice(seq)`: returns the chosen index.
    pub fn choice_index(&mut self, len: usize) -> usize {
        self.randbelow(len as u32) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_cpython_seed_42() {
        // Well-known CPython values for random.Random(42).
        let mut rng = PythonRng::new(42);
        assert!((rng.random() - 0.639_426_798_457_883_7).abs() < 1e-15);
        assert!((rng.random() - 0.025_010_755_222_666_936).abs() < 1e-15);
        assert!((rng.random() - 0.275_029_318_369_119_26).abs() < 1e-15);

        let mut rng = PythonRng::new(42);
        assert_eq!(rng.randint(1, 100), 82);
    }
}
