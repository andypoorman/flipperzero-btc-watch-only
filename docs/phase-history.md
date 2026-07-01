# Phase history (archive)

This is the archived phase-by-phase record of how Bitcoin Receive Only was
planned, built, and tested. It preserves the original phase plan, the QR
go/no-go gate and its decision, and — verbatim — the completion notes and
human hardware test results that used to live in the README. This file is
historical evidence, not a status page: current status lives in the README
and in GitHub issues, and the remaining on-device checklist is in
[test-notes.md](test-notes.md).

## The original phase plan

The project was intentionally phased, with the rule that a human must test
each phase on a real Flipper Zero before moving on (Phase 0, a Docker
bootstrap phase, was the only exception — no phase was "done" until the code
built, the `.fap` installed, the feature worked on-device, the phase test
checklist was completed, and the README was updated with results).

Condensed phase goals:

- **Phase 0 — Environment and scaffold**: Docker-based Rust Flipper dev
  environment; template scaffold builds in the container; produce a `.fap`;
  record and pin exact image/toolchain/template versions.
- **Phase 1 — QR feasibility spike**: hardcode a known-good Bitcoin address,
  render an address-only QR (optionally a BIP21 URI QR), and prove real
  phones can scan the Flipper screen. First go/no-go checkpoint.
- **Phase 2 — Minimal tracer flow**: read a file from SD, show its contents,
  turn a known payload into a QR. Deliberately ugly; removes file-I/O
  uncertainty before any menu architecture.
- **Phase 3 — App shell and navigation**: Home / Wallets / Import / Settings /
  About, fully navigable skeleton.
- **Phase 4 — Storage and import plumbing**: wallet store on SD, inbox
  scanning, plain-text import, persistence across restarts.
- **Phase 5 — Xpub parsing and validation**: base58check, SLIP-132 version
  bytes, structural validation, clear errors for bad input.
- **Phase 6 — BIP32 public derivation**: CKDpub only (no private derivation
  anywhere); verify against reference vectors and a desktop wallet.
- **Phase 7 — Bitcoin address encoding**: BIP84 native segwit `bc1...`
  addresses, compared against a reference wallet.
- **Phase 8 — End-to-end receive flow**: import → derive → display → QR,
  next/prev index, mark used, `next_index` persistence.
- **Phase 9 — Hardening and cleanup**: hidden-xpub mode, better errors and
  import validation, no obvious crash paths, samples and docs.
- **Phase 10 — Optional companion features**: BLE paste/import, balance cache
  from a phone, descriptor parsing, more script types, better QR/zoom. Never
  started; these ideas are now tracked as GitHub issues.

The original definition of done for v1: a human can import a throwaway xpub
from file; the app derives the same addresses as a reference wallet; it
displays the receive address as text and as a scannable QR; it persists
wallet metadata on SD; and it never asks for or stores secret keys.

Deviation from the plan: Phases 3–9 were implemented in one combined pass
(2026-06-09) with the owner's approval. The correctness-critical work
(parsing, derivation, encoding) is verified by host-run tests against
official BIP32/BIP84/BIP173 vectors on every build; the single consolidated
hardware session that closes these phases is documented in
[test-notes.md](test-notes.md).

## Project gate: early go / no-go (after Phase 1)

The biggest hardware risk was whether the Flipper Zero screen could display
a QR code that real phones scan reliably for a Bitcoin receive payload, so
the project had an explicit go/no-go checkpoint immediately after the QR
feasibility spike, before most wallet logic was written.

Continue if: a real phone reliably scans an address-only Bitcoin QR from the
Flipper screen, in ordinary indoor lighting, at a normal distance and angle,
with at least two devices/apps, and a bech32 address is practical to scan.

Reconsider or stop if: address-only QR is flaky, only one phone or app can
read it, scanning needs awkward conditions, bech32 payloads are too dense,
or the QR consumes so much screen the UX becomes miserable.

**Recorded decision (Phase 1, see verbatim notes below): GO.** Plain
address-only QR proved viable and practical; BIP21 URI QR also worked after
error-correction tuning; zoom mode was kept because it clearly improved
scanning.

---

## Phase 0 — Environment and scaffold

### Docker Validation Checklist

