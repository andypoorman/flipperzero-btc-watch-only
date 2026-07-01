//! secp256k1 base-field arithmetic (mod p = 2^256 - 2^32 - 977).
//!
//! Spike for the trezor-crypto-style secp256k1 port: a tight, no_std,
//! no-alloc field element using 32-bit limbs and native u32*u32->u64
//! multiplies (no emulated 64-bit-limb math, which is what bloats k256 on
//! the Cortex-M4). Reduction exploits the special prime form
//! 2^256 == 2^32 + 977 (mod p), i.e. 0x1_0000_03D1.
//!
//! Correctness is validated on the host against independent Python bigint
//! references (see tests). Variable-time is fine: this app only ever
//! handles public data.

/// p as little-endian 32-bit words.
const P: [u32; 8] = [
    0xffff_fc2f, 0xffff_fffe, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff,
    0xffff_ffff,
];
/// p - 2, exponent for the Fermat inverse a^(p-2).
const P_MINUS_2: [u32; 8] = [
    0xffff_fc2d, 0xffff_fffe, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff,
    0xffff_ffff,
];
/// (p + 1) / 4, exponent for the modular square root (p == 3 mod 4).
const P_PLUS_1_DIV4: [u32; 8] = [
    0xbfff_ff0c, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff,
    0x3fff_ffff,
];
/// A field element mod p, little-endian base-2^32 limbs, kept canonical (< p).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fe(pub [u32; 8]);

impl Fe {
    pub const ZERO: Fe = Fe([0; 8]);
    pub const ONE: Fe = Fe([1, 0, 0, 0, 0, 0, 0, 0]);

    pub fn from_be_bytes(b: &[u8; 32]) -> Fe {
        let mut w = [0u32; 8];
        for i in 0..8 {
            let base = 32 - 4 * (i + 1);
            w[i] = u32::from_be_bytes([b[base], b[base + 1], b[base + 2], b[base + 3]]);
        }
        let mut fe = Fe(w);
        // A raw 256-bit value can be up to 2^256-1 < 2p, so at most two subtractions.
        fe.reduce_once();
        fe.reduce_once();
        fe
    }

    pub fn to_be_bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for i in 0..8 {
            let base = 32 - 4 * (i + 1);
            out[base..base + 4].copy_from_slice(&self.0[i].to_be_bytes());
        }
        out
    }

    pub fn is_zero(&self) -> bool {
        self.0 == [0u32; 8]
    }

    pub fn is_odd(&self) -> bool {
        self.0[0] & 1 == 1
    }

    /// Subtract p once if the value is >= p.
    fn reduce_once(&mut self) {
        if ge(&self.0, &P) {
            let mut borrow = 0i64;
            for i in 0..8 {
                let v = self.0[i] as i64 - P[i] as i64 - borrow;
                if v < 0 {
                    self.0[i] = (v + (1i64 << 32)) as u32;
                    borrow = 1;
                } else {
                    self.0[i] = v as u32;
                    borrow = 0;
                }
            }
        }
    }

    pub fn add(&self, o: &Fe) -> Fe {
        let mut s = [0u32; 16];
        let mut carry = 0u64;
        for i in 0..8 {
            let v = self.0[i] as u64 + o.0[i] as u64 + carry;
            s[i] = v as u32;
            carry = v >> 32;
        }
        s[8] = carry as u32;
        reduce_wide(&s)
    }

    pub fn sub(&self, o: &Fe) -> Fe {
        let mut w = [0u32; 8];
        let mut borrow = 0i64;
        for i in 0..8 {
            let v = self.0[i] as i64 - o.0[i] as i64 - borrow;
            if v < 0 {
                w[i] = (v + (1i64 << 32)) as u32;
                borrow = 1;
            } else {
                w[i] = v as u32;
                borrow = 0;
            }
        }
        if borrow == 1 {
            // Result was negative: add p to bring it back into [0, p).
            let mut carry = 0u64;
            for i in 0..8 {
                let v = w[i] as u64 + P[i] as u64 + carry;
                w[i] = v as u32;
                carry = v >> 32;
            }
        }
        Fe(w)
    }

    pub fn mul(&self, o: &Fe) -> Fe {
        let a = &self.0;
        let b = &o.0;
        let mut prod = [0u32; 16];
        let mut acc: u128 = 0;
        for k in 0..15 {
            let istart = if k >= 7 { k - 7 } else { 0 };
            let iend = if k < 8 { k } else { 7 };
            for i in istart..=iend {
                // u32*u32 -> u64 is the native M4 UMULL; widen only to accumulate.
                acc += (a[i] as u64 * b[k - i] as u64) as u128;
            }
            prod[k] = acc as u32;
            acc >>= 32;
        }
        prod[15] = acc as u32;
        reduce_wide(&prod)
    }

    pub fn sqr(&self) -> Fe {
        self.mul(self)
    }

    fn pow(&self, exp: &[u32; 8]) -> Fe {
        let mut result = Fe::ONE;
        let mut i = 256;
        while i > 0 {
            i -= 1;
            result = result.sqr();
            if (exp[i / 32] >> (i % 32)) & 1 == 1 {
                result = result.mul(self);
            }
        }
        result
    }

    /// Multiplicative inverse via Fermat: a^(p-2) mod p. (Variable-time is fine here.)
    pub fn inv(&self) -> Fe {
        self.pow(&P_MINUS_2)
    }

    /// Modular square root candidate a^((p+1)/4). Caller must verify r*r == a.
    pub fn sqrt(&self) -> Fe {
        self.pow(&P_PLUS_1_DIV4)
    }
}

