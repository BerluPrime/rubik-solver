//! Mélanges aléatoires (sans dépendance externe).

use crate::moves::{Face, Move};

/// Petit générateur pseudo-aléatoire xorshift64*, reproductible à partir d'une graine.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // splitmix64 pour étaler les petites graines
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }

    pub fn from_time() -> Rng {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(42);
        Rng::new(nanos)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// Mélange de `len` mouvements, sans répéter une face ni faire `R L R`.
pub fn random_scramble(rng: &mut Rng, len: usize) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(len);
    while out.len() < len {
        let face = Face::ALL[rng.below(6)];
        let n = out.len();
        if n >= 1 && out[n - 1].face == face {
            continue;
        }
        if n >= 2 && out[n - 1].face == face.opposite() && out[n - 2].face == face {
            continue;
        }
        out.push(Move::new(face, rng.below(3) as u8 + 1));
    }
    out
}