- [x] Docker image builds successfully
- [x] Repo can be mounted and built from inside the container
- [x] Rust nightly and `thumbv7em-none-eabihf` target are available in the container
- [x] Template-generated scaffold builds successfully in the container
- [x] `.fap` artifact is produced in a predictable path
- [x] README updated with image, toolchain, and template versions

### Notes after completion

```text
Summary:
- Added a Docker-based Phase 0 workflow using a slim Debian image plus rustup.
- Added Make targets for image build, scaffold generation, and debug/release builds.
- Generated the Flipper Rust scaffold into /app and built it successfully in Docker.

Files added or changed:
- Dockerfile
- .dockerignore
- Makefile
- README.md
- app/

Validated versions:
- Docker image: bitcoin-receive-only-dev sha256:456200d664554ad3c71e74803c09ec3059ee5dd40079b7f2363f2a870ab53efa
- Docker image size: 401024926 bytes
- Docker base image: debian:bookworm-slim
- Outer container Rust nightly: nightly-2026-03-10
- Generated project toolchain: nightly-2025-08-31
- Target: thumbv7em-none-eabihf
- Template repo: https://github.com/flipperzero-rs/flipperzero-template.git
- Template revision at generation time: 0b71639b9500c1541fd7de58342ce16f4bf70925
- Generated Flipper crates: flipperzero / flipperzero-sys / flipperzero-rt = 0.16.0

Artifacts:
- Debug .fap: app/target/thumbv7em-none-eabihf/debug/bitcoin_receive_only.fap
- Release .fap: app/target/thumbv7em-none-eabihf/release/bitcoin_receive_only.fap

Validation steps run:
- docker build -t bitcoin-receive-only-dev .
- cargo generate inside the container into /workspace/app with --init
- cargo build in /workspace/app
- cargo build --release in /workspace/app

Open issues:
- Phase 0 validates build and artifact generation only; no on-device behavior has been tested.
- The generated scaffold still contains the template hello-world app and manifest text.
- The generated project pins nightly-2025-08-31, which differs from the outer container default nightly.
```

---

## Phase 1 — QR feasibility spike

### Human Test Checklist

- [x] iPhone camera scans address-only QR
- [ ] Android camera scans address-only QR
- [x] At least one wallet app scans address-only QR
- [x] Bech32 address QR is practical to scan
- [x] Indoor lighting test passes
- [x] Normal holding distance test passes
- [x] README updated with scan results
- [x] Go / no-go decision recorded

(The Android camera scan remained open and carried forward into
[test-notes.md](test-notes.md) section F.)

### Notes after completion

```text
Summary:
- Built a direct Phase 1 QR spike with real on-device screen switching.
- Started with text-only navigation to isolate a runtime crash.
- Reintroduced QR in controlled steps: single address QR, zoom mode, then BIP21 QR.
- Fixed a Flipper reboot caused by QR buffer stack usage by moving encoder buffers off the callback stack.
- Added QR zoom mode on OK and tuned BIP21 QR error correction so zoom meaningfully increased size.

Files added or changed:
- app/src/main.rs
- app/src/lib.rs
- app/Cargo.toml
- Makefile
- README.md

Human hardware test results:
- Device: Flipper Zero
- Camera/app tested: iPhone camera
- Wallet app tested: Coinbase
- Address-only bech32 QR displayed and scanned successfully.
- BIP21 QR also scanned successfully after lowering QR error correction and keeping zoom available.
- Zoom mode made the QR materially larger and improved scan usability.
- iPhone camera identified plain address-only QR as text/search, which is expected for a raw address payload.
- Wallet apps still recognized the scanned payload as a Bitcoin receive address.

Observed issues during implementation:
- Early QR builds caused Flipper reboot with an MPU fault or stack overflow when entering/leaving QR screens.
- Root cause was consistent with stack pressure in QR generation/rendering.
- Fix: move QR scratch buffers off the GUI callback stack and keep QR rendering isolated.

Practical conclusion:
- Plain address-only QR is viable and practical on the Flipper Zero screen.
- BIP21 URI QR also appears practical on this hardware after sizing/tuning adjustments.
- Zoom mode is worth keeping because it clearly improves scan presentation.

GO / NO-GO:
- GO
- Proceed to later phases. QR display is not a blocker for the project.

Remaining gaps before calling Phase 1 universally complete:
- Android camera testing is still unchecked in the checklist.
- Additional wallet-app testing would still be useful, but the main QR feasibility question is answered.
```

