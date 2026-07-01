# Consolidated on-device test plan (Phases 3-9)

Phases 3 through 9 were implemented in one combined pass. All derivation
logic is vector-tested on the host (`make test`), so this session is about
the things only hardware can prove: loading, UI, SD I/O, and scanning.

Run top to bottom on a real Flipper Zero. Record results in a new dated
session section at the bottom of this file, then update the README status
table and note the closure in `docs/phase-history.md`.

## Setup

1. `make release`
2. Copy `app/target/thumbv7em-none-eabihf/release/bitcoin_receive_only.fap`
   to the Flipper (qFlipper -> SD `apps/Misc/` or your preferred folder).
3. Copy `samples/inbox-example.txt` to SD `apps_data/bitcoin_receive_only/inbox/`
   (create folders if qFlipper shows none; the app also creates them on
   first launch).

## A. Launch and shell (Phase 3)

- [x] App launches from the apps menu (no "out of memory" refusal; the
      app is 76,150 B resident, measured with `size` on the release `.fap`)
- [x] Home shows Wallets / Import / Settings / About
- [ ] Every menu is reachable; Back always returns one level
- [ ] Back on Home exits cleanly to the Flipper menu
- [x] No graphical glitches; text readable

## B. Import (Phases 4+5)

- [x] Import lists `inbox-example.txt`
- [x] Importing it succeeds and shows the verify-first-address notice
- [x] The wallet appears in Wallets as "BIP84 test"
- [ ] Importing the same file again reports "Already imported."
- [x] A file containing garbage text reports a clear error (a file whose
      first line was a bc1 address, not an xpub, reported "Not valid
      base58. Check the first line of the file.")
- [ ] A file containing a zprv (private key) is REJECTED - make one by
      editing a character of the zpub, or use any zprv; expect
      "Unsupported key ... Never a privkey!"

## C. Address correctness (Phases 6+7) - THE CRITICAL CHECK

- [x] Receive screen at index 0 shows exactly
      `bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu`
- [x] Index 1 (press Right) shows exactly
      `bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g`
      (verified via the address-list entry for index 1)
- [ ] Import the same zpub into Sparrow/Electrum watch-only; indices
      2, 5, and 20 match the desktop wallet
      (indices 2-3 verified against an independent Python CKDpub
      implementation on 2026-06-26; desktop-wallet check still open)
- [x] Derivation feels fast enough (no multi-second hangs per index)

## D. Receive flow (Phase 8)

- [x] QR opens from the receive screen; phone camera scans it and the
      decoded text equals the on-screen address
- [ ] Zoom toggle works; QR still scans zoomed
- [ ] Up marks an index used; USED badge appears; address list shows `*`
- [ ] Navigate to index 7, exit to menu, exit app, relaunch: receive
      screen reopens at index 7 (next_index persisted)
- [ ] Used marks survive the relaunch too
- [ ] Address list pages with Left/Right, scrolls with Up/Down, and
      opening an entry shows the same address as the receive screen at
      that index

## E. Hardening behaviors (Phase 9)

- [ ] Wallet info hides the xpub by default; OK reveals it
- [ ] Settings toggle "Hide xpub: OFF" makes info show it without reveal
- [ ] Delete wallet asks for confirmation; deleted wallet stays gone
      after relaunch
- [ ] About pages show receive-only and xpub-privacy warnings
- [ ] Pull the SD card out (app closed!), relaunch app: it reports
      storage problems rather than crashing (re-insert after)

## F. QR scanning matrix (carry-over from Phase 1)

- [x] iPhone camera scans the receive QR
- [ ] Android camera scans the receive QR  (open gap from Phase 1)
- [ ] At least one wallet app parses it as a bitcoin address
      (Coinbase did in Phase 1; not yet re-verified on the current build)

## Known limitations to confirm acceptable (not bugs)

- Used marks only tracked for indices 0-127 (app says so when beyond)
- Max 8 wallets; labels capped at 20 chars; index navigation capped at
  999999
- BIP84 P2WPKH only; ypub/upub refused; xpub/tpub treated as BIP84 with
  "assumed" shown in Wallet info
- Rename on-device not implemented (set `label=` in the import file)
- The Flipper pixel font renders `u` and `v` near-identically; when
  eyeballing a bech32 address on-screen those characters are ambiguous.
  The QR carries the exact string, and the import notice already tells
  users to verify against their wallet app.

---

## Results - hardware session, 2026-06-26

The original k256-based build could not be made both fast and loadable:

- k256 at opt-level=z: `.fap` 136,068 / 93,770 B resident - loaded and
  ran, but one BIP32 derivation froze the UI for minutes (generic 64-bit
  limbs emulated on the 32-bit Cortex-M4; only fast when heavily
  optimized).
- k256 at opt-level=2 (whole app): `.fap` 205,316 - loader refused
  ("Not enough RAM to run the app").
- k256-only at opt-level=2 + thin LTO: `.fap` 167,872 / 103,102 B
  resident - passed the loader check, then OOM-crashed during launch.
- No opt-level/LTO combination closed the gap (s/2/3 were size-identical
  for k256), and safe RAM clawback (~9 KB) could not cover it.

Fix: replaced k256 with an in-tree pure-Rust secp256k1 using the
trezor-crypto approach (native 32-bit-limb field arithmetic + table-free
scalar multiplication; the same library family FlipBIP uses in C). It
now lives as the `app/secp256k1-vartime/` workspace crate, with a
host-side differential test suite against k256 and num-bigint (see
`docs/vectors.md`).
Result: `.fap` 105,796 / 76,150 B resident - fits with ~17 KB more
headroom than the old z build, and derivation is fast by construction.

On-device results for the checkboxes above:

- Launch: no OOM, app runs untethered and with qFlipper attached.
- Import of `samples/inbox-example.txt`: success, verify-first-address
  notice shown, wallet listed as "BIP84 test", persisted across
  relaunches and re-flashes.
- Receive screen index 0: exact match with the BIP84 spec vector.
- Address list (formerly a hard multi-minute freeze at 4 derivations per
  page): renders normally; indices 0-3 on screen verified - 0 and 1
  against the BIP84 spec vectors, 2 and 3 against an independent Python
  CKDpub implementation.
- QR: scanned successfully by an iPhone camera.
- Error path: a non-xpub first line reported "Not valid base58." with
  guidance, no crash.

Still open: section A back-navigation checks (every menu reachable with
Back popping one level; Back on Home exits cleanly), duplicate-import
notice, on-device zprv rejection, desktop watch-only cross-check
(2/5/20), zoom re-check, used-marks and next_index persistence, section
E hardening items, Android camera, and re-verifying that a wallet app
parses the QR on the current build (Coinbase did in Phase 1).
