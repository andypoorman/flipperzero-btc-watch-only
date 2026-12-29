# Bitcoin Receive Only

**Receive-only Bitcoin address viewer for Flipper Zero** (Rust, `no_std`, external `.fap`)

Bitcoin Receive Only imports an extended public key (`xpub`/`zpub`/`tpub`/`vpub`)
from a file on the SD card, derives BIP84 receive addresses on-device, and shows
them as text and as QR codes for a sender to scan. 

There are currently other wallets for Flipper zero that generate and/or hold private keys which is less than ideal.

> [!WARNING]
> **Pre-release and unaudited.** The address derivation is checked against
> the BIP32/BIP84/BIP173 spec vectors on every build, but the code has not
> had an independent review and the final on-device sign-off
> ([issue #3](https://github.com/andypoorman/flipperzero-btc-watch-only/issues/3))
> is still open. A derivation bug would show you an address you do not
> control. Before you give anyone an address from this app, import the same
> xpub into a desktop wallet (Sparrow or Electrum, watch-only) and confirm the
> first few receive addresses match exactly. Use it at your own risk; the
> software comes with no warranty (see [License](#license)).

## What it is — and is not

- It **never** handles seed phrases, mnemonics, private keys, or signing.
  There is no spend path and no signing flow, by design, forever.
- It is **not** a hardware wallet, signer, or vault. It is a receive-only
  utility built to keep private material off the Flipper entirely: if the
  device is lost or stolen, no funds are at risk.

## Security model

- Imported xpubs are **privacy-sensitive**: anyone holding the xpub can derive
  every address in the account and watch balances and activity. The UI hides
  the xpub by default (Settings toggle to change).
- An xpub cannot spend funds; seeds and private keys can. This app must never
  accept or store the latter — private-key imports are refused outright.
- Standing never-rules: never implement mnemonic import, never implement
  signing, never ask for a private key, never store secret material.
  Agent-facing rules live in [CLAUDE.md](CLAUDE.md).

## Project status (2026-07-01)

| Phases | Scope | Status |
|---|---|---|
| 0–2 | Environment, QR feasibility, file→text→QR tracer | **Complete**, tested on hardware |
| 3–9 | Full app: shell, storage, parsing, derivation, addresses, receive flow, hardening | Code complete, vector-tested on host; **not yet signed off on hardware** (one consolidated on-device session remains) |
| 10 | Optional companion features | Not started |

The remaining on-device checklist lives in [docs/test-notes.md](docs/test-notes.md)
(the 2026-06-26 hardware session closed most items; the leftovers are listed at
the bottom of that file and tracked in
[issue #3](https://github.com/andypoorman/flipperzero-btc-watch-only/issues/3)).
Open work is tracked in
[GitHub issues](https://github.com/andypoorman/flipperzero-btc-watch-only/issues).
The full phase-by-phase record, including verbatim hardware test evidence, is
archived in [docs/phase-history.md](docs/phase-history.md).

## Supported inputs and derivation (v1)

Accepted:

- `xpub` / `zpub` (mainnet) and `tpub` / `vpub` (testnet), imported from a
  `.txt` file on the SD card. Testnet keys produce correct `tb1...` addresses.

Refused, with an on-screen explanation:

- Private extended keys (`xprv`, `zprv`, ...) — "Never a privkey!"
- `ypub` / `upub` — wrapped segwit (P2SH-P2WPKH) is not derivable correctly in
  a P2WPKH-only app, so accepting them would produce misleading addresses.
- Import files over 2 KB (refused before reading).

Not yet supported: output descriptors (`wpkh(...)`) are deferred to v1.1
(tracked in issues). Today a descriptor import fails base58 parsing with the
generic "Not valid base58" message rather than a descriptor-specific one.

Derivation:

- BIP84 P2WPKH only, receive chain: `account / 0 / index`.
- A generic `xpub`/`tpub` is treated as a BIP84 account key and Wallet Info
  flags it "BIP84 assumed". A BIP44/legacy xpub imported this way yields
  `bc1q` addresses its source wallet will not display (funds are not lost,
  but see the open issue about strengthening this warning).
- Hardened derivation from public keys is rejected by type; there is no
  private derivation anywhere in the codebase.
- No PIN and no on-device rename in v1 (set `label=` in the import file).

## Data model

Storage root (auto-created on first launch):

```text
/apps_data/bitcoin_receive_only/
/apps_data/bitcoin_receive_only/wallets.txt
/apps_data/bitcoin_receive_only/inbox/
```

### `wallets.txt`

Line-based `key=value` store: parses with zero heap allocation and is
human-auditable on the SD card.

```text
# bitcoin_receive_only wallets
version=1
hide_xpub=1
[wallet]
label=Cold HODL
xpub=zpub6...
account=0
next_index=3
used=0,1,5
```

- `used` persists the UI's "Mark used" action (tracked for indices 0–127).
- `hide_xpub` is the global Settings toggle (default on).
- Network, script type, and derivation metadata are re-derived from the xpub
  on every load; corrupt wallet blocks are skipped with a notice.
- Limits: 8 wallets, 20-char labels, `next_index` ≤ 999999.

### Import files

Drop a `.txt` file into the inbox folder. The first line without an `=` is the
key; optional `label=` and `account=` lines may appear anywhere; `#` lines are
comments.

```text
# my cold wallet
label=Cold HODL
zpub6...
account=0
```

`account=` is display metadata; when absent it is read from the key's own
child number (account-level keys carry it).

## Building and testing

Everything runs in Docker; only Docker itself is needed on the host.

```bash
make docker-build   # build/rebuild the dev image (pinned nightly baked in)
make build          # debug build
make release        # release .fap
make test           # host-run tests — must pass before any flash
make size           # release build + RAM budget check (CI runs it too)
```

`make test` runs the spec-vector suites (BIP32, BIP84, BIP173, SLIP-132 —
provenance in [docs/vectors.md](docs/vectors.md)) plus the differential test
suite that checks `app/secp256k1-vartime/` against `k256` and `num-bigint`
on the host.

Install: copy `app/target/thumbv7em-none-eabihf/release/bitcoin_receive_only.fap`
to the Flipper SD card (e.g. `apps/Misc/`) via qFlipper, then run it from the
Apps menu on-device.

### Pinned versions

- Rust `nightly-2025-08-31` (in `app/rust-toolchain.toml` and baked into the
  Docker image), target `thumbv7em-none-eabihf`
- `flipperzero` / `flipperzero-sys` / `flipperzero-rt` 0.16.0
- `qrcodegen-no-heap` 1.8.1
- `sha2` 0.10.9, `ripemd` 0.1.3, `hmac` 0.12.1 (RustCrypto)
- `app/Cargo.lock` is committed; builds are reproducible from it

### Footprint

- `.fap` file: 105,776 B; resident RAM: 76,178 B (text+data+bss, measured
  with `llvm-size` on the release `.fap`) plus an 8 KiB app stack.
- The device's ceiling is roughly 94–103 KB loaded footprint, leaving about
  17 KB of headroom. The `.fap` file size overstates RAM use — always measure
  resident size before adding anything.
- CI fails any change that pushes resident RAM past a 90,000 B budget
  (`scripts/check-ram-budget.sh`; run it locally with `make size`). That
  covers dependency bumps too: Dependabot PRs that would not fit show up red.

## Repository layout

```text
.
├── README.md
├── SECURITY.md                  # how to report vulnerabilities privately
├── LICENSE-MIT / LICENSE-APACHE # dual license
├── CLAUDE.md                    # standing rules for AI agent sessions
├── Dockerfile / Makefile        # containerized build workflow
├── scripts/check-ram-budget.sh  # resident-RAM budget check (CI + make size)
├── app                          # Cargo workspace
│   ├── Cargo.toml / Cargo.lock / rust-toolchain.toml
│   ├── secp256k1-vartime/       # in-repo secp256k1 point math (path dep,
│   │                            #   publish=false; VARIABLE-TIME, public
│   │                            #   data only — see its own README)
│   └── src
│       ├── main.rs              # device layer: screens, input, SD glue
│       ├── lib.rs               # FixedCString, ByteWriter, shared utils
│       ├── base58.rs            # base58check decode
│       ├── bech32.rs            # BIP173 segwit v0 encode
│       ├── bip32.rs             # xpub parse/validate + CKDpub
│       ├── address.rs           # P2WPKH encoding
│       ├── hashes.rs            # sha256d / hash160 / hmac-sha512
│       └── wallet.rs            # wallet model, wallets.txt, import parse
├── docs
│   ├── test-notes.md            # consolidated on-device test plan + results
│   ├── phase-history.md         # archived phase-by-phase record
│   └── vectors.md               # provenance of every test vector
└── samples
    ├── inbox-example.txt        # safe public test zpub, ready to import
    └── known-good-addresses.txt # what the app must display for it
```

The split is deliberate: everything reachable from `lib.rs` is pure and
host-tested; `main.rs` is the only file that touches Flipper FFI.

`app/secp256k1-vartime/` is a port of the trezor-crypto approach (MIT,
(c) 2013 Tomas Dzetkulic & Pavol Rusnak): native 32-bit-limb field arithmetic
and table-free, variable-time scalar multiplication. It replaced the `k256`
crate (PR #2) after hardware testing showed k256 was either too slow
(opt-level=z: minutes per derivation) or too big to load (opt-level=2: OOM)
on the Cortex-M4. Variable-time is acceptable only because this app handles
public data exclusively; the crate is unaudited and must never be used for
secrets — full scope and warnings in `app/secp256k1-vartime/README.md`.

## Documentation

- [docs/test-notes.md](docs/test-notes.md) — hardware test plan and recorded session results
- [docs/phase-history.md](docs/phase-history.md) — how the project got here
- [docs/vectors.md](docs/vectors.md) — test-vector provenance
- [GitHub issues](https://github.com/andypoorman/flipperzero-btc-watch-only/issues) — roadmap and open work
- [SECURITY.md](SECURITY.md) — report security bugs privately, not in issues

## Test keys

Never develop or test with a real wallet. Create a throwaway wallet in Sparrow
or Electrum, export its `zpub`/`xpub`, and use the desktop wallet as the
reference for address comparison. `samples/inbox-example.txt` ships a safe,
public BIP84 test key with its expected addresses in
`samples/known-good-addresses.txt`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. The secp256k1 field/point math in `app/secp256k1-vartime/`
is a port of the [trezor-crypto](https://github.com/trezor/trezor-crypto)
approach (MIT, (c) 2013 Tomas Dzetkulic & Pavol Rusnak).

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work, as defined in the Apache-2.0 license,
shall be dual licensed as above, without any additional terms or conditions.
