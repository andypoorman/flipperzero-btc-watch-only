# Bitcoin Receive Only

**Receive-only Bitcoin address viewer for Flipper Zero**

Bitcoin Receive Only is a read-only Bitcoin receive companion app for Flipper Zero.

It imports an extended public key (`xpub`, `zpub`, `tpub`, `vpub`) or a simple single-sig descriptor, derives receive addresses on-device, and displays them as text and QR codes.

It **never** handles seed phrases, mnemonics, private keys, or signing.

It is **not** a hardware wallet.
It is a receive-only utility designed to keep private material off the Flipper entirely.

This project is intentionally phased. After each phase, a human must test it on a real Flipper Zero before moving on. There is no assumption of a good enough emulator for final validation.

---

## Project status

- [x] Phase 0 - Environment and project scaffold
- [x] Phase 1 - QR feasibility spike
- [x] Phase 2 - Minimal tracer flow: load file -> display text -> display QR
- [x] Phase 3 - App shell and navigation
- [ ] Phase 4 - Storage and import plumbing
- [ ] Phase 5 - Xpub parsing and validation
- [ ] Phase 6 - BIP32 public derivation
- [ ] Phase 7 - Bitcoin address encoding
- [ ] Phase 8 - End-to-end receive flow
- [ ] Phase 9 - Hardening and cleanup
- [ ] Phase 10 - Optional companion features

When a phase is completed, update this README by:
1. Marking the phase complete.
2. Adding notes under that phase about what changed.
3. Recording human test results.
4. Listing known bugs or follow-up tasks before the next phase.

---

## Project gate: early go / no-go

This project should be de-risked **before** most wallet logic is written.

The biggest hardware risk is whether the Flipper Zero screen can display a QR code that real phones can scan reliably for a Bitcoin receive payload.

Because of that, the project has an explicit **go / no-go checkpoint** immediately after the QR feasibility spike.

### Continue the project if:
- A real phone can reliably scan an address-only Bitcoin QR from the Flipper screen.
- Scanning works in ordinary indoor lighting.
- Scanning does not require a ridiculous angle or distance.
- At least two different devices or apps can read the QR reliably.
- A native segwit bech32 receive address is practical to scan.

### Reconsider or stop the project if:
- Address-only QR is flaky or unreliable.
- Only one phone or app can read it.
- Scanning works only under awkward conditions.
- Bech32 payloads are too dense for reliable scanning.
- The QR must consume so much screen space that the UX becomes miserable.

If this phase fails, do **not** continue building derivation or wallet logic until the QR problem has a credible workaround.

---

## Goals

### Primary goals
- Import an `xpub`-style public key or simple descriptor.
- Derive receive addresses without private keys.
- Show addresses on Flipper Zero as text and QR.
- Support a simple menu-driven UX.
- Keep all receive logic strictly read-only.

### Non-goals for v1
- No seed phrase import.
- No mnemonic generation.
- No private key storage.
- No transaction signing.
- No Lightning.
- No network access directly from Flipper for balance lookup.
- No spending flows.

---

## Security model

### What this app is
- A **receive-only** Bitcoin address viewer and companion.
- A convenience tool for generating receive addresses from public wallet data.
- A deliberately narrower and safer tool than a signing wallet.

### What this app is not
- Not a hardware wallet.
- Not a signer.
- Not a vault.
- Not safe storage for seeds or private keys.

### Why this is safer
- There is no spend path on-device.
- There is no signing flow on-device.
- There is no reason to place secret key material on the Flipper.
- The trust model is easier to explain and easier to audit.

### Security assumptions
- Imported xpubs are **privacy-sensitive**.
- Anyone with the xpub can derive wallet addresses for that account and observe balances and activity.
- Anyone with a seed or private key can spend funds. Bitcoin Receive Only must never accept or store those.

### Rules
- Never implement mnemonic import in this project.
- Never implement signing in this project.
- Never ask the user for a private key.
- Never store secret material on the Flipper.
- Treat this as a receive-only utility only.

---

## Terminology

This project still uses the word `wallet` in some UI labels and roadmap items, but it has a narrow meaning here.

- A `wallet` in this project means a saved receive-only public-data entry.
- It may contain an `xpub`, `zpub`, other extended public key, or a single-sig descriptor.
- It does **not** mean a seed, private key, signer, vault, or full spending wallet.
- The term is used mainly because it is familiar shorthand for users managing multiple receive sources.

