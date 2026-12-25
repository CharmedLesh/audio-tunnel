# Audio Tunnel

Plays your PC's sound on your iPhone over Wi-Fi, with as little delay as possible. From the phone it can go on to headphones or a Bluetooth speaker. While a phone is connected, the PC itself stays silent.

<p align="center">
  <img src="https://drive.google.com/thumbnail?id=1xAEuPYvAZwNI-g-TyUtbTtGxzBDfe9E-&amp;sz=w1000" height="520" alt="The Windows app with a phone connected: 22 ms of delay, 7 ms of it Wi-Fi and buffer, 15 ms the phone's sound output">
  <img src="https://drive.google.com/thumbnail?id=1uIFGW3KDlJFqZ_6czMyyXiwmBK7BQKGU&amp;sz=w1000" height="520" alt="The iPhone app playing the PC's sound through the iPhone speaker with 21 ms of delay">
</p>

**[Download the latest version](https://github.com/CharmedLesh/audio-tunnel/releases/latest)**

This is an early test version for Windows 10/11 and iPhone. Personal and other non-commercial use only, see [Licence](#licence).

## Install

You need a Windows PC and an iPhone on the same network, with any VPN off.

### Windows

1. Download `Audio-Tunnel-…-Windows-x64-setup.exe` and run it. It asks for administrator rights, because it adds a firewall rule that lets in connections from your local network only.
2. The installer isn't signed yet, so Windows may show "Windows protected your PC". Check that you downloaded it from this page, then choose **More info → Run anyway**.
3. Open **Audio Tunnel** from the Start menu. A small window with a QR code appears next to the clock.

   <p align="center">
     <img src="https://drive.google.com/thumbnail?id=1ejCCZBeDWFOss7oKp5TRCBGSV0uH_pze&amp;sz=w1000" height="400" alt="The Windows app with the QR code, recent phones and settings">
   </p>

### iPhone

The app isn't in the App Store yet. You install it with your own free Apple ID:

1. Download `Audio-Tunnel-…-iPhone-unsigned.ipa` on the PC.
2. Install [Sideloadly](https://sideloadly.io), connect the iPhone with a cable, drag the file in and click **Start**.
3. On the iPhone, trust your Apple ID in **Settings → General → VPN & Device Management**. If iOS asks for it, also turn on **Settings → Privacy & Security → Developer Mode**.
4. Open Audio Tunnel, tap **Scan code** and point the camera at the code on the PC. Allow access to the camera and the local network.

   <p align="center">
     <img src="https://drive.google.com/thumbnail?id=1g-EtwQX6WWsrsJ348bOZZPi4jJtkqToa&amp;sz=w1000" height="520" alt="The iPhone app before the first connection, with three steps and the Scan code button">
   </p>

A free Apple ID signs the app for 7 days. After that, install it again the same way.

## Good to know

- The sound isn't encrypted on its way through your network. Use it on networks you trust.
- The link and QR code contain a key. Anyone on your network who has it can listen. To change it, quit the app and delete `%APPDATA%\audio-tunnel\key.bin`.
- The PC's sound returns 3 seconds after the phone disconnects, or at once when you quit. To hear both, turn on **Play on this PC too**.
- Both apps are in English, Ukrainian and Russian. The simple page that opens if you follow the link in a browser is only in Russian for now.

## Delay

| Phone output | Delay | Of which |
|---|---|---|
| iPhone speaker | 20–22 ms | 15 ms is the iPhone's sound output |
| Bluetooth speaker | 96–118 ms | 88 ms is Bluetooth itself |

Measured on one iPhone over home Wi-Fi. The app calculates these numbers; they weren't measured with a microphone.

Both apps show where the delay comes from, here with a Bluetooth speaker:

<p align="center">
  <img src="https://drive.google.com/thumbnail?id=1fOBKTvc6Pyg2jOcnUqYOKYW5Gu6iHXcw&amp;sz=w1000" height="520" alt="The Windows app with a Bluetooth speaker: 96 ms of delay, 88 ms of it Bluetooth">
  <img src="https://drive.google.com/thumbnail?id=1-UUmmw1gFtOQM46BrxhohzaBOcWR0J2_&amp;sz=w1000" height="520" alt="The iPhone app with a Bluetooth speaker: 96 ms of delay, 88 ms of it Bluetooth">
</p>

## How it works

| Part | Technology | Why |
|---|---|---|
| Capture on Windows | Rust, WASAPI loopback, `IAudioClient3` | Direct access to the system's sound, without a driver |
| Transport | UDP, uncompressed PCM | A lost packet doesn't hold up the next ones, and there is no codec delay |
| iPhone sound | Swift, `AVAudioEngine`, own jitter buffer in C++ | Control over the buffer size, works in the background |
| Interface | Tauri 2 on Windows, React Native and Expo on iPhone | Sound never passes through JavaScript |

- `pc`: the Windows app
- `mobile`: the iPhone app
- `mobile/modules/tunnel-audio/ios/core`: protocol and buffer in C++, ready to share with Android

## Development

### Windows app

Needs Rust and Node.js.

```powershell
cd pc
cargo run
npx @tauri-apps/cli@2 build
```

The installer appears in `pc/target/release/bundle/nsis`. To capture a certain output: `cargo run -- --device "S/PDIF"`. To measure the transport without a phone: `node tools/measure.mjs "<link>"`.

### iPhone app

Swift is compiled in the Expo cloud (EAS), so no Mac is needed. To use your own Expo account, remove `owner` and `extra.eas` from `mobile/app.json` first.

```powershell
cd mobile
npm install
npx eas-cli build -p ios --profile unsigned
```

`npm run web` shows the interface in a browser with made-up sound and numbers. Choose the state in the address: `?scene=speaker`, `bluetooth`, `waiting` or `lost`.

### Checks

```powershell
cd pc; cargo test
powershell -ExecutionPolicy Bypass -File mobile/modules/tunnel-audio/tests/run.ps1
cd mobile; npx tsc --noEmit; npx expo-doctor
```

After changing dependencies, run `python tools/third_party.py`.

## Licence

Copyright (c) 2026 CharmedLesh. The source code and the builds are under the [PolyForm Strict License 1.0.0](LICENSE).

- **Allowed:** using the apps for personal, hobby, study, testing and other non-commercial purposes.
- **Not allowed:** any commercial use, changing the software, or sharing copies or changed versions.

In addition, you may build the apps from this source and sign the iPhone app with your own Apple ID, in both cases only to use them on your own devices for a purpose the licence permits.

This is a summary; the licence text is what counts. For anything else, including commercial use, ask first by [opening an issue](https://github.com/CharmedLesh/audio-tunnel/issues).

The open-source parts used by the apps keep their own licences: [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
