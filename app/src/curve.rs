//! secp256k1 point arithmetic (Jacobian coordinates), pubkey-only.
//!
//! Spike for the trezor-crypto-style port: table-free scalar multiplication
//! (double-and-add) so there is no ~36 KB base-point table to blow the
//! Flipper's RAM budget. Validated on the host against independent Python
//! references for k*G and for CKDpub (c*G + parent).
//!
//! Variable-time double-and-add is acceptable: all inputs are public.

use crate::field::Fe;

/// secp256k1 generator, big-endian.
const GX: [u8; 32] = [
    0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce, 0x87, 0x0b, 0x07,
    0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81, 0x5b, 0x16, 0xf8, 0x17, 0x98,
];
const GY: [u8; 32] = [
    0x48, 0x3a, 0xda, 0x77, 0x26, 0xa3, 0xc4, 0x65, 0x5d, 0xa4, 0xfb, 0xfc, 0x0e, 0x11, 0x08, 0xa8,
    0xfd, 0x17, 0xb4, 0x48, 0xa6, 0x85, 0x54, 0x19, 0x9c, 0x47, 0xd0, 0x8f, 0xfb, 0x10, 0xd4, 0xb8,
];

/// A point in Jacobian coordinates; affine = (X/Z^2, Y/Z^3). Z == 0 is infinity.
#[derive(Clone, Copy)]
pub struct Jac {
    x: Fe,
    y: Fe,
    z: Fe,
}

/// An affine point (x, y). Only ever holds valid on-curve points here.
#[derive(Clone, Copy)]
pub struct Affine {
    pub x: Fe,
    pub y: Fe,
}

pub const INFINITY: Jac = Jac {
    x: Fe::ONE,
    y: Fe::ONE,
    z: Fe::ZERO,
};

pub fn generator() -> Jac {
    Jac {
        x: Fe::from_be_bytes(&GX),
        y: Fe::from_be_bytes(&GY),
        z: Fe::ONE,
    }
}

pub fn from_affine(a: &Affine) -> Jac {
    Jac {
        x: a.x,
        y: a.y,
        z: Fe::ONE,
    }
}

fn dbl2(a: &Fe) -> Fe {
    a.add(a)
}

/// Point doubling (dbl-2009-l, a = 0).
fn double(p: &Jac) -> Jac {
    if p.z.is_zero() || p.y.is_zero() {
        return INFINITY;
    }
    let a = p.x.sqr();
    let b = p.y.sqr();
    let c = b.sqr();
    let d = {
        let t = p.x.add(&b).sqr().sub(&a).sub(&c);
        dbl2(&t)
    };
    let e = a.add(&a).add(&a);
    let f = e.sqr();
    let x3 = f.sub(&d).sub(&d);
    let c8 = dbl2(&dbl2(&dbl2(&c)));
    let y3 = e.mul(&d.sub(&x3)).sub(&c8);
    let z3 = dbl2(&p.y.mul(&p.z));
    Jac {
        x: x3,
        y: y3,
        z: z3,
    }
}

/// Point addition (add-2007-bl); handles infinity, equal and inverse cases.
fn add(p: &Jac, q: &Jac) -> Jac {
    if p.z.is_zero() {
        return *q;
    }
    if q.z.is_zero() {
        return *p;
    }
    let z1z1 = p.z.sqr();
    let z2z2 = q.z.sqr();
    let u1 = p.x.mul(&z2z2);
    let u2 = q.x.mul(&z1z1);
    let s1 = p.y.mul(&q.z).mul(&z2z2);
    let s2 = q.y.mul(&p.z).mul(&z1z1);
    if u1 == u2 {
        if s1 == s2 {
            return double(p);
        }
        return INFINITY;
    }
    let h = u2.sub(&u1);
    let i = dbl2(&h).sqr();
    let j = h.mul(&i);
    let r = dbl2(&s2.sub(&s1));
    let v = u1.mul(&i);
    let x3 = r.sqr().sub(&j).sub(&v).sub(&v);
    let y3 = r.mul(&v.sub(&x3)).sub(&dbl2(&s1.mul(&j)));
    let z3 = p.z.add(&q.z).sqr().sub(&z1z1).sub(&z2z2).mul(&h);
    Jac {
        x: x3,
        y: y3,
        z: z3,
    }
}

/// Table-free scalar multiplication, `k` big-endian. Double-and-add, MSB first.
pub fn scalar_mul(k: &[u8; 32], p: &Jac) -> Jac {
    let mut r = INFINITY;
    for byte in k.iter() {
        for bit in (0..8).rev() {
            r = double(&r);
            if (byte >> bit) & 1 == 1 {
                r = add(&r, p);
            }
        }
    }
    r
}

pub fn point_add(p: &Jac, q: &Jac) -> Jac {
    add(p, q)
}

pub fn to_affine(p: &Jac) -> Option<Affine> {
    if p.z.is_zero() {
        return None;
    }
    let zinv = p.z.inv();
    let zinv2 = zinv.sqr();
    let zinv3 = zinv2.mul(&zinv);
    Some(Affine {
        x: p.x.mul(&zinv2),
        y: p.y.mul(&zinv3),
    })
}

/// secp256k1 group order n, little-endian words.
const N: [u32; 8] = [
    0xd036_4141, 0xbfd2_5e8c, 0xaf48_a03b, 0xbaae_dce6, 0xffff_fffe, 0xffff_ffff, 0xffff_ffff,
    0xffff_ffff,
];
/// p, little-endian words.
const P_WORDS: [u32; 8] = [
    0xffff_fc2f, 0xffff_fffe, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff,
    0xffff_ffff,
];