When the README or UI says `Wallets`, read that as:
- a list of saved receive-only entries
- each entry representing public derivation data only

---

## Target platform

- **Device:** Flipper Zero
- **Language:** Rust
- **App type:** External `.fap` app stored on SD card
- **Build style:** `no_std`
- **Architecture target:** `thumbv7em-none-eabihf`
- **Framework source:** `flipperzero-rs` template / bindings

Phase 0 must record the exact template revision, crate versions, and Rust nightly used for the first successful build.
Do not leave the project on a floating toolchain or unpinned template revision once the scaffold is proven.

---

## Why Rust

This project uses Rust because:
- It is safer than C for parsing and stateful logic.
- The app is mostly data parsing, derivation, encoding, storage, and UI.
- The Flipper Rust ecosystem is good enough to support an external app.

That said, this is still embedded work:
- Avoid large dependencies.
- Avoid heap-heavy designs.
- Prefer small crates or self-contained modules.
- Assume `no_std`.

---

## High-level feature list

### v1 features
- Import wallet public data from file.
- Parse and validate `xpub` / `zpub` / `tpub` / `vpub`.
- Support one account at a time per wallet entry.
- Derive receive addresses using a configured derivation scheme.
- Display address text.
- Display address QR.
- Move next/previous through address indexes.
- Store wallet metadata on SD card.
- Hide full xpub in the UI by default.

### v1.1 features
- Add support for:
  - BIP44 / legacy (`P2PKH`)
  - BIP49 / wrapped segwit (`P2SH-P2WPKH`)
  - BIP84 / native segwit (`P2WPKH`)
  - BIP86 / taproot (`P2TR`)
- Add testnet support.
- Add simple descriptor parsing for single-sig descriptors.

### Possible later features
- BLE paste/import from phone.
- Optional app PIN.
- Optional balance cache pushed from a phone companion.
- Better QR zoom behavior.
- Descriptor-first import flow.

---

## Who this is for

- People who already have a Bitcoin wallet and only want a dedicated receive display on Flipper Zero.
- People who want public-data-only receive workflows on-device.
- People who want to receive bitcoin on their Flipper without carrying private keys that could be used to drain funds if the device is lost or stolen.
- People who prefer a narrower tool over a full wallet with signing or seed handling.

### Who this is not for
- People looking for a hardware wallet.
- People looking for transaction signing on the Flipper.
- People who want seed phrase import or private key storage.

---

## UX / menu design

### Home
- Wallets
- Import
- Settings
- About

### Wallets
List all saved receive-only wallet entries.

Here, a `wallet` means a saved public-data-only entry, not a signer or secret-bearing wallet.

Selecting a wallet opens:
- Receive Address
- Address List
- Wallet Info
- Rename
- Delete

### Receive Address
Displays:
- Current derivation path
- Current address as text
- QR code view
- Next address
- Previous address
- Mark used

### Address List
Displays a paged list:
- Index
- Truncated address
- Used / unused marker

Select an address for details:
- Full address
- Derivation path
- QR view

### Import
Import options:
- From file on SD
- From inbox folder
- Manual entry later
- BLE paste later

### Settings
- Address type / script type
- Network
- Account number
- Change chain toggle
- Gap limit
- Hide/show xpub
- Optional PIN later

### About
- Version
- Warning that this is receive-only
- Warning that xpubs are privacy-sensitive because anyone with the xpub can derive the wallet's receive addresses and more easily track balances and activity

---

## Data model

Suggested storage root:

```text
/apps_data/bitcoin_receive_only/
```

Suggested files:

```text
/apps_data/bitcoin_receive_only/wallets.json
/apps_data/bitcoin_receive_only/inbox/
/apps_data/bitcoin_receive_only/balances/
```

### `wallets.json`
```json
{
  "version": 1,
  "wallets": [
    {
      "id": "c9c2c4a8",
      "label": "Cold HODL",
      "xpub": "zpub6...",
      "descriptor": null,
      "purpose": 84,
      "coin_type": 0,
      "account": 0,
      "network": "mainnet",
      "next_index": 0,
      "gap_limit": 20,
      "hide_xpub": true,
      "used_indices": [],
      "last_scanned_at": null
    }
  ]
}
```