/// Big-endian compare of two little-endian word arrays: a >= b.
fn ge(a: &[u32; 8], b: &[u32; 8]) -> bool {
    for i in (0..8).rev() {
        if a[i] > b[i] {
            return true;
        }
        if a[i] < b[i] {
            return false;
        }
    }
    true
}

/// acc += src * k, starting at word offset `off`, propagating carry.
fn addmul(acc: &mut [u32; 16], src: &[u32], k: u64, off: usize) {
    let mut carry = 0u64;
    for i in 0..src.len() {
        let v = acc[off + i] as u64 + (src[i] as u64) * k + carry;
        acc[off + i] = v as u32;
        carry = v >> 32;
    }
    let mut idx = off + src.len();
    while carry != 0 {
        let v = acc[idx] as u64 + carry;
        acc[idx] = v as u32;
        carry = v >> 32;
        idx += 1;
    }
}

/// Reduce an up-to-512-bit little-endian value (16 words) mod p by folding the
/// part above 2^256 back in via 2^256 == 2^32 + 977 (mod p), then canonicalize.
fn reduce_wide(w: &[u32; 16]) -> Fe {
    let mut r = *w;
    loop {
        let mut hi_nonzero = false;
        for i in 8..16 {
            if r[i] != 0 {
                hi_nonzero = true;
                break;
            }
        }
        if !hi_nonzero {
            break;
        }
        let hi: [u32; 8] = r[8..16].try_into().unwrap();
        for i in 8..16 {
            r[i] = 0;
        }
        addmul(&mut r, &hi, 977, 0); // + hi * 977
        addmul(&mut r, &hi, 1, 1); // + hi * 2^32
    }
    let mut fe = Fe(r[0..8].try_into().unwrap());
    fe.reduce_once();
    fe.reduce_once();
    fe
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Fe {
        let s = s.trim_start_matches("0x");
        let mut b = [0u8; 32];
        let bytes = s.as_bytes();
        // right-align
        let start = 64 - bytes.len();
        for (i, c) in bytes.iter().enumerate() {
            let nyb = (*c as char).to_digit(16).unwrap() as u8;
            let pos = start + i;
            if pos % 2 == 0 {
                b[pos / 2] |= nyb << 4;
            } else {
                b[pos / 2] |= nyb;
            }
        }
        Fe::from_be_bytes(&b)
    }

    fn h(fe: &Fe) -> [u8; 32] {
        fe.to_be_bytes()
    }

    // References computed independently with Python bigints (a*b%p, etc.).
    const MUL_A: &str = "1111111122222222333333334444444455555555666666667777777788888888";
    const MUL_B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
    const MUL_R: &str = "662c2592e45067ae9d9ec28e1bc304a9d5115f895335a1a51d81a30f65a52d23";
    const SQR_R: &str = "2468ad7ba98766130eca875765432259be02482b2a1909dccccccf81c71d788";
    const INV_A: &str = "ffd6152ae1852a6341c70f583b24a7464f2f0362bd15f8728b7473c9c7244cb";

    #[test]
    fn field_mul_matches_reference() {
        assert_eq!(h(&hex(MUL_A).mul(&hex(MUL_B))), h(&hex(MUL_R)));
    }

    #[test]
    fn field_sqr_matches_reference() {
        assert_eq!(h(&hex(MUL_A).sqr()), h(&hex(SQR_R)));
    }

    #[test]
    fn field_inverse_matches_reference_and_roundtrips() {
        let a = hex(MUL_A);
        assert_eq!(h(&a.inv()), h(&hex(INV_A)));
        assert_eq!(h(&a.mul(&a.inv())), h(&Fe::ONE));
    }

    #[test]
    fn field_sqrt_recovers_root_of_a_square() {
        let a = hex(MUL_A);
        let sq = a.sqr();
        let r = sq.sqrt();
        // r is +/- a; check r*r == sq and r is a or p-a.
        assert_eq!(h(&r.sqr()), h(&sq));
        let neg = Fe::ZERO.sub(&a);
        assert!(h(&r) == h(&a) || h(&r) == h(&neg));
    }

    #[test]
    fn add_sub_roundtrip() {
        let a = hex(MUL_A);
        let b = hex(MUL_B);
        assert_eq!(h(&a.add(&b).sub(&b)), h(&a));
    }
}
