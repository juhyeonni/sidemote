# Security

A phone that connects to Phone Trackpad controls the whole Mac, so reports are very welcome.

Please do not open a public issue. Use **Security > Report a vulnerability** on the GitHub page of
this repository. Describe what an attacker needs, what they gain, and how to reproduce it.

## What the app is meant to withstand

- Someone on the same network who records traffic, replays it, or changes it in transit once the
  phone has loaded the page.
- Phones without the current code, networks the user has not allowed, and web pages of other sites.
- Other programs on the Mac that try to load code into the app.

## Known limits

- The page is sent over plain HTTP. Someone who can change traffic while the phone loads it could
  send a different page and learn the code.
- A program running as the same user can read the code from
  `~/Library/Application Support/phone-trackpad`.