`used_indices` is the persisted backing field for the UI's "Mark used" action.
`last_scanned_at` is optional metadata and can remain `null` in v1.

If JSON proves too heavy or awkward under `no_std`, replace it in Phase 4 with a simpler line-based or binary format.
Do not keep JSON solely because it appears in this README.

### Accepted import formats

#### Plain text
```text
zpub6...
```

#### JSON
```json
{
  "label": "Cold HODL",
  "xpub": "zpub6...",
  "purpose": 84,
  "account": 0,
  "network": "mainnet"
}
```

#### Optional descriptor later
```text
wpkh([73c5da0a/84h/0h/0h]xpub6.../0/*)
```

This example is schematic.
Descriptor support is later work and should not block early xpub-only phases.

---

## Address derivation scope

### Default
Start with:
- **BIP84**
- Mainnet
- Account `0`
- External chain `0`
- Address index `i`

Default path:
```text
m/84'/0'/0'/0/i
```

### Later path support
- `m/44'/0'/0'/0/i`
- `m/49'/0'/0'/0/i`
- `m/84'/0'/0'/0/i`
- `m/86'/0'/0'/0/i`

### Network support
- Mainnet first
- Testnet later

---

## QR code guidance

The Flipper screen is small, so QR payload size matters.

### Safer QR payloads
- Plain address only
- Avoid long labels in early versions
- Avoid long BIP21 payloads unless tested

### QR rules
- Prefer address-only QR in early phases
- Support quiet zone
- Add a zoom mode if needed
- Validate with multiple real phone cameras

### Human QR test expectations
Each QR phase test should check:
- iPhone can scan it
- Android can scan it
- Wallet app can parse it correctly
- Camera can scan it at a normal distance
- Camera can scan it without weird angle or lighting hacks

If BIP21 URI scanning is unreliable, ship address-only QR first.

---

## Risks

### 1. QR density risk
The screen may be too small for long payloads.

Mitigation:
- Ship address-only QR first.
- Test bech32 addresses early.
- Add URI mode only after hardware validation.

### 2. Crypto correctness risk
Derivation or encoding bugs can produce wrong addresses.

Mitigation:
- Use known test vectors.
- Cross-check with Sparrow, Electrum, or another reference wallet.
- Human verification required before every release.

### 3. Rust embedded dependency risk
Some crates may not work cleanly in `no_std`.

Mitigation:
- Keep dependencies minimal.
- Prefer small, focused crates.
- Replace problematic crates with local code when necessary.

### 4. UI fit risk
Address strings and menus may be cramped.

Mitigation:
- Keep screens simple.
- Use short labels.
- Test on real hardware every phase.

### 5. Privacy misunderstanding risk
Users may confuse receive-only with safe-to-share.

Mitigation:
- Put warnings in README and UI.
- Hide xpub by default.
- Use clear wording: read-only, not private.

### 6. SD card / file handling risk
Imports may fail if folder structure is missing or malformed.

Mitigation:
- Auto-create directories where possible.
- Show clear import errors.
- Keep file formats simple.

### 7. Premature architecture risk
Too much menu and state machinery could be built before proving the core input -> output flow.

Mitigation:
- Add a tracer phase immediately after QR feasibility.
- Delay full menu work until the simplest useful path works on-device.

---

## Human testing policy

Every phase must be tested by a human on a real Flipper Zero.

Exception: Phase 0 is a Docker-based environment/bootstrap phase and can be completed without device testing.

No phase is done until:
- The code builds.
- The `.fap` installs.
- The feature works on-device.
- The phase test checklist is completed.
- The README is updated with results.

Each phase below includes a **Human Test Checklist**. Do not skip it.

---

## Development setup

### Requirements
- Rust toolchain
- Nightly Rust
- `thumbv7em-none-eabihf` target
- `cargo-generate`
- Flipper Zero with microSD card
- USB cable
- qFlipper
- Rust Flipper template / bindings

Record the exact versions used once Phase 0 succeeds. At minimum capture:
- Rust nightly date
- Template repository URL
- Template commit or tag
- Flipper-specific crate versions

### Example setup commands
```bash
docker build -t bitcoin-receive-only-dev .
docker run --rm -it -v "$PWD:/workspace" -w /workspace bitcoin-receive-only-dev
```