fn to_words_le(b: &[u8; 32]) -> [u32; 8] {
    let mut w = [0u32; 8];
    for i in 0..8 {
        let base = 32 - 4 * (i + 1);
        w[i] = u32::from_be_bytes([b[base], b[base + 1], b[base + 2], b[base + 3]]);
    }
    w
}

fn geq(a: &[u32; 8], m: &[u32; 8]) -> bool {
    for i in (0..8).rev() {
        if a[i] > m[i] {
            return true;
        }
        if a[i] < m[i] {
            return false;
        }
    }
    true
}

/// True if the big-endian 32-byte scalar is >= the group order n (BIP32 rejects
/// such an I_L). Matches k256's `Scalar::from_repr` range check.
pub fn scalar_ge_n(b: &[u8; 32]) -> bool {
    geq(&to_words_le(b), &N)
}

/// Recovers a full point from a compressed x-coordinate and y parity, verifying
/// x < p and that x is actually on the curve. Returns None otherwise.
pub fn decompress(x: &[u8; 32], y_is_odd: bool) -> Option<Affine> {
    if geq(&to_words_le(x), &P_WORDS) {
        return None; // x not a valid field element
    }
    let xf = Fe::from_be_bytes(x);
    let rhs = xf.sqr().mul(&xf).add(&Fe([7, 0, 0, 0, 0, 0, 0, 0])); // x^3 + 7
    let mut y = rhs.sqrt();
    if y.sqr() != rhs {
        return None; // x is not on the curve
    }
    if y.is_odd() != y_is_odd {
        y = Fe::ZERO.sub(&y);
    }
    Some(Affine { x: xf, y })
}

/// SEC1 compressed encoding: 0x02/0x03 (by y parity) || x (32 bytes).
pub fn compress(a: &Affine) -> [u8; 33] {
    let mut out = [0u8; 33];
    out[0] = if a.y.is_odd() { 0x03 } else { 0x02 };
    out[1..33].copy_from_slice(&a.x.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(hex: &str) -> [u8; 32] {
        let hex = hex.trim_start_matches("0x");
        let mut b = [0u8; 32];
        let bytes = hex.as_bytes();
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
        b
    }

    fn fe(hex: &str) -> Fe {
        Fe::from_be_bytes(&scalar(hex))
    }

    fn assert_kg(k: &str, x: &str, y: &str) {
        let a = to_affine(&scalar_mul(&scalar(k), &generator())).unwrap();
        assert_eq!(a.x.to_be_bytes(), fe(x).to_be_bytes(), "x mismatch for k={k}");
        assert_eq!(a.y.to_be_bytes(), fe(y).to_be_bytes(), "y mismatch for k={k}");
    }

    #[test]
    fn scalar_mul_of_generator_matches_references() {
        assert_kg(
            "1",
            "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
            "483ada7726a3c4655da4fbfc0e1108a8fd17b448a68554199c47d08ffb10d4b8",
        );
        assert_kg(
            "2",
            "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5",
            "1ae168fea63dc339a3c58419466ceaeef7f632653266d0e1236431a950cfe52a",
        );
        assert_kg(
            "3",
            "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9",
            "388f7b0f632de8140fe337e62a37f3566500a99934c2231b6cb9fd7584b8e672",
        );
        assert_kg(
            "7",
            "5cbdf0646e5db4eaa398f365f2ea7a0e3d419b7e0330e39ce92bddedcac4f9bc",
            "6aebca40ba255960a3178d6d861a54dba813d0b813fde7b5a5082628087264da",
        );
        assert_kg(
            "deadbeef",
            "76d2fdf1302d1fa9556f4df94ec84cefba6d482e54f47c6c2a238c1baa560f0e",
            "b754ac7e7a3e09c44184cb451a4f5fb557f32053eb015dffebb655b5cfd54d8a",
        );
        assert_kg(
            "1234567890abcdef1122334455667788",
            "9c4840068c8dafab68add3fd9a69c807da90155338e3ce936ea998f04c7ae980",
            "6f7f39d2a90ac6c9857c13a7dc73859c2279de0d72243f765bdfd9c9651f09d0",
        );
    }

    #[test]
    fn compress_decompress_roundtrip_for_k_times_g() {
        for k in ["1", "2", "deadbeef", "1234567890abcdef1122334455667788"] {
            let a = to_affine(&scalar_mul(&scalar(k), &generator())).unwrap();
            let comp = compress(&a);
            let back = decompress(&comp[1..33].try_into().unwrap(), comp[0] == 0x03).unwrap();
            assert_eq!(back.x.to_be_bytes(), a.x.to_be_bytes());
            assert_eq!(back.y.to_be_bytes(), a.y.to_be_bytes());
        }
    }

    #[test]
    fn decompress_rejects_off_curve_x() {
        // x = 5 is not a valid secp256k1 x (5^3 + 7 is not a QR mod p).
        let mut x = [0u8; 32];
        x[31] = 5;
        assert!(decompress(&x, false).is_none());
    }

    // Exercises exactly the CKDpub primitive: child = c*G + parent_point.
    #[test]
    fn ckdpub_style_c_times_g_plus_parent() {
        let c = scalar("abcdef00112233445566778899aabbccddeeff00112233445566778899aabbcc");
        let parent = scalar_mul(&scalar("5"), &generator());
        let child = to_affine(&point_add(&scalar_mul(&c, &generator()), &parent)).unwrap();
        assert_eq!(
            child.x.to_be_bytes(),
            fe("07e15374504f7ed1135b4cf81f1b2a8f5ac7ed684867d0c9897ef5685a675c72").to_be_bytes()
        );
        assert_eq!(
            child.y.to_be_bytes(),
            fe("5ddc7fecae5969c08460987fb7c08a5697e84a57df547cb86e96042c8c7f82ca").to_be_bytes()
        );
    }
}
