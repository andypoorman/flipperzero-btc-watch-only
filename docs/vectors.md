# Test vectors used by the automated suite

All derivation and encoding logic is verified on every `make test` run
against vectors copied verbatim from the upstream specifications:

| What | Source | Used in |
|---|---|---|
| BIP32 Test Vector 1 public-derivation chains (m/0H -> m/0H/1, m/0H/1/2H -> 2 -> 1000000000) | [BIP-0032](https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki) | `app/src/bip32.rs` |
| BIP84 account zpub, account zprv (negative case: must be rejected), and receive/change addresses (0/0, 0/1, 1/0) | [BIP-0084](https://github.com/bitcoin/bips/blob/master/bip-0084.mediawiki) | `app/src/address.rs`, `app/src/wallet.rs`, samples |
| Bech32 P2WPKH encoding, mainnet `bc1qw508d...` and testnet `tb1qw508d...` | [BIP-0173](https://github.com/bitcoin/bips/blob/master/bip-0173.mediawiki) | `app/src/bech32.rs`, `app/src/hashes.rs` |
| SLIP-132 version bytes (xpub/ypub/zpub/tpub/upub/vpub) | [SLIP-0132](https://github.com/satoshilabs/slips/blob/master/slip-0132.md) | `app/src/bip32.rs` |
| secp256k1 k*G reference points, CKDpub-style c*G + parent vector | independently computed (Python bigints) | `app/secp256k1-vartime/src/curve.rs`, `app/secp256k1-vartime/src/field.rs` |
| secp256k1 differential suite: curve ops vs `k256`, field ops vs `num-bigint` | independent implementations (RustCrypto k256; generic bigint mod p) | `app/secp256k1-vartime/tests/differential.rs` |

Negative cases covered: corrupted base58 checksums, non-alphabet
characters, private extended keys (zprv), hardened derivation requests
from public keys, wrapped-segwit (ypub/upub) imports, oversized input.

HMAC-SHA512, SHA256, and RIPEMD160 are exercised end-to-end by the BIP32
and BIP84 vectors (a wrong hash cannot produce a matching child key or
address). hash160 is additionally pinned to the BIP173 example program.

The in-tree secp256k1 port (`app/secp256k1-vartime/`) also runs a
differential suite (`tests/differential.rs`) on every `make test`: all
inputs come from a splitmix64 PRNG with a fixed literal seed, so every
run replays the same cases. Curve ops are compared against RustCrypto's
`k256` (an independent secp256k1 implementation): 256 random scalars in
[1, n) for k*G, 128 random point additions cross-checked both as
`aG + bG` and as `(a+b mod n)*G`, plus edge cases (equal-input doubling,
`P + (-P)` = infinity, infinity operands, k in {0, 1, 2, n-1, n, n+1},
decompress rejection of x >= p and off-curve x, and parity-correct
decompress roundtrips). Field ops are compared against `num-bigint`
arithmetic mod p = 2^256 - 2^32 - 977: 2000 random pairs plus boundary
values (0, 1, 2, p-1, and raw inputs p, p+1, 2^256-1 pinning
`from_be_bytes` canonicalization) for add/sub/mul/sqr/inv, and the
sqrt caller-must-verify contract for squares and non-residues.