---

## Phase 2 — Minimal tracer flow: load file -> display text -> display QR

### Human Test Checklist

- [x] App can read a file from SD
- [x] File contents appear on screen
- [x] Known address from file can render as QR
- [x] QR still scans reliably when payload comes from file instead of hardcoded text
- [x] README updated with test notes

### Notes after completion

```text
Summary:
- Replaced the Phase 1 hardcoded QR flow with a minimal tracer that loads from SD.
- The tracer reads `/ext/apps_data/bitcoin_receive_only/inbox/tracer.txt` at startup and on OK reload.
- The first non-empty line is treated as the payload for text and QR screens.
- The file preview screen intentionally truncates lines to fit the Flipper display width.
- The payload text screen shows the full payload across multiple on-screen lines.

Files added or changed:
- app/src/main.rs
- app/src/lib.rs
- app/Cargo.toml
- Makefile
- README.md

Human hardware test results:
- Date: 2026-03-16
- Device: Flipper Zero
- Input file: `/ext/apps_data/bitcoin_receive_only/inbox/tracer.txt`
- Test payload: known-good Bitcoin address on line 1
- The app successfully read the tracer file from SD.
- The preview screen displayed the file contents in truncated form, as expected for the screen width.
- The payload text screen displayed the full address across multiple lines.
- The payload QR screen rendered from the SD-loaded address and scanned successfully.
- This confirms QR reliability is preserved when the payload comes from file instead of a hardcoded string.

Practical conclusion:
- SD file loading is not a blocker.
- The minimal file -> text -> QR path works on-device.
- Proceed to Phase 3.
```

---

## Phases 3–9 — combined implementation pass (2026-06-09)

Status notes recorded per phase at the time, preserved verbatim below. Note
that the file references in these notes predate the later restructuring of
the in-tree secp256k1 code (`app/src/field.rs` + `app/src/curve.rs`) into the
`app/secp256k1-vartime/` workspace crate; the history is kept as written.

### Phase 3 — App shell and navigation

```text
Status: code complete (combined Phases 3-9 pass, 2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section A.

History: an earlier, simpler Phase 3 shell passed on-device testing on
2026-03-16 (all menus reachable, back navigation correct, no glitches,
text readable). The combined pass replaced that shell entirely, so the
checklist above must be re-run against the new code.

Implemented:
- Home menu (Wallets / Import / Settings / About) on the raw ViewPort +
  message-queue pattern proven in Phases 1-2; no ViewDispatcher/SceneManager
  machinery was pulled in.
- Wallet list (scrolling window), wallet menu (Receive address / Address
  list / Wallet info / Delete), Settings, About (4 pages), and a generic
  Message screen for notices and errors.
- Back navigation pops one level everywhere; Back on Home exits and
  flushes unsaved state.
- Rename screen was NOT built: on-device text entry isn't worth the
  complexity in v1. Labels come from the import file (label= line).

Files: app/src/main.rs (single device-layer file by design).
```

### Phase 4 — Storage and import plumbing

```text
Status: code complete (combined Phases 3-9 pass, 2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section B.

Implemented:
- App dirs auto-created at launch (storage_common_mkdir, EXIST is fine).
- wallets.txt line-based store replaces the suggested JSON, using the
  README's own escape hatch. Serialize/parse are pure functions in
  app/src/wallet.rs with host-run roundtrip tests, including corrupt-
  block skipping (bad wallet entries are dropped with a notice, never
  wedging startup).
- Inbox scanning via storage_dir_read; .txt files only; 12 listed max;
  files over 2 KB refused before reading.
- Used-marks, next_index, hide_xpub all persist through the same file.
- Saves happen on mark-used, delete, import, settings toggle, and on
  leaving the receive screen / exiting the app with unsaved changes.

Known design limits (intentional): 8 wallets max, used marks tracked
for indices 0-127, labels 20 chars.
```

### Phase 5 — Xpub parsing and validation

