# Phone Trackpad

Use a phone as a trackpad, keyboard and remote for a Mac. The phone only needs its browser: scan a
code and go.

![The trackpad panel, slides and media on a phone](docs/phone.png)

- **A second cursor.** The phone moves its own orange cursor. It clicks, scrolls and types in any
  window, while the mouse and the front app stay where they are.
- **Real gestures.** Scrolling with momentum, pinch to zoom, back and forward, desktops, drag.
- **Made to use without looking.** Flick the bar to change modes. The Mac shows what happened beside
  the cursor.
- **Private.** No account, no server, no tracking. The connection is encrypted.

## Install

You need macOS 13 or later on Apple silicon or Intel, [Rust](https://rustup.rs) 1.92 or later, and the
Xcode command line tools. It is developed on macOS 27 and an iPhone; other combinations are untested.

```sh
git clone <this repository>
cd phone-trackpad
./install.sh
```

This puts the app in `/Applications` and starts it at login. `./install.sh --remove` undoes both. To
try it without installing, run `./bundle.sh` and open `dist/Phone Trackpad.app`.

1. Allow **Phone Trackpad** in System Settings > Privacy & Security > Accessibility. It needs this to
   move the cursor.
2. Press **Allow this network** in its window, if you trust the network.
3. Scan the code with the phone. For a full screen, add the page to the home screen.

The window closes once the phone connects, and the app keeps running. Open it again to see the code.

### Signing

Without a certificate the app is signed ad hoc, and macOS forgets the Accessibility permission on every
rebuild. To keep it, create a code signing certificate named `Phone Trackpad Signing` in Keychain Access
(Certificate Assistant > Create a Certificate, type Code Signing), or set `SIGN_IDENTITY` to one you have.

## Gestures

| Gesture | Action |
| --- | --- |
| One finger | Move |
| Tap / double tap | Click / double click |
| Tap, touch again, pause until the pad changes color, then move | Drag |
| Two-finger tap | Right click |
| Two fingers up or down, or one along the right edge | Scroll |
| Two fingers apart / together | Zoom in / out |
| Two-finger double tap | Smart zoom |
| One finger inward from the left / right edge | Back / forward |
| Two-finger swipe right / left | Back / forward |
| Three fingers left / right | Switch desktop |
| Three fingers up / down | Mission Control / App Exposé |

## Modes

Flick the bar at the bottom: left for the keyboard, up for slides, right for media, down for the cursor.
Hold it to see the directions, or tap it for all modes and settings.

- **Cursor**: the trackpad. *Second cursor* turns the orange cursor on or off, and *Scroll only* makes one
  finger scroll anywhere.
- **Keyboard**: types with the phone keyboard, plus esc, tab and arrows. With the second cursor on, text
  goes to the app it last clicked.
- **Slides**: next and previous slide, a timer, blank screen and exit, for the front app. Press and move
  for a red pointer. A silent looping video keeps the phone awake.
- **Media**: play, skip, mute and volume, for whichever app is playing.

*Button haptics* makes the slide and media buttons tick on an iPhone.

The phone page follows the language of the phone, the rest that of the Mac: English, Korean or Japanese.

## Security

A connected phone controls the whole Mac, so treat the code like a password.

- Everything the phone sends is encrypted with [Noise](https://noiseprotocol.org) (`NNpsk0`, X25519,
  ChaCha20-Poly1305). The code is the shared secret and never crosses the network. Each connection has
  fresh keys.
- The page itself still comes over plain HTTP, because phones do not trust a certificate made at home.
  Someone who can change traffic on the network, not just read it, could send your phone a page that gives
  the code away. **Use the app only on networks you trust.**
- Phones can only connect over Wi-Fi or Ethernet networks you allowed. Networks are told apart by their
  router, and VPN addresses are never answered.
- **New code** in the window cuts off every phone and makes the old code useless.
- The Mac shows a label whenever a phone connects, and the window lists the connected ones.

The app has not had an independent audit. See [SECURITY.md](SECURITY.md) to report a problem.

## Limits

- The second cursor and zoom rely on undocumented parts of macOS, so an update may break them. For the same
  reason the app cannot be in the App Store.
- With the second cursor, hover effects, moving windows by their title bar, and dragging between apps or
  inside Chromium-based apps do not work. Turn it off for those.
- Menus and the desktop only react to the system cursor, so a click there borrows it for a moment.

## Development

```sh
cargo test
cd web && npm ci && npm test
```

| Where | What |
| --- | --- |
| `src/server.rs`, `src/channel.rs`, `src/network.rs` | Connections, encryption, allowed networks |
| `src/motion.rs` | Smooths phone input to the frame rate, momentum |
| `src/mouse.rs`, `src/separate.rs` | Mac input events, the second cursor |
| `src/phone.html`, `src/window.html` | The page on the phone and the window on the Mac |
| `src/text.js` | Translations; `npm test` finds missing ones |
| `web/noise.js` | The phone's side of the encryption. `npm run build` turns it into `src/noise.min.js` |

The app listens on port 8787. The code and the allowed networks are in
`~/Library/Application Support/phone-trackpad`.

## License

[MIT](LICENSE). Icons and libraries of others are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
