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
- [ ] Phase 3 - App shell and navigation *(code complete - on-device test pending)*
- [ ] Phase 4 - Storage and import plumbing *(code complete - on-device test pending)*
- [ ] Phase 5 - Xpub parsing and validation *(code complete, vector-tested - on-device test pending)*
- [ ] Phase 6 - BIP32 public derivation *(code complete, vector-tested - on-device test pending)*
- [ ] Phase 7 - Bitcoin address encoding *(code complete, vector-tested - on-device test pending)*
- [ ] Phase 8 - End-to-end receive flow *(code complete - on-device test pending)*
- [ ] Phase 9 - Hardening and cleanup *(mostly complete - PIN deferred, on-device test pending)*
- [ ] Phase 10 - Optional companion features

Phases 3-9 were implemented in one combined pass (2026-06-09) with the
owner's approval, deviating from strict phase-by-phase ordering. The
correctness-critical work (parsing, derivation, encoding) is verified by
host-run tests against official BIP32/BIP84/BIP173 vectors on every build.
The single consolidated hardware session that closes these phases is
documented in [docs/test-notes.md](docs/test-notes.md). No phase checkbox
above gets ticked until that session passes on a real Flipper Zero.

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

Storage root (auto-created on first launch):

```text
/apps_data/bitcoin_receive_only/
/apps_data/bitcoin_receive_only/wallets.txt
/apps_data/bitcoin_receive_only/inbox/
```

### `wallets.txt` (implemented format)

Phase 4 took this README's standing offer to drop JSON: the store is a
line-based `key=value` format that parses with zero heap allocation and
is trivially human-auditable on the SD card.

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

- `used` is the persisted backing for the UI's "Mark used" action
  (tracked for indices 0-127).
- `hide_xpub` is the global Settings toggle.
- Network, script type, and derivation metadata are re-derived from the
  xpub itself on every load; corrupt or invalid wallet blocks are skipped
  with a notice rather than wedging the app.
- Limits: 8 wallets, 20-char labels, next_index <= 999999.

### Accepted import formats (implemented)

Drop a `.txt` file in the inbox folder. The first line without an `=` is
the key; optional `label=` and `account=` lines may appear anywhere;
`#` lines are comments.

#### Plain text
```text
zpub6...
```

#### Plain text with metadata
```text
# my cold wallet
label=Cold HODL
zpub6...
account=0
```

Import rules:
- `xpub`/`zpub` (and `tpub`/`vpub` testnet) accepted; private keys
  (`xprv`/`zprv`) and wrapped-segwit keys (`ypub`/`upub`) are refused
  with an explanation.
- v1 derives BIP84 P2WPKH only. A generic `xpub`/`tpub` is treated as a
  BIP84 account key and Wallet Info shows "BIP84 assumed".
- `account=` is display metadata; when absent it is read from the key's
  own child number (account-level keys carry it).
- Files over 2 KB are refused before reading.

#### Optional descriptor later
```text
wpkh([73c5da0a/84h/0h/0h]xpub6.../0/*)
```

Descriptor support remains future (v1.1+) work.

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

For the combined Phases 3-9 implementation pass, the per-phase checklists
are consolidated into one ordered on-device session:
**[docs/test-notes.md](docs/test-notes.md)**. Completing that session (and
recording results in the phase notes) is what closes Phases 3-9.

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

### Pinned versions (as of the Phase 3-9 pass, 2026-06-09)

- Rust toolchain: `nightly-2025-08-31` (pinned in `app/rust-toolchain.toml`
  AND baked into the Docker image so container runs need no download)
- Target: `thumbv7em-none-eabihf`
- `flipperzero` / `flipperzero-sys` / `flipperzero-rt` 0.16.0
- `qrcodegen-no-heap` 1.8.1
- Crypto (pure Rust, `no_std`, no alloc): in-tree secp256k1 point math
  (`app/src/field.rs`, `app/src/curve.rs` - a port of the trezor-crypto
  approach; MIT, (c) 2013 Dzetkulic & Rusnak), `sha2` 0.10.9,
  `ripemd` 0.1.3, `hmac` 0.12.1