### Generate the Rust project inside Docker
```bash
mkdir -p app
docker run --rm -it -v "$PWD:/workspace" -w /workspace \
  bitcoin-receive-only-dev cargo generate \
  --git https://github.com/flipperzero-rs/flipperzero-template.git \
  --name bitcoin_receive_only \
  --destination app \
  --init
```

### Build inside Docker
```bash
docker run --rm -it -v "$PWD:/workspace" -w /workspace \
  bitcoin-receive-only-dev bash -lc 'cd app && cargo build'
```

### Release build inside Docker
```bash
docker run --rm -it -v "$PWD:/workspace" -w /workspace \
  bitcoin-receive-only-dev bash -lc 'cd app && cargo build --release'
```

### Optional Make targets
```bash
make docker-build
make generate
make build
make release
```

### Copy to Flipper
The exact command may vary depending on tooling. A typical flow is:
- Build the `.fap`
- Upload it to the Flipper SD card
- Place it under an app folder such as `/ext/apps/`

If using qFlipper:
- Connect Flipper over USB
- Open File Manager
- Upload the built `.fap` to the SD card
- Navigate on-device to the app and run it

---

## Suggested repository layout

```text
.
├── README.md
├── Cargo.toml
├── rust-toolchain.toml
├── src
│   ├── main.rs
│   ├── ui.rs
│   ├── storage.rs
│   ├── xpub.rs
│   ├── bip32.rs
│   ├── address.rs
│   ├── qr.rs
│   ├── tracer.rs
│   └── model.rs
├── docs
│   ├── test-notes.md
│   └── vectors.md
└── samples
    ├── inbox-example.txt
    ├── wallet-example.json
    └── known-good-addresses.txt
```

---

## Suggested module responsibilities

### `main.rs`
- App entry point
- App lifecycle
- Screen switching
- Global state initialization

### `ui.rs`
- Menus
- Wallet list
- Receive screen
- QR screen
- About screen
- Settings screen

### `storage.rs`
- Create required directories
- Read `wallets.json`
- Write `wallets.json`
- Scan import inbox
- Handle malformed files

### `xpub.rs`
- Parse base58 extended public keys
- Validate version bytes
- Validate network and purpose assumptions
- Store parsed metadata

### `bip32.rs`
- Public child key derivation only
- No private derivation
- Deterministic path walking

### `address.rs`
- Convert derived public keys into addresses
- Bech32 / bech32m / base58 as needed

### `qr.rs`
- Generate QR matrix
- Scale to screen
- Add quiet zone
- Handle long payload fallback

### `tracer.rs`
- Minimal direct flow for early proof-of-life
- Load a file from SD
- Display file contents
- Convert a known payload into a QR
- Bypass full menu/state complexity during early validation

### `model.rs`
- Wallet structs
- Settings structs
- Runtime state structs

---

## Generating a test key for development

Do **not** use a real wallet for development.

Use a throwaway wallet created in a desktop wallet such as Sparrow or Electrum.

### Safe test workflow
1. Create a brand new wallet only for this project.
2. Do not deposit meaningful funds.
3. Export an `xpub` or `zpub` from that wallet.
4. Save the public key into a sample import file.
5. Use the desktop wallet as the reference for address comparison.

### Example development sample file
```text
zpub6...
```

### Rules for test keys
- Never use your real stack.
- Never put real funds at risk.
- Never test with a seed you care about.
- Public test xpubs are acceptable for local verification.

---

## Phase plan

---

## Phase 0 - Environment and scaffold

### Goal
Get a Docker-based Rust Flipper development environment working and prove the scaffold builds inside the container.

### Tasks
- Create a `Dockerfile` that contains the Rust toolchain, nightly, target, and Flipper build dependencies.
- Create a container workflow that mounts the repo and runs all project commands inside Docker.
- Generate the project from the Rust Flipper template inside the container.
- Confirm the scaffold builds inside Docker.
- Produce a `.fap` artifact from the container build.
- Record the exact image/toolchain/template versions used.

### Deliverables
- `Dockerfile` and documented container workflow committed
- Project scaffold committed
- Container build produces a `.fap`
- README updated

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

## Phase 1 - QR feasibility spike

### Goal
Prove that the Flipper screen can display a Bitcoin QR code that real phones can scan reliably.

This is the first real go / no-go checkpoint for the project.

