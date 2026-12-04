# secp256k1-vartime

**VARIABLE-TIME secp256k1 — never use with private keys, signing, or any
secret scalar; timing side channels WILL leak secrets.**

A tiny, `no_std`, no-alloc secp256k1 implementation for public-key-only
workloads. In this repo it backs BIP32 public-only child derivation
(CKDpub) from imported xpubs on the Flipper Zero.

## Why it exists

The generic pure-Rust [`k256`] crate could not be made to work on the
Flipper's Cortex-M4:

- at `opt-level = "z"` it was small enough to load but **minutes** per
  BIP32 derivation (64-bit limbs emulated on a 32-bit core);
- at `opt-level = 2` it was fast but **too big to load** (loader OOM),
  even with per-crate opt levels and thin LTO.

This port is small **and** fast by construction: native 32-bit limbs
(`u32*u32 -> u64` is the M4's UMULL) and no precomputed base-point
tables. Swapping it in took the app from a 136,068 B `.fap` /
93,770 B resident to **105,796 B `.fap` / 76,150 B resident** (105,776 B
after the later workspace restructure), with interactive-speed
derivation.

[`k256`]: https://crates.io/crates/k256

## SHORTCOMINGS

- **Variable-time by design.** Every code path (field ops,
  double-and-add, comparisons) branches on the data it processes.
  Feeding it a secret scalar or coordinate leaks that secret through
  timing. **Public data only.**
- **Unaudited hand-ported arithmetic.** Validated against spec vectors
  and differential tests, but no third-party audit.
- **Minimal API.** decompress/compress, point add, scalar mul, and the
  scalar `>= n` range check. No ECDSA, no signing, no scalar-field
  arithmetic beyond that check.
- **Table-free double-and-add**, optimized for code size and RAM, not
  throughput.
- **`Fe` exposes raw limbs** (`pub [u32; 8]`) with an invariant the
  caller must uphold: canonical, i.e. `< p`.

## Attribution

Port of the [trezor-crypto](https://github.com/trezor/trezor-crypto)
approach: MIT, (c) 2013 Tomas Dzetkulic & Pavol Rusnak.

This crate is licensed under either of MIT or Apache-2.0 at your option,
like the containing repository (see `LICENSE-MIT` and `LICENSE-APACHE` in
this directory; `LICENSE-MIT` carries the trezor-crypto copyright). It stays `publish = false` until a crates.io
release is decided.

## Testing

- **Spec vectors** in the unit tests: k*G reference points, decompress
  negative cases, a CKDpub-style `c*G + parent` vector; the app crate
  additionally exercises BIP32 Test Vector 1 and BIP84 end-to-end.
- **Differential suite** (`tests/differential.rs`, host only):
  - curve ops vs `k256` (independent implementation): hundreds of
    deterministic random scalars for k*G, random point additions
    cross-checked both as `A + B` and as `(a+b mod n)*G`, plus edge
    cases (doubling, `P + (-P)`, infinity operands, k in
    {0, 1, 2, n-1, n, n+1}, decompress rejection and parity roundtrips);
  - field ops vs `num-bigint` (independent big-integer reference,
    p = 2^256 - 2^32 - 977): thousands of random pairs plus boundary
    values for add/sub/mul/sqr/inv/sqrt and `from_be_bytes`
    canonicalization of p, p+1, and 2^256-1.
  - A fixed splitmix64 seed makes every run reproducible.

## Status

Kept in-repo deliberately as a workspace member of the app. Extraction
to its own repository and/or crates.io is a tracked, deferred decision —
not authorized yet (`publish = false`).
