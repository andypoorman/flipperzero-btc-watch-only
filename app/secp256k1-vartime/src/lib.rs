//! **VARIABLE-TIME secp256k1 — never use with private keys, signing, or any
//! secret scalar; timing side channels WILL leak secrets.**
//!
//! A tiny, no_std, no-alloc secp256k1 port for public-key-only workloads
//! (this repo uses it exclusively for BIP32 public derivation from xpubs).
//! It is a Rust port of the trezor-crypto approach
//! (MIT, (c) 2013 Tomas Dzetkulic & Pavol Rusnak).
//!
//! # SHORTCOMINGS / safety
//!
//! - **Variable-time by design.** Every code path (field ops, double-and-add,
//!   comparisons) branches on the data it processes. Feeding it a secret
//!   scalar or coordinate leaks that secret through timing. Public data only.
//! - **Unaudited hand-ported arithmetic.** Validated against spec vectors and
//!   differential tests (see `tests/differential.rs`), but no third-party
//!   audit.
//! - **Minimal API.** decompress/compress, point add, scalar mul, and the
//!   `>= n` range check. No ECDSA, no signing, no scalar-field arithmetic
//!   beyond that check.
//! - **Table-free double-and-add**, optimized for code size and RAM
//!   (Flipper Zero / Cortex-M4), not throughput.
//! - **`Fe` exposes raw limbs** (`pub [u32; 8]`) with an invariant the caller
//!   must uphold: canonical, i.e. `< p`.

#![no_std]

pub mod curve;
pub mod field;