- `app/Cargo.lock` is committed; builds are reproducible from it
- Footprint: 76,150 B resident (text+data+bss, measured with `size` on
  the release `.fap`) + 8 KiB app stack; `.fap` file 105,796 B

Because this app handles public data only, constant-time crypto is not a
requirement, which is what allows the small variable-time in-tree
secp256k1 (native 32-bit limbs, table-free scalar mult). The earlier
`k256` dependency was either too slow (opt-level=z froze the UI for
minutes per derivation) or too big to load (opt-level=2 OOM'd the
Flipper); see the 2026-06-26 session in `docs/test-notes.md`.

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
make docker-build   # build/rebuild the dev image (pinned nightly baked in)
make build          # debug build
make release        # release .fap
make test           # host-run unit + vector tests (run before any flash)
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

## Repository layout (actual)

```text
.
├── README.md
├── Dockerfile / Makefile        # containerized build workflow
├── app
│   ├── Cargo.toml / Cargo.lock / rust-toolchain.toml
│   └── src
│       ├── main.rs              # device layer: screens, input, SD glue
│       ├── lib.rs               # FixedCString, ByteWriter, shared utils
│       ├── base58.rs            # base58check decode
│       ├── bech32.rs            # BIP173 segwit v0 encode
│       ├── field.rs             # secp256k1 base field (in-tree, no k256)
│       ├── curve.rs             # secp256k1 points: mul/add/(de)compress
│       ├── bip32.rs             # xpub parse/validate + CKDpub
│       ├── address.rs           # P2WPKH encoding
│       ├── hashes.rs            # sha256d / hash160 / hmac-sha512
│       └── wallet.rs            # wallet model, wallets.txt, import parse
├── docs
│   ├── test-notes.md            # consolidated on-device test plan
│   └── vectors.md               # provenance of every test vector
└── samples
    ├── inbox-example.txt        # safe public test zpub, ready to import
    └── known-good-addresses.txt # what the app must display for it
```

The split is deliberate: everything in `lib.rs`-reachable modules is pure
and host-tested; `main.rs` is the only file that touches Flipper FFI.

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
- [ ] All menus are reachable
- [ ] Back navigation works
- [ ] No graphical glitches
- [ ] Text is readable
- [ ] README updated with test notes

### Notes after completion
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

## Open questions - resolved during implementation

- Crates under `no_std`:
  - base58: **hand-rolled decode-only** (~100 lines, fixed buffers; existing
    crates want alloc or pull more than needed)
  - bech32: **hand-rolled BIP173 v0 encode-only** (~120 lines, fully
    vector-pinned; the bech32 crate's no-alloc API wasn't worth the dep)
  - HMAC-SHA512 / SHA256: **RustCrypto `hmac` + `sha2`** (no_std clean)
  - RIPEMD160: **RustCrypto `ripemd`**
  - secp256k1 point math: **in-tree port** (`field.rs` + `curve.rs`,
    trezor-crypto approach, MIT). `k256` was the original choice but on
    the Cortex-M4 it was either too slow (opt-level=z) or too big to
    load (opt-level=2) - the "hand-rolled fallback plan" turned out to
    be needed after all (2026-06-26)
- QR rendering: **crate-based** (`qrcodegen-no-heap`), settled in Phase 1.
- BIP21 URI mode: viable per Phase 1 testing, but v1 ships **address-only
  QR** as the default and only mode.
- PIN: **not in v1** - complexity not justified for public data.
- Descriptor support: **v1.1+**.
- `wallets.json`: **replaced** with line-based `wallets.txt` (see Data
  model section).

---

## License

Choose a license before the first public release or external distribution of source or binaries.
Until then, treat the project as unlicensed and not ready for redistribution.
