# CLAUDE.md

Standing rules for agent sessions on Bitcoin Receive Only — a receive-only
Bitcoin address viewer for Flipper Zero (Rust, `no_std`, external `.fap`).

## Hard security rules (non-negotiable, forever)

- This app is receive-only, permanently. Never implement or accept mnemonics,
  seed phrases, private keys, or transaction signing — not behind a feature
  flag, not "for later", not in device-side test code.
- Never ask the user for secret material. Never store secret material on the
  Flipper.
- Private-key imports (`xprv`/`zprv`/...) must stay rejected at import.
- Imported xpubs are privacy-sensitive: keep the hide-by-default behavior and
  the on-device privacy warnings.
- The Flipper never talks to a network: no balance lookups, no broadcasting,
  no Lightning. Any future connectivity feature (BLE import, phone-pushed
  balance cache) must be one-directional public data INTO the device and must
  not expand this trust model.

## Embedded constraints

- `no_std`, and no heap allocation in app logic. All display/file building
  goes through fixed buffers with overflow-tracking writers (`app/src/lib.rs`);
  no panicking format paths.
- RAM ceiling: the device refuses to load or OOMs somewhere around 94–103 KB
  loaded footprint. The current release is 76,150 B resident, so there is
  roughly 17 KB of headroom. Treat that budget as hard.
- The `.fap` file size overstates RAM use — measure resident footprint with
  `size` on the release `.fap` (text+data+bss), never with the file size.
- App stack is 8 KiB. QR and EC scratch buffers deliberately live off the GUI
  callback stack; stack overflows here reboot the device (learned in Phase 1).
- `main.rs` is the only file that touches Flipper FFI; everything reachable
  from `lib.rs` stays pure and host-testable. Keep it that way.

## The crypto crate

- `app/secp256k1-vartime/` is VARIABLE-TIME and for public data only. Never
  route secret material through it, and never reuse it for signing or key
  handling anywhere. Its own README carries the scope and warnings.
- Do not swap it for another crypto crate (including k256) without measuring
  both RAM and derivation speed on real hardware first. k256 already failed
  both ways — too slow at opt-level=z, OOM at opt-level=2 — see the
  2026-06-26 session in `docs/test-notes.md`.

## Testing policy

- `make test` must pass before any flash. It runs the spec-vector suites
  (provenance in `docs/vectors.md`) and the differential tests of
  `app/secp256k1-vartime/` against `k256` and `num-bigint` on the host.
- Correctness-critical changes (parsing, derivation, encoding) need vectors
  from the relevant spec, not hand-computed expected values.
- Hardware-affecting changes need an on-device session recorded in
  `docs/test-notes.md`.
- Phase checkboxes and status claims (README, `docs/phase-history.md`) only
  change with recorded human hardware results. Never mark hardware tests done
  based on host runs or emulation.

## Workflow

- Branch and open PRs against `main`; do not commit directly to it.
- The README stays slim: what the app is, current status, user-facing formats,
  and build instructions. Historical phase records go to
  `docs/phase-history.md`; new work items become GitHub issues, not README
  sections.

## Docs map

- `README.md` — what the app is, current status, formats, build/test/install
- `CLAUDE.md` — this file
- `docs/test-notes.md` — consolidated on-device test plan and session results
- `docs/phase-history.md` — archived phase-by-phase record with verbatim
  hardware evidence
- `docs/vectors.md` — provenance of every automated test vector
- `app/secp256k1-vartime/README.md` — the crypto crate's scope and warnings
- `samples/` — safe public test key plus its expected addresses
