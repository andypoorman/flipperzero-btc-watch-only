# Test vectors used by the automated suite

All derivation and encoding logic is verified on every `make test` run
against vectors copied verbatim from the upstream specifications:

| What | Source | Used in |
|---|---|---|
| BIP32 Test Vector 1 public-derivation chains (m/0H -> m/0H/1, m/0H/1/2H -> 2 -> 1000000000) | [BIP-0032](https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki) | `app/src/bip32.rs` |
| BIP84 account zpub and receive/change addresses (0/0, 0/1, 1/0) | [BIP-0084](https://github.com/bitcoin/bips/blob/master/bip-0084.mediawiki) | `app/src/address.rs`, `app/src/wallet.rs`, samples |
| Bech32 P2WPKH encoding, mainnet `bc1qw508d...` and testnet `tb1qw508d...` | [BIP-0173](https://github.com/bitcoin/bips/blob/master/bip-0173.mediawiki) | `app/src/bech32.rs`, `app/src/hashes.rs` |
| SLIP-132 version bytes (xpub/ypub/zpub/tpub/upub/vpub) | [SLIP-0132](https://github.com/satoshilabs/slips/blob/master/slip-0132.md) | `app/src/bip32.rs` |

Negative cases covered: corrupted base58 checksums, non-alphabet
characters, private extended keys (zprv), hardened derivation requests
from public keys, wrapped-segwit (ypub/upub) imports, oversized input.

HMAC-SHA512, SHA256, and RIPEMD160 are exercised end-to-end by the BIP32
and BIP84 vectors (a wrong hash cannot produce a matching child key or
address). hash160 is additionally pinned to the BIP173 example program.
