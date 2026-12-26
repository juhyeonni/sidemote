# phone-trackpad

Use a phone as a trackpad for a Mac. The phone only needs a browser.

    ./bundle.sh
    open "dist/Phone Trackpad.app"

The window closes by itself once a phone connects. Closing it keeps the app running; open the app again to get the window back, or press
종료 to quit.

To install it in /Applications and start it at login, run `./install.sh`. To undo that, run
`./install.sh --remove`.

Allow Phone Trackpad in System Settings > Privacy & Security > Accessibility, then
scan the QR code in the window with a phone on the same network.

`bundle.sh` signs with the `Phone Trackpad Signing` certificate in the login keychain,
which keeps that permission across rebuilds. Without the certificate it signs ad hoc and
the permission is lost on every rebuild. Set `SIGN_IDENTITY` to use another certificate.

| Gesture | Action |
| --- | --- |
| One finger | Move |
| Tap / double tap | Click / double click |
| Tap, touch again, pause until the pad changes color, then move | Drag |
| Two fingers | Scroll |
| One finger inward from the left / right edge | Back / forward |
| Two-finger quick flick right / left | Back / forward |
| Two fingers apart / together | Zoom in / out |
| Two-finger double tap | Zoom to what is under the cursor |
| Two-finger tap | Right click |
| Three fingers left / right | Switch desktop |
| Three fingers up / down | Mission Control / App Exposé |

The bar at the bottom switches the mode without looking: flick left for the keyboard, up for
presenting, right for media and down for the cursor. Hold it to see the directions, or tap it for
the full list. The Mac names the new mode beside the cursor.

- **커서**: the trackpad. Slide along the right edge to scroll with one finger.
- **키보드**: opens the phone keyboard and types on the Mac, with esc, tab and arrow keys. With the
  second cursor on, text goes to the app it last clicked.
- **프레젠테이션**: next and previous slide, a timer, blank screen and exit, for the front app. Press and
  move for a red pointer. A silent looping video keeps the phone awake.
- **미디어**: play, skip, mute and volume, for whichever app is playing.

"버튼 햅틱" in the list makes the presentation and media buttons tick on an iPhone (off by default).

"스크롤 전용" in the list makes one finger scroll instead of moving the cursor. Taps still click,
except while the page is coasting, when a tap only stops it.

"별도 커서" in the list turns the second, orange cursor on (default) or off. It clicks, drags and
scrolls the window below it without moving the system cursor or changing the front app.
It relies on undocumented event fields, so a macOS update may break it. Hover effects
and drags between apps do not work in this mode. Clicks on menus and the desktop borrow
the system cursor for a moment.

## Security

A connected phone controls the whole Mac, so treat the QR code like a password.

- Everything the phone sends is encrypted with
  [Noise](https://noiseprotocol.org) (`NNpsk0`, X25519, ChaCha20-Poly1305). The code is the shared
  secret and never crosses the network. Each connection has fresh keys.
- The page itself still comes over plain HTTP, because phones do not trust a certificate made at
  home. Someone who can change traffic on the network, not just read it, could send your phone a
  page that gives the code away. Use the app only on networks you trust.
- Phones can only connect over Wi-Fi or Ethernet networks you allowed in the window. Networks are
  told apart by their router, and VPN addresses are never answered.
- 새 QR 만들기 in the window cuts off every phone and makes the old code useless.
- The Mac shows a label whenever a phone connects, and the window lists the connected ones.

The app listens on port 8787. The code and the allowed networks are kept in
`~/Library/Application Support/phone-trackpad`.

`src/noise.min.js` is the phone's side of the encryption, built from `web/noise.js` with
`cd web && npm ci && npm run build`.