### Tasks
- Do **not** implement xpub import yet.
- Hardcode at least one known-good Bitcoin address payload.
- Render an address-only QR.
- Optionally render a `bitcoin:<address>` URI as a second experiment.
- Add a simple way to switch between:
  - address text
  - address QR
  - optional URI QR
- Keep the app extremely small and direct.

### Suggested test payloads
- A known valid legacy address
- A known valid bech32 address
- Optional: a simple BIP21 URI

### Deliverables
- On-device QR display for known payloads
- Human scan results recorded
- Explicit go / no-go decision

### Human Test Checklist
- [x] iPhone camera scans address-only QR
- [ ] Android camera scans address-only QR
- [x] At least one wallet app scans address-only QR
- [x] Bech32 address QR is practical to scan
- [x] Indoor lighting test passes
- [x] Normal holding distance test passes
- [x] README updated with scan results
- [x] Go / no-go decision recorded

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

## Phase 2 - Minimal tracer flow: load file -> display text -> display QR

### Goal
Before building menus, prove the simplest real data path works:
- read a file from SD,
- show its contents,
- turn a known payload into a QR,
- optionally try a raw xpub text display.

This phase is intentionally ugly if necessary. It exists to remove uncertainty, not to be polished.

### Tasks
- Create a `tracer.rs` path or equivalent stripped-down mode.
- Load a text file from `/apps_data/bitcoin_receive_only/inbox/`.
- Display the raw file contents or a truncated preview on-screen.
- Load a known address from file and render it as a QR.
- Optionally load a raw xpub from file and display part of it as text only.
- Keep this phase free from heavy menu/state architecture.

### Deliverables
- Real SD file input working on-device
- Real payload to QR path working on-device
- Confidence that file loading is not a blocker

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

## Phase 3 - App shell and navigation

### Goal
Implement the menu structure and navigation after the QR and tracer risks are already reduced.

### Tasks
- Build Home screen
- Build Wallets screen
- Build Import screen
- Build Settings screen
- Build About screen
- Add placeholder wallet detail screen

### Deliverables
- Fully navigable UI skeleton
- Dummy values displayed in screens

### Human Test Checklist
- [x] All menus are reachable
- [x] Back navigation works
- [x] No graphical glitches
- [x] Text is readable
- [x] README updated with test notes

### Notes after completion
```text
Summary:
- Replaced the Phase 2 tracer-only runtime with a navigable app shell.
- Added Home, Wallets, Import, Settings, About, and placeholder wallet detail screens.
- Implemented button-driven screen transitions and back navigation.
- Kept the UI intentionally simple so Phase 4 storage work could build on a stable shell.

Files added or changed:
- app/src/main.rs
- app/src/lib.rs
- README.md

Human hardware test results:
- Date: 2026-03-16
- Device: Flipper Zero
- All menu screens were reachable on-device.
- Back navigation worked correctly.
- No graphical glitches were reported during navigation.
- Text was readable enough to proceed.

Practical conclusion:
- The app shell is good enough to build storage and import plumbing on top of it.
- Proceed to Phase 4.
```

---

## Phase 4 - Storage and import plumbing

### Goal
Read and write wallet metadata on SD card.

### Tasks
- Create `/apps_data/bitcoin_receive_only/` if missing
- Load `wallets.json`
- Save `wallets.json`
- Scan `/apps_data/bitcoin_receive_only/inbox/`
- Parse basic plain-text import files
- Add placeholder wallet entry from imported file
- Persist per-address "mark used" state

### Deliverables
- Wallet import from file works at a plumbing level
- Wallets persist across app restarts

### Human Test Checklist
- [ ] App creates folders if needed
- [ ] Imported wallet appears in list
- [ ] Restarting app preserves wallet list
- [ ] Bad file shows useful error
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## Phase 5 - Xpub parsing and validation

### Goal
Properly parse extended public keys and reject bad input.

### Tasks
- Parse base58 extended public keys
- Support `xpub`, `zpub`, `tpub`, `vpub`
- Validate version bytes
- Validate checksum
- Store parsed metadata in memory
- Show parsed summary in Wallet Info

### Deliverables
- Correct parser for supported public key formats
- Clear errors for invalid imports

### Human Test Checklist
- [ ] Valid xpub imports successfully
- [ ] Invalid xpub is rejected
- [ ] Wrong network prefix is detected
- [ ] Wallet Info shows expected metadata
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## Phase 6 - BIP32 public derivation

