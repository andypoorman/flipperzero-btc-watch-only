# Security policy

Bitcoin Receive Only shows receive addresses derived from an imported
extended public key. A bug that produces a wrong address could send someone's
funds to an address nobody controls, so we treat derivation, parsing and
encoding bugs as security issues, not just ordinary bugs.

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Report them
privately through GitHub's
[private vulnerability reporting](https://github.com/andypoorman/flipperzero-btc-watch-only/security/advisories/new)
for this repository.

Helpful details:

- what you saw versus what you expected (for a wrong address: the public
  xpub/zpub, the derivation index, and the address a reference wallet shows);
- the app version or commit, and your Flipper firmware version;
- steps to reproduce.

**Never send a seed phrase, mnemonic, or private key**, not even a "test"
one you think is unused. This project never needs secret material, and a
report that asks you for it is not from us.

You should get an acknowledgement within a week. Fixes are released as soon
as they are verified, and reporters are credited unless they prefer not to be.

## Scope

In scope:

- incorrect address derivation or encoding (BIP32, BIP84, bech32);
- xpub/zpub parsing bugs, including any way a private extended key
  (`xprv`/`zprv`/...) is accepted instead of rejected;
- leaks of the imported xpub contrary to the hide-by-default setting;
- memory-safety problems in the app.

Out of scope:

- `app/secp256k1-vartime/` being variable-time. It only ever processes
  public data, by design; see its README.
- Attacks that require an attacker to already control the Flipper or its
  SD card.

## Supported versions

Only the latest commit on `main` is supported until the first tagged release.
