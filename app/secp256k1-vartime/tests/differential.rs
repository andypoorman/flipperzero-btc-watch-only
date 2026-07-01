//! Differential tests against independent implementations.
//!
//! - Curve ops vs `k256` (RustCrypto, an unrelated secp256k1 implementation).
//! - Field ops vs `num-bigint` (generic big-integer arithmetic mod p).
//!
//! All randomness comes from a splitmix64 PRNG with a FIXED seed so every
//! run tests the exact same inputs (reproducibility over coverage churn).
//! A failure here is a potential wrong-address bug: report it, do not
//! "fix" the implementation to make the test pass.

use num_bigint::BigUint;
use num_traits::One;

use k256::elliptic_curve::PrimeField;
use k256::elliptic_curve::group::Group;
use k256::elliptic_curve::sec1::ToEncodedPoint;
use k256::{ProjectivePoint, Scalar};

use secp256k1_vartime::curve;
use secp256k1_vartime::field::Fe;

// ---------------------------------------------------------------------------
// Deterministic PRNG: splitmix64 with a fixed literal seed.
// ---------------------------------------------------------------------------

struct SplitMix64(u64);

impl SplitMix64 {
    fn new() -> Self {
        // Fixed seed: reproducibility matters more than input variety.
        SplitMix64(0x5ec2_56c1_dead_beef_u64)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn bytes32(&mut self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for chunk in out.chunks_exact_mut(8) {
            chunk.copy_from_slice(&self.next_u64().to_be_bytes());
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Helpers.
// ---------------------------------------------------------------------------

fn hex32(s: &str) -> [u8; 32] {
    assert_eq!(s.len(), 64);
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
    }
    out
}

/// secp256k1 group order n, big-endian.
const N_HEX: &str = "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141";
/// Field prime p, big-endian.
const P_HEX: &str = "fffffffffffffffffffffffffffffffffffffffffffffffffffffffefffffc2f";

fn p_big() -> BigUint {
    BigUint::from_bytes_be(&hex32(P_HEX))
}

fn n_big() -> BigUint {
    BigUint::from_bytes_be(&hex32(N_HEX))
}

fn big_to_bytes32(v: &BigUint) -> [u8; 32] {
    let bytes = v.to_bytes_be();
    assert!(bytes.len() <= 32);
    let mut out = [0u8; 32];
    out[32 - bytes.len()..].copy_from_slice(&bytes);
    out
}

fn fe_big(fe: &Fe) -> BigUint {
    BigUint::from_bytes_be(&fe.to_be_bytes())
}

/// k256 scalar from canonical big-endian bytes (None if >= n).
fn k256_scalar(bytes: &[u8; 32]) -> Option<Scalar> {
    Scalar::from_repr((*bytes).into()).into()
}

/// Rejection-sample a scalar in [1, n), validated by k256 (the independent
/// implementation), not by our own range check.
fn random_scalar(rng: &mut SplitMix64) -> ([u8; 32], Scalar) {
    loop {
        let k = rng.bytes32();
        if k == [0u8; 32] {
            continue;
        }
        if let Some(s) = k256_scalar(&k) {
            return (k, s);
        }
    }
}

/// Our compressed SEC1 encoding of a Jacobian point (None if infinity).
fn our_compressed(p: &curve::Jac) -> Option<[u8; 33]> {
    curve::to_affine(p).map(|a| curve::compress(&a))
}

/// k256 compressed SEC1 encoding (panics on identity; callers check first).
fn k256_compressed(p: &ProjectivePoint) -> [u8; 33] {
    let enc = p.to_affine().to_encoded_point(true);
    enc.as_bytes().try_into().unwrap()
}

// ---------------------------------------------------------------------------
// Curve differential vs k256.
// ---------------------------------------------------------------------------

#[test]
fn scalar_mul_generator_matches_k256() {
    let mut rng = SplitMix64::new();
    for i in 0..256 {
        let (k, s) = random_scalar(&mut rng);
        let ours = our_compressed(&curve::scalar_mul(&k, &curve::generator()))
            .expect("k in [1, n) must not hit infinity");
        let theirs = k256_compressed(&(ProjectivePoint::GENERATOR * s));
        assert_eq!(ours, theirs, "k*G mismatch, i={i}, k={}", hex::encode(k));
    }
}

#[test]
fn point_add_matches_k256_and_scalar_sum() {
    let mut rng = SplitMix64::new();
    for i in 0..128 {
        let (a, sa) = random_scalar(&mut rng);
        let (b, sb) = random_scalar(&mut rng);

        let our_sum = curve::point_add(
            &curve::scalar_mul(&a, &curve::generator()),
            &curve::scalar_mul(&b, &curve::generator()),
        );
        let k256_sum = ProjectivePoint::GENERATOR * sa + ProjectivePoint::GENERATOR * sb;

        // a + b == 0 mod n is astronomically unlikely for random inputs, but
        // handle it so a deterministic seed change cannot silently break this.
        let s_sum = sa + sb;
        if bool::from(k256_sum.is_identity()) {
            assert!(our_compressed(&our_sum).is_none(), "i={i}");
            continue;
        }
        let theirs = k256_compressed(&k256_sum);
        let ours = our_compressed(&our_sum).expect("non-identity sum");
        assert_eq!(
            ours,
            theirs,
            "aG + bG mismatch, i={i}, a={}, b={}",
            hex::encode(a),
            hex::encode(b)
        );

        // Cross-check the other way: (a + b mod n) * G, exponent added by k256.
        let sum_bytes: [u8; 32] = s_sum.to_repr().into();
        let via_scalar = our_compressed(&curve::scalar_mul(&sum_bytes, &curve::generator()))
            .expect("non-zero exponent");
        assert_eq!(via_scalar, theirs, "(a+b)G mismatch, i={i}");
    }
}

#[test]
fn doubling_branch_matches_k256() {
    let mut rng = SplitMix64::new();
    for i in 0..16 {
        let (k, s) = random_scalar(&mut rng);
        let p = curve::scalar_mul(&k, &curve::generator());
        // Equal inputs exercise the u1 == u2, s1 == s2 doubling branch in add.
        let ours = our_compressed(&curve::point_add(&p, &p)).expect("2P of small-order-free P");
        let theirs = k256_compressed(&(ProjectivePoint::GENERATOR * s).double());
        assert_eq!(ours, theirs, "P+P mismatch, i={i}, k={}", hex::encode(k));
    }
}

#[test]
fn adding_negation_yields_infinity() {
    let mut rng = SplitMix64::new();
    for _ in 0..16 {
        let (k, _) = random_scalar(&mut rng);
        let p = curve::scalar_mul(&k, &curve::generator());
        let a = curve::to_affine(&p).unwrap();
        // -P: negate y in the field.
        let neg = curve::Affine {
            x: a.x,
            y: Fe::ZERO.sub(&a.y),
        };
        let sum = curve::point_add(&p, &curve::from_affine(&neg));
        assert!(
            curve::to_affine(&sum).is_none(),
            "P + (-P) must be infinity, k={}",
            hex::encode(k)
        );
    }
}

#[test]
fn adding_infinity_returns_other_operand() {
    let mut rng = SplitMix64::new();
    let (k, _) = random_scalar(&mut rng);
    let p = curve::scalar_mul(&k, &curve::generator());
    let expected = our_compressed(&p).unwrap();

    let left = curve::point_add(&curve::INFINITY, &p);
    let right = curve::point_add(&p, &curve::INFINITY);
    assert_eq!(our_compressed(&left).unwrap(), expected);
    assert_eq!(our_compressed(&right).unwrap(), expected);

    let both = curve::point_add(&curve::INFINITY, &curve::INFINITY);
    assert!(our_compressed(&both).is_none());
}

#[test]
fn scalar_mul_zero_is_infinity() {
    let r = curve::scalar_mul(&[0u8; 32], &curve::generator());
    assert!(curve::to_affine(&r).is_none());
}

#[test]
fn scalar_mul_one_is_generator() {
    let mut one = [0u8; 32];
    one[31] = 1;
    let ours = our_compressed(&curve::scalar_mul(&one, &curve::generator())).unwrap();
    assert_eq!(ours, k256_compressed(&ProjectivePoint::GENERATOR));
}

#[test]
fn scalar_mul_two_is_double_of_generator() {
    let mut two = [0u8; 32];
    two[31] = 2;
    let ours = our_compressed(&curve::scalar_mul(&two, &curve::generator())).unwrap();
    assert_eq!(ours, k256_compressed(&ProjectivePoint::GENERATOR.double()));
}

#[test]
fn scalar_mul_n_minus_one_is_negated_generator() {
    let n_minus_1 = big_to_bytes32(&(n_big() - BigUint::one()));
    let ours = our_compressed(&curve::scalar_mul(&n_minus_1, &curve::generator())).unwrap();
    let theirs = k256_compressed(&(-ProjectivePoint::GENERATOR));
    assert_eq!(ours, theirs);
}

#[test]
fn scalar_mul_n_and_n_plus_one_behave_as_k_mod_n() {
    // n * G == infinity (group order).
    let n = hex32(N_HEX);
    assert!(curve::to_affine(&curve::scalar_mul(&n, &curve::generator())).is_none());

    // (n + 1) * G == 1 * G. Reduce n+1 mod n with num-bigint, feed the
    // reduced exponent to k256 for the reference point.
    let n_plus_1 = big_to_bytes32(&(n_big() + BigUint::one()));
    let reduced = big_to_bytes32(&(BigUint::from_bytes_be(&n_plus_1) % n_big()));
    let s = k256_scalar(&reduced).unwrap();
    let ours = our_compressed(&curve::scalar_mul(&n_plus_1, &curve::generator())).unwrap();
    assert_eq!(ours, k256_compressed(&(ProjectivePoint::GENERATOR * s)));
}

#[test]
fn scalar_ge_n_matches_k256_acceptance_at_the_boundary() {
    // The BIP32 tweak range check bip32.rs relies on: reject exactly when
    // k256's from_repr (the independent implementation) rejects.
    let n_minus_1 = big_to_bytes32(&(n_big() - BigUint::one()));
    let n = hex32(N_HEX);
    let n_plus_1 = big_to_bytes32(&(n_big() + BigUint::one()));
    assert!(!curve::scalar_ge_n(&n_minus_1));
    assert!(curve::scalar_ge_n(&n));
    assert!(curve::scalar_ge_n(&n_plus_1));
    assert!(!curve::scalar_ge_n(&[0u8; 32]));
    assert!(curve::scalar_ge_n(&[0xff; 32]));

    let mut rng = SplitMix64::new();
    for _ in 0..64 {
        let k = rng.bytes32();
        assert_eq!(
            curve::scalar_ge_n(&k),
            k256_scalar(&k).is_none(),
            "range-check disagreement, k={}",
            hex::encode(k)
        );
    }
}

#[test]
fn decompress_rejects_x_not_below_p_and_off_curve_x() {
    // x == p and x == p + 1 are not valid field-element encodings.
    let p = hex32(P_HEX);
    assert!(curve::decompress(&p, false).is_none());
    assert!(curve::decompress(&p, true).is_none());
    let p_plus_1 = big_to_bytes32(&(p_big() + BigUint::one()));
    assert!(curve::decompress(&p_plus_1, false).is_none());

    // x = 5: 5^3 + 7 is not a quadratic residue mod p (checked via Euler's
    // criterion in the field suite's helper), so no point has this x.
    let mut five = [0u8; 32];
    five[31] = 5;
    assert!(curve::decompress(&five, false).is_none());
    assert!(curve::decompress(&five, true).is_none());
}

#[test]
fn decompress_roundtrips_generated_points_with_both_parities() {
    let mut rng = SplitMix64::new();
    for i in 0..64 {
        let (k, s) = random_scalar(&mut rng);
        let a = curve::to_affine(&curve::scalar_mul(&k, &curve::generator())).unwrap();
        let ours = curve::compress(&a);
        let theirs = k256_compressed(&(ProjectivePoint::GENERATOR * s));
        assert_eq!(ours, theirs, "compressed encoding mismatch, i={i}");

        let x: [u8; 32] = ours[1..33].try_into().unwrap();
        // Requested parity must be honored exactly; the two roots are y and p-y.
        let even = curve::decompress(&x, false).unwrap();
        let odd = curve::decompress(&x, true).unwrap();
        assert!(!even.y.is_odd());
        assert!(odd.y.is_odd());
        assert_eq!(even.x.to_be_bytes(), a.x.to_be_bytes());
        assert_eq!(odd.x.to_be_bytes(), a.x.to_be_bytes());
        assert_eq!(even.y.to_be_bytes(), Fe::ZERO.sub(&odd.y).to_be_bytes());
        let same_parity = if a.y.is_odd() { &odd } else { &even };
        assert_eq!(same_parity.y.to_be_bytes(), a.y.to_be_bytes());
    }
}

// ---------------------------------------------------------------------------
// Field differential vs num-bigint.
// ---------------------------------------------------------------------------

/// Check every field op on one raw big-endian input pair against BigUint.
fn check_field_pair(a_raw: &[u8; 32], b_raw: &[u8; 32], p: &BigUint, label: &str) {
    let a = Fe::from_be_bytes(a_raw);
    let b = Fe::from_be_bytes(b_raw);
    let a_ref = BigUint::from_bytes_be(a_raw) % p;
    let b_ref = BigUint::from_bytes_be(b_raw) % p;

    // from_be_bytes canonicalization.
    assert_eq!(fe_big(&a), a_ref, "from_be_bytes(a) {label}");
    assert_eq!(fe_big(&b), b_ref, "from_be_bytes(b) {label}");

    assert_eq!(fe_big(&a.add(&b)), (&a_ref + &b_ref) % p, "add {label}");
    assert_eq!(
        fe_big(&a.sub(&b)),
        (&a_ref + p - &b_ref) % p,
        "sub a-b {label}"
    );
    assert_eq!(
        fe_big(&b.sub(&a)),
        (&b_ref + p - &a_ref) % p,
        "sub b-a {label}"
    );
    assert_eq!(fe_big(&a.mul(&b)), (&a_ref * &b_ref) % p, "mul {label}");
    assert_eq!(fe_big(&a.sqr()), (&a_ref * &a_ref) % p, "sqr {label}");

    if !a.is_zero() {
        let exp = p - BigUint::from(2u32);
        assert_eq!(fe_big(&a.inv()), a_ref.modpow(&exp, p), "inv {label}");
    }
}

#[test]
fn field_ops_match_num_bigint_on_random_and_boundary_inputs() {
    let p = p_big();
    let mut rng = SplitMix64::new();

    // Boundary raw byte inputs, including non-canonical encodings (p, p+1,
    // 2^256-1) to pin from_be_bytes reduction.
    let boundaries: Vec<[u8; 32]> = vec![
        [0u8; 32],
        big_to_bytes32(&BigUint::one()),
        big_to_bytes32(&BigUint::from(2u32)),
        big_to_bytes32(&(&p - BigUint::one())),
        hex32(P_HEX),
        big_to_bytes32(&(&p + BigUint::one())),
        [0xff; 32],
    ];
    for (i, a) in boundaries.iter().enumerate() {
        for (j, b) in boundaries.iter().enumerate() {
            check_field_pair(a, b, &p, &format!("boundary ({i},{j})"));
        }
    }

    for i in 0..2000 {
        let a = rng.bytes32();
        let b = rng.bytes32();
        check_field_pair(&a, &b, &p, &format!("random pair {i}"));
    }
}

/// Euler's criterion via num-bigint: is v (mod p) a nonzero quadratic residue?
fn is_qr(v: &BigUint, p: &BigUint) -> bool {
    let exp = (p - BigUint::one()) >> 1;
    v.modpow(&exp, p) == BigUint::one()
}

#[test]
fn field_sqrt_contract_for_squares_and_non_residues() {
    let p = p_big();
    let mut rng = SplitMix64::new();

    // Known squares: s = a^2 must have sqrt(s)^2 == s, and sqrt(s) == +/-a.
    for i in 0..64 {
        let a = Fe::from_be_bytes(&rng.bytes32());
        let s = a.sqr();
        let r = s.sqrt();
        assert_eq!(r.sqr().to_be_bytes(), s.to_be_bytes(), "sqrt(a^2)^2, i={i}");
        let neg_a = Fe::ZERO.sub(&a);
        assert!(
            r.to_be_bytes() == a.to_be_bytes() || r.to_be_bytes() == neg_a.to_be_bytes(),
            "sqrt(a^2) is not +/-a, i={i}"
        );
    }

    // Non-residues (per BigUint Euler criterion): the caller-must-verify
    // contract is that sqrt() returns garbage whose square != input.
    let mut checked = 0;
    while checked < 32 {
        let raw = rng.bytes32();
        let v = Fe::from_be_bytes(&raw);
        if v.is_zero() || is_qr(&fe_big(&v), &p) {
            continue;
        }
        let r = v.sqrt();
        assert_ne!(
            r.sqr().to_be_bytes(),
            v.to_be_bytes(),
            "sqrt of a non-residue must not verify"
        );
        checked += 1;
    }

    // And the specific non-residue the curve tests rely on: 5^3 + 7 = 132.
    let v132 = BigUint::from(132u32);
    assert!(!is_qr(&v132, &p), "132 must be a non-residue for x=5 tests");
}

// Minimal hex encoding for failure messages (no extra dev-dependency).
mod hex {
    pub fn encode(bytes: [u8; 32]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}