### Goal
Derive child public keys from imported extended public keys.

### Tasks
- Implement public child derivation only
- Walk derivation paths for account / chain / index
- Support the default receive chain
- Verify derivation against a desktop reference wallet

### Deliverables
- Deterministic derived child public keys for known inputs

### Human Test Checklist
- [ ] Derived key at index 0 matches reference wallet
- [ ] Derived key at index 1 matches reference wallet
- [ ] Derived key at index 5 matches reference wallet
- [ ] Reopening app gives same results
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## Phase 7 - Bitcoin address encoding

### Goal
Convert derived public keys into actual Bitcoin addresses.

### Tasks
- Start with BIP84 native segwit
- Encode `bc1...` addresses correctly
- Later support additional script types
- Compare addresses against reference wallet

### Deliverables
- Correct receive addresses for supported mode

### Human Test Checklist
- [ ] Index 0 address matches reference wallet
- [ ] Index 1 address matches reference wallet
- [ ] Index 5 address matches reference wallet
- [ ] Displayed text is readable
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## Phase 8 - End-to-end receive flow

### Goal
Complete the main user flow: import wallet, select receive address, show QR, move next/prev.

### Tasks
- Hook import + parsing + derivation + address display together
- Add Next / Prev index controls
- Store `next_index`
- Add mark used toggle
- Make wallet list usable end-to-end

### Deliverables
- Functional v1 receive flow

### Human Test Checklist
- [ ] Import wallet
- [ ] Open wallet
- [ ] See address text
- [ ] See QR
- [ ] Move to next address
- [ ] Restart app and confirm index persistence
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## Phase 9 - Hardening and cleanup

### Goal
Improve safety, polish, and maintainability.

### Tasks
- Add hidden xpub display mode
- Improve errors
- Improve import validation
- Improve UI text
- Add optional PIN if practical
- Clean up code structure
- Add sample files and docs

### Deliverables
- More stable and safer v1

### Human Test Checklist
- [ ] Errors are understandable
- [ ] xpub is hidden by default
- [ ] No obvious crash paths remain
- [ ] App feels usable on-device
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## Phase 10 - Optional companion features

### Goal
Add only after core receive-only behavior is stable.

### Options
- BLE paste/import
- Balance cache pushed from a phone
- Descriptor parsing
- Additional script types
- Better QR / zoom behavior

### Human Test Checklist
- [ ] Feature works on-device
- [ ] Feature does not expand trust model incorrectly
- [ ] README updated with test notes

### Notes after completion
```text
TODO: fill in when phase is complete
```

---

## AI agent instructions

When implementing this project:

1. Respect the phase order.
2. Do not jump ahead.
3. Do not add private key support.
4. Do not add seed import.
5. Do not add signing.
6. Keep dependencies small and embedded-friendly.
7. Prefer code that is easy for a human to audit.
8. After each phase:
   - update this README
   - summarize what changed
   - list files added or changed
   - list human test steps
   - list open issues

### Additional instruction for early phases
For Phases 1 and 2, prefer **direct tracer code** over a polished app architecture.
The priority is proving:
- QR viability
- file loading viability
- text display viability

Do not over-engineer menus or state management before those are proven.

---

## Definition of done for v1

v1 is done when:
- A human can import a throwaway xpub from file.
- The app derives the same addresses as a reference wallet.
- The app displays a receive address as text.
- The app displays a scannable QR for that address.
- The app persists wallet metadata on SD.
- The app never asks for or stores secret keys.
- The README has been updated phase by phase with real hardware test notes.

---

## Open questions to resolve during implementation

- Which Rust crates work best under `no_std` for:
  - base58
  - bech32 / bech32m
  - HMAC-SHA512
  - RIPEMD160
- Whether QR rendering should be custom or crate-based.
- Whether BIP21 URI mode is viable on the screen or if address-only should remain default.
- Whether a PIN is worth the complexity in v1.
- Whether descriptor support belongs in v1 or v1.1.
- Whether `wallets.json` remains acceptable on-device after Phase 4 validation or should be replaced with a simpler storage format.

---

## License

Choose a license before the first public release or external distribution of source or binaries.
Until then, treat the project as unlicensed and not ready for redistribution.