```text
Status: code complete and vector-tested on host (2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section B.

Implemented (app/src/base58.rs, app/src/bip32.rs):
- base58check decode with double-SHA256 checksum verification; fixed
  buffers, decode-only (the app never re-encodes base58).
- SLIP-132 version byte table: xpub/ypub/zpub mainnet, tpub/upub/vpub
  testnet. ypub/upub parse but are refused at import (wrapped segwit is
  not derivable correctly in a P2WPKH-only v1).
- Private prefixes (xprv/zprv/...) are simply unknown versions: rejected
  with an on-screen "Never a privkey!" hint. A zprv rejection is part of
  the automated test suite.
- Structural validation: 78-byte payload, depth-0 keys must have zero
  parent fingerprint and child number, public key must parse as a valid
  secp256k1 point (k256 checks on-curve).
- Wallet Info shows network, script kind (incl. "BIP84 assumed" for
  generic xpub), account, depth, parent fingerprint, used count, and the
  xpub itself behind hide/reveal.

Negative cases covered by host tests: bad checksum, invalid characters,
wrong length, private keys, oversized strings.
```

### Phase 6 — BIP32 public derivation

```text
Status: code complete and vector-tested on host (2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section C.

Implemented (app/src/bip32.rs):
- CKDpub only: HMAC-SHA512(chain_code, serP(K) || ser32(i)), tweak range
  check via Scalar::from_repr (exactly BIP32's parse256(IL) >= n rule),
  child = IL*G + K_parent via k256, identity-point rejection, parent
  fingerprint = hash160(pubkey)[0..4].
- Hardened derivation from public keys is rejected by type (index >=
  2^31 returns HardenedChild). There is no private derivation anywhere.
- Crate choice: k256 0.13 arithmetic-only (no precomputed tables, no
  ecdsa). Resident cost measured at ~50 KB - acceptable against the
  ~140 KB FAP RAM budget. Constant-time is not required (public data
  only) but comes free.
- App stack raised to 8 KiB in the FAP manifest for EC math headroom
  (Phase 1 already proved stack pressure is a real failure mode here).

Verified against BIP32 Test Vector 1 public chains: m/0H -> m/0H/1 and
m/0H/1/2H -> /2 -> /1000000000, comparing pubkey, chain code, depth,
child number, AND parent fingerprint (which also pins hash160).

ADDENDUM 2026-06-26: on real hardware, k256 turned out to be either too
slow (opt-level=z: minutes per derivation, frozen UI) or too big to load
(opt-level=2: launch OOM). Replaced with an in-tree pure-Rust secp256k1
(app/src/field.rs + app/src/curve.rs) using the trezor-crypto approach:
native 32-bit-limb field arithmetic and a table-free double-and-add
scalar mult (variable-time is fine - public data only). Same BIP32/BIP84
vectors pass unchanged; on-device derivation confirmed correct and fast
(index 0/1 match the spec vectors; indices 2-3 cross-checked against an
independent Python CKDpub). .fap 136,068 -> 105,796; resident 93,770 ->
76,150 B. MIT lineage retained (trezor-crypto, (c) 2013 Dzetkulic &
Rusnak).
```

### Phase 7 — Bitcoin address encoding

```text
Status: code complete and vector-tested on host (2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section C.

Implemented (app/src/bech32.rs, app/src/address.rs, app/src/hashes.rs):
- hash160 (SHA256 then RIPEMD160) witness program, bech32 (BIP173)
  encoding, witness version 0, mainnet "bc" / testnet "tb" HRPs.
- Encode-only and P2WPKH-only by design; bech32m/taproot intentionally
  absent until v1.1 work happens.
- End-to-end test derives the BIP84 reference zpub to the exact
  published addresses for m/84'/0'/0'/0/0, 0/1, and change 1/0:
    bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
    bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g
    bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el
- bech32 itself additionally pinned to BIP173's canonical P2WPKH
  examples on both networks.

samples/known-good-addresses.txt carries the expected values for the
human cross-check against Sparrow/Electrum.
```

### Phase 8 — End-to-end receive flow

