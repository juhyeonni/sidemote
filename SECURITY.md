# Security

A connected phone controls the whole Mac, so treat the code like a password. The app has not had an
independent audit.

## Reporting a problem

Please do not open a public issue. Use **Security > Report a vulnerability** on the GitHub page of this
repository. Describe what an attacker needs, what they gain, and how to reproduce it.

## How it protects you

- Everything the phone sends is encrypted with [Noise](https://noiseprotocol.org) (`NNpsk0`, X25519,
  ChaCha20-Poly1305). The code is the shared secret and never crosses the network. Each connection has
  fresh keys, so a code that leaks later does not open recorded traffic.
- Phones can only connect over Wi-Fi or Ethernet networks you allowed. Networks are told apart by their
  router, and VPN addresses are never answered.
- **New code** in the window cuts off every phone and makes the old code useless.
- The Mac shows a label whenever a phone connects, and the window lists the connected ones.
- The hardened runtime keeps other programs from loading code into the app and using its permission.

## Known limits

- The page is sent over plain HTTP, because phones do not trust a certificate made at home. Someone who can
  change traffic while the phone loads it, not just read it, could send a different page and learn the code.
  **Use Sidemote only on networks you trust.**
- A program running as the same user can read the code from `~/Library/Application Support/sidemote`.
