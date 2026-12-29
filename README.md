# Sidemote

**Your phone is the remote for your Mac.** Cursor, keyboard, slides and media, with nothing to install on
the phone.

[![A finger on the phone moves an orange cursor on the Mac and presses a button](docs/tutorial.webp)](https://juhyeonni.github.io/sidemote/)

**[See how it works in four steps](https://juhyeonni.github.io/sidemote/)**

- **Its own cursor.** Point, click and type in any window while your mouse and the front app stay put.
- **Made to use without looking.** Real trackpad gestures, and the Mac shows what happened beside the cursor.
- **Private.** No account, no cloud, and an encrypted connection.

## Install

Needs macOS 13 or later.

1. Install it with [Homebrew](https://brew.sh):

   ```sh
   brew install --cask juhyeonni/tap/sidemote
   ```

   Or download `Sidemote.zip` from [Releases](https://github.com/juhyeonni/sidemote/releases), unzip it, and
   move Sidemote to Applications.
2. Open it. macOS blocks it, because it is not notarized by Apple. Go to System Settings > Privacy &
   Security, scroll down and choose **Open Anyway**.
3. Turn on **Sidemote** in System Settings > Privacy & Security > Accessibility.
4. Press **Allow this network** in the window, if you trust it.
5. Scan the code with your phone.

To start it at login, add it in System Settings > General > Login Items.

With Homebrew, `brew upgrade --cask sidemote` updates it and `brew uninstall --cask sidemote` removes it.

<details>
<summary>Build it yourself</summary>

Needs [Rust](https://rustup.rs) 1.92 or later and the Xcode command line tools.

```sh
git clone https://github.com/juhyeonni/sidemote
cd sidemote
./install.sh
```

Then follow steps 3 to 5. This one starts at login. `./install.sh --remove` uninstalls it.
</details>

## Use

![The mode panel, slides and media on a phone](docs/phone.png)

| On the phone | On the Mac |
| --- | --- |
| Move, tap, two-finger tap | Move, click, right click |
| Two fingers, or one along the right edge | Scroll |
| Pinch | Zoom |
| Swipe in from the left / right edge | Back / forward |
| Flick the bottom bar left, up, right, down | Keyboard, slides, media, cursor |

Everything else is in the [guide](docs/guide.md).

## Good to know

- A connected phone controls the whole Mac. Use Sidemote only on networks you trust, and see
  [SECURITY.md](SECURITY.md) for what it protects against.
- The second cursor and zoom rely on undocumented parts of macOS, so an update may break them.
- It is developed on macOS 27 with an iPhone. Android, Intel Macs and older versions are untested.

## License

[MIT](LICENSE), with [third-party notices](THIRD_PARTY_NOTICES.md). To build or change it, see
[CONTRIBUTING.md](CONTRIBUTING.md).