```text
Status: code complete (combined Phases 3-9 pass, 2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section D.

Implemented:
- Receive screen: derivation path line, address split over two lines,
  Left/Right move the index (and persist it as next_index), Up toggles
  the used mark (USED badge + immediate save), OK opens the QR.
- QR screen reuses the exact rendering path proven in Phases 1-2,
  including zoom on OK, static off-callback-stack buffers, ECC Medium,
  address-only payload.
- Address list: 4 rows/page, Up/Down scroll, Left/Right page, used
  marker per row, OK opens any entry in a browse view (browsing does
  NOT move next_index; only the receive screen does).
- External-chain node (account/0) is derived once per wallet and cached,
  so each address costs one CKDpub.
- Derivation failures (astronomically rare per BIP32) surface as a
  notice naming the index instead of crashing.
```

### Phase 9 — Hardening and cleanup

```text
Status: mostly complete (combined Phases 3-9 pass, 2026-06-09).
Human hardware test: PENDING - see docs/test-notes.md section E.

Done:
- xpub hidden by default in Wallet Info behind an explicit OK reveal;
  global Settings toggle persists.
- Import errors are specific and actionable (bad checksum vs bad base58
  vs private key vs wrapped segwit vs too large vs empty).
- Delete requires confirmation and explains funds are not affected.
- About carries the receive-only and xpub-privacy warnings required by
  this README, plus a verify-against-your-wallet reminder, which is also
  shown after every successful import.
- All display/file building goes through overflow-tracking fixed-buffer
  writers; no panicking format paths; no heap in app logic.
- Sample import file and expected-address file shipped in samples/.

Deferred from Phase 9:
- Optional PIN: not implemented (complexity not justified in v1).
- On-device rename: not implemented (use label= in the import file).
```

### Phase 10 — Optional companion features

Not started. The candidate features (BLE paste/import, balance cache pushed
from a phone, descriptor parsing, additional script types, better QR/zoom
behavior) are now tracked as GitHub issues rather than a phase.

---

## Risks, as originally assessed (condensed)

1. **QR density** — the screen might be too small for long payloads.
   Mitigated: address-only QR shipped first; Phase 1 proved it (and BIP21)
   scannable on hardware.
2. **Crypto correctness** — derivation/encoding bugs produce wrong addresses.
   Mitigated: spec vectors on every build, cross-check against Sparrow/
   Electrum, human verification required before release.
3. **Rust embedded dependency risk** — crates may not work cleanly in
   `no_std`. Realized once: `k256` had to be replaced with in-repo code (see
   the Phase 6 addendum); otherwise dependencies stayed minimal.
4. **UI fit** — address strings and menus may be cramped. Mitigated: simple
   screens, short labels, on-hardware testing.
5. **Privacy misunderstanding** — users may confuse receive-only with
   safe-to-share. Mitigated: warnings in README and UI; xpub hidden by
   default.
6. **SD card / file handling** — imports fail if folders are missing or
   malformed. Mitigated: auto-created directories, clear import errors,
   simple formats.
7. **Premature architecture** — building menu/state machinery before proving
   the core input→output flow. Mitigated: the tracer phase (Phase 2) was
   inserted before menu work, which paid off.

## Open questions — resolved during implementation

- Crates under `no_std`:
  - base58: **hand-rolled decode-only** (~100 lines, fixed buffers; existing
    crates want alloc or pull more than needed)
  - bech32: **hand-rolled BIP173 v0 encode-only** (~120 lines, fully
    vector-pinned; the bech32 crate's no-alloc API wasn't worth the dep)
  - HMAC-SHA512 / SHA256: **RustCrypto `hmac` + `sha2`** (no_std clean)
  - RIPEMD160: **RustCrypto `ripemd`**
  - secp256k1 point math: **in-tree port** (trezor-crypto approach, MIT; now
    the `app/secp256k1-vartime/` crate). `k256` was the original choice but
    on the Cortex-M4 it was either too slow (opt-level=z) or too big to load
    (opt-level=2) — the "hand-rolled fallback plan" turned out to be needed
    after all (2026-06-26)
- QR rendering: **crate-based** (`qrcodegen-no-heap`), settled in Phase 1.
- BIP21 URI mode: viable per Phase 1 testing, but v1 ships **address-only
  QR** as the default and only mode.
- PIN: **not in v1** — complexity not justified for public data.
- Descriptor support: **v1.1+**.
- `wallets.json`: **replaced** with line-based `wallets.txt` (see the README
  data-model section).
