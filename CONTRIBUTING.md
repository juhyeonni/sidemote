# Contributing

```sh
./bundle.sh                              # builds dist/Sidemote.app
./bundle.sh --release                    # the same for every Mac, as a zip
cargo test
cd web && npm ci && npm test
```

## Signing

Without a certificate the app is signed ad hoc, and macOS forgets the Accessibility permission on every
rebuild. To keep it, create a code signing certificate named `Sidemote Signing` in Keychain Access
(Certificate Assistant > Create a Certificate, type Code Signing), or set `SIGN_IDENTITY` to one you have.

## Where things are

| Where | What |
| --- | --- |
| `src/server.rs`, `src/channel.rs`, `src/network.rs` | Connections, encryption, allowed networks |
| `src/motion.rs` | Smooths phone input to the frame rate, momentum |
| `src/mouse.rs`, `src/separate.rs` | Mac input events, the second cursor |
| `src/phone.html`, `src/window.html` | The page on the phone and the window on the Mac |
| `src/text.js` | Translations. `npm test` finds missing ones |
| `web/noise.js` | The phone's side of the encryption. `npm run build` turns it into `src/noise.min.js` |

The app listens on port 8787. The code and the allowed networks are in
`~/Library/Application Support/sidemote`.
