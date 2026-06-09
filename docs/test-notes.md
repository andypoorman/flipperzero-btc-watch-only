# Consolidated on-device test plan (Phases 3-9)

Phases 3 through 9 were implemented in one combined pass. All derivation
logic is vector-tested on the host (`make test`), so this session is about
the things only hardware can prove: loading, UI, SD I/O, and scanning.

Run top to bottom on a real Flipper Zero. Record results in the README
phase notes when done.

## Setup

1. `make release`
2. Copy `app/target/thumbv7em-none-eabihf/release/bitcoin_receive_only.fap`
   to the Flipper (qFlipper -> SD `apps/Misc/` or your preferred folder).
3. Copy `samples/inbox-example.txt` to SD `apps_data/bitcoin_receive_only/inbox/`
   (create folders if qFlipper shows none; the app also creates them on
   first launch).

## A. Launch and shell (Phase 3)

- [ ] App launches from the apps menu (no "out of memory" refusal; if the
      loader refuses, note free RAM and report - the app is ~110 KB resident)
- [ ] Home shows Wallets / Import / Settings / About
- [ ] Every menu is reachable; Back always returns one level
- [ ] Back on Home exits cleanly to the Flipper menu
- [ ] No graphical glitches; text readable

## B. Import (Phases 4+5)

- [ ] Import lists `inbox-example.txt`
- [ ] Importing it succeeds and shows the verify-first-address notice
- [ ] The wallet appears in Wallets as "BIP84 test"
- [ ] Importing the same file again reports "Already imported."
- [ ] A file containing garbage text reports a clear error (try a
      `bad.txt` with `hello world` in it)
- [ ] A file containing a zprv (private key) is REJECTED - make one by
      editing a character of the zpub, or use any zprv; expect
      "Unsupported key ... Never a privkey!"

## C. Address correctness (Phases 6+7) - THE CRITICAL CHECK

- [ ] Receive screen at index 0 shows exactly
      `bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu`
- [ ] Index 1 (press Right) shows exactly
      `bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g`
- [ ] Import the same zpub into Sparrow/Electrum watch-only; indices
      2, 5, and 20 match the desktop wallet
- [ ] Derivation feels fast enough (no multi-second hangs per index)

## D. Receive flow (Phase 8)

- [ ] QR opens from the receive screen; phone camera scans it and the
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

- [ ] iPhone camera scans the receive QR
- [ ] Android camera scans the receive QR  (open gap from Phase 1)
- [ ] At least one wallet app parses it as a bitcoin address

## Known limitations to confirm acceptable (not bugs)

- Used marks only tracked for indices 0-127 (app says so when beyond)
- Max 8 wallets; labels capped at 20 chars; index navigation capped at
  999999
- BIP84 P2WPKH only; ypub/upub refused; xpub/tpub treated as BIP84 with
  "assumed" shown in Wallet info
- Rename on-device not implemented (set `label=` in the import file)
