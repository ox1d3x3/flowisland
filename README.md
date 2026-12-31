<div align="center">

<img src="docs/icon.png" width="88" alt="">

# FlowIsland

**A live island for Windows 11**

Notifications, music, volume, timers and wireless batteries<br>in one small, fluid shape at the top of your screen.

[![Release](https://img.shields.io/github/v/release/ox1d3x3/flowisland?style=flat-square&label=release&color=2f81f7)](https://github.com/ox1d3x3/flowisland/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/ox1d3x3/flowisland/FlowIsland-app.zip?style=flat-square&displayAssetName=false&label=downloads&color=2ea043)](https://github.com/ox1d3x3/flowisland/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/ox1d3x3/flowisland/build.yml?branch=main&style=flat-square&label=CI)](https://github.com/ox1d3x3/flowisland/actions/workflows/build.yml)
[![Last commit](https://img.shields.io/github/last-commit/ox1d3x3/flowisland/main?style=flat-square&label=updated)](https://github.com/ox1d3x3/flowisland/commits/main)
[![Open issues](https://img.shields.io/github/issues/ox1d3x3/flowisland?style=flat-square&label=issues)](https://github.com/ox1d3x3/flowisland/issues)
[![Stars](https://img.shields.io/github/stars/ox1d3x3/flowisland?style=flat-square&label=stars)](https://github.com/ox1d3x3/flowisland/stargazers)

[![MIT licence](https://img.shields.io/badge/license-MIT-2ea043?style=flat-square)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows%2011-0078D6?style=flat-square)
![Built with Rust](https://img.shields.io/badge/built%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white)
![No installer](https://img.shields.io/badge/no%20installer-1%20MB-555?style=flat-square)

### [Download for Windows 11](https://github.com/ox1d3x3/flowisland/releases/latest/download/FlowIsland-app.zip)

[What's new](CHANGELOG.md) · [Report a bug](https://github.com/ox1d3x3/flowisland/issues/new) · [All releases](https://github.com/ox1d3x3/flowisland/releases)

<br>

![The panel, the Sound page and the white theme](docs/preview.png)

</div>

## Why FlowIsland

| | |
|---|---|
| **One place for everything** | Notifications, music, volume, timers and batteries share one shape that grows when you need it. |
| **Sorted for you** | Calls, codes and reminders come first, promotions last. It learns from what you open, on your PC only. |
| **Light** | One program of about 1 MB, using about 11 MB of memory in our Windows tests. It draws only when something changes. |
| **Looks after itself** | Checks every update before installing it, and goes back if a new version can't run. |
| **Open source** | Free to use, change and share under the MIT licence. |
| **Private** | No account and no tracking. The only connection is to GitHub, for updates. |

<details>
<summary><b>Contents</b></summary>

- [Install](#install)
- [Features](#features)
- [Controls](#controls)
- [Settings](#settings)
- [Updates](#updates)
- [Supported devices](#supported-devices)
- [Troubleshooting](#troubleshooting)
- [Limits](#limits)
- [Privacy](#privacy)
- [Roadmap](#roadmap)
- [Build from source](#build-from-source)
- [Contributing](#contributing)
- [Credits](#credits)
- [Licence](#licence)

</details>

## Install

**Needs:** Windows 11. No installer and no administrator rights.

1. Download [`FlowIsland-app.zip`](https://github.com/ox1d3x3/flowisland/releases/latest/download/FlowIsland-app.zip) and unzip it to a folder you can write to, such as one in Documents.
2. Open `FlowIsland.exe`. It is not code-signed, so Windows may show **Windows protected your PC**. Choose **More info**, then **Run anyway**.
3. Allow access to notifications if Windows asks.
4. Turn on **Do not disturb** when the island suggests it. This stops Windows' own pop-ups. Notifications still arrive in the island and in Notification Center.

| To | Do this |
|---|---|
| **Update** | FlowIsland does this itself, see [Updates](#updates). To do it by hand, quit, replace the file and open it again. Your settings are kept. |
| **Start with Windows** | Right-click the island and choose **Start with Windows**. |
| **Remove** | Turn off **Start with Windows**, quit, then delete the program and `%LOCALAPPDATA%\FlowIsland`. |

## Features

![The volume card, batteries on the closed island, a notification, device messages, and music with a timer](docs/states.png)

### Notifications
- Every notification opens from the island. Click to open the app, swipe to dismiss, or hold the pointer over it to keep it open.
- One-time codes get a **Copy** button.
- **Smart sorting** puts calls, codes, security alerts and reminders first, then messages, and promotions last. It learns from what you open and dismiss, on this PC only.

### Wireless devices
- Battery levels for mice, keyboards, headsets and controllers, over Bluetooth and many USB receivers.
- Up to four levels stay on the closed island, also while music plays. A laptop's own battery is one of them. Untick any you don't want there, or choose **Show every battery**. Connected devices whose level Windows and FlowIsland can't read are greyed out in the same menu.
- Separate icons for mice, keyboards, headphones, earbuds, speakers, controllers, phones, watches, pens and laptops. A low battery moves to the front and turns red; a charging one is green with a bolt.
- A message when a device connects or disconnects, and a warning at 20%. A mouse that falls asleep is dimmed, not reported as disconnected.

### Sound
- **Volume card.** Turn the wheel over the island, or point at the volume message. It has a large slider that also shows how loud the sound is right now, up to four outputs to switch between, and a microphone switch.
- **Sound page.** Every output and microphone, and the volume of each app.
- A message when sound moves to another device.

### Media
- Album art, title, previous, play, next, and a bar you can click to jump.
- The played part of the bar glows in the colour of the album art.
- Works with any player that appears in Windows' own media controls.

### Look
- Floating island or Mac-style notch.
- Black, white, or matching Windows, with a solid or glass background.
- Colour from album art and app icons, from Windows, or none.
- Kind to OLED: true black, small position shifts, and dimming or hiding when idle.

### Motion
- Springs that can change direction at any moment, old and new content fading into each other, and music bars that follow the real sound.
- Follows your display's refresh rate up to about 150 frames a second, and draws nothing when nothing changes.
- Turning off **Animation effects** in Windows turns off the motion here too.

### Also
- Timers of 5, 15, 25 and 45 minutes, shown beside music when both run.
- Laptop battery and charging messages.
- Hides while a game, video or presentation is full screen.

## Controls

| Do this | To |
|---|---|
| Click the island | Open or close the panel |
| Turn the wheel over the closed island | Change the volume and open the volume card |
| Hold Shift and turn the wheel | Switch to the next output |
| Middle-click the closed island | Mute or unmute |
| Click the output button in the panel, or the sliders button on the volume card | Open the Sound page |
| Click a speaker or microphone icon | Mute or unmute |
| Click a notification | Open its app |
| Swipe sideways, or press the cross | Dismiss it |
| Right-click the island or tray icon | Settings and Quit |

## Settings

Right-click the island.

| Setting | Choices | At first |
|---|---|---|
| Mac-style notch | On or off | Off |
| OLED pixel shift | On or off | On |
| Show the date | On or off | On |
| Theme | Black, White, Match Windows | Black |
| Colour | From music and apps, Windows accent, None | From music and apps |
| Background | Solid, Glass | Solid |
| When idle | Stay bright, Dim, Hide | Dim |
| Size | 85%, 100%, 115%, 130% | 100% |
| Devices and batteries › Read wireless devices | On or off | On |
| Devices and batteries › Keep batteries on the island | On or off, then tick devices | On |
| Devices and batteries › Tell me when devices connect | On or off | On |
| Devices and batteries › Warn when a battery is low | On or off | On |
| Glow on the media bar | On or off | On |
| Notification sound | On or off | On |
| Show volume changes | On or off | On |
| Hide in full screen | On or off | On |
| Start with Windows | On or off | Off |
| Updates › Install updates automatically | On or off | On |

While batteries are kept on the island, **Hide** dims the island instead, so the levels stay in view.

## Updates

FlowIsland looks for a new release on GitHub a minute after it starts and every six hours after that. When there is one, it:

1. downloads the new program and compares it with the SHA-256 checksum published beside it;
2. starts it once to see that it runs on your PC;
3. swaps it in when the island has been idle for half a minute, or when you quit. A running timer is never interrupted.

If the new version stops with an error in its first ten seconds, the previous one comes back and that version is not tried again. The checksum catches damaged downloads. The program is not code-signed, so trust in an update rests on this GitHub repository.

Right-click › **Updates** has **Check now**, **What's new** and the switch for automatic updates. If the program is in a folder it can't write to, such as Program Files, it tells you about new versions instead.

## Supported devices

Bluetooth devices, and Nothing and CMF earbuds, and receivers from **ATK, VXE, VGN, Pulsar, Logitech, Razer, SteelSeries, HyperX, Corsair, Sony, Xbox and more**.

<details>
<summary><b>Full list</b></summary>

| Connection | Devices |
|---|---|
| Bluetooth | Any paired device whose battery Windows shows in its own settings. Others appear without a level. |
| Nothing, CMF | Earbuds, over their own Bluetooth service. The emptier side is shown. |
| Logitech | Mice and keyboards with HID++ 2.0 on Bolt, Unifying and Lightspeed receivers; G533, G535, G633, G733, G933, G PRO and PRO X Wireless headsets |
| Razer | About 100 product ids for wireless mice and keyboards, including Viper, DeathAdder, Basilisk, Naga, Cobra and BlackWidow models |
| ATK | A9, X1, F1, U2 and other mice on ATK's receivers (four different chips) |
| VXE, VGN, Pulsar, G-Wolves, DAREU, Redragon, HATOR, HECATE, Endgame Gear, CHERRY XTRFY, Pwnage | Mice on receivers with the Compx chip |
| AULA, Royal Kludge, MCHOSE, VGN | Keyboards on receivers with the Compx chip, such as the AULA F87 Pro and F99 Pro |
| SteelSeries | Arctis 1, 7, 7+ and 9; Arctis Nova 3P, 5, 7 and Pro Wireless |
| HyperX | Cloud Alpha, Cloud Flight, Cloud II, Cloud II Core, Cloud III, Cloud III S and Cloud Stinger 2, all Wireless |
| Corsair | HS80, Virtuoso and Void wireless headsets; Slipstream receivers; K65 Plus Wireless |
| Sony | DualSense, DualSense Edge and DualShock 4 by USB. By Bluetooth, only while a game or Steam uses their full mode. |
| Xbox | Wireless controllers, in the four steps Windows reports |

</details>

The receivers are read with publicly documented protocols. **Not every model has been tried with FlowIsland yet.** If yours is missing or wrong, [open an issue](https://github.com/ox1d3x3/flowisland/issues) with the report described below.

## Troubleshooting

**No notifications appear.** Open the panel. If it says Windows is blocking access, choose **Fix this** and allow FlowIsland.

**Everything pops up twice.** Turn on Do not disturb in Windows.

**A device is missing or shows no level.** Turn it on and use it for a moment, then wait a minute. Close the maker's own software if it is open, as it can hold the device. To see what FlowIsland finds, run `FlowIsland.exe --report` in the program's folder, then open `report.txt` in `%LOCALAPPDATA%\FlowIsland`. It lists product ids, device names, sound devices and whether GitHub can be reached, but no addresses or serial numbers.

**The volume of an app is not listed.** Apps appear once they have played sound on the current output.

**Updates can't connect.** A firewall or security program may be blocking `FlowIsland.exe`; allow it to reach GitHub. The last lines of `report.txt` say what went wrong. You can always download a new version by hand.

**Something else.** `log.txt` in the same folder says what went wrong.

## Limits

- Buttons inside another app's notification, such as Reply, can't be pressed from here. Windows offers no public way to do that.
- Clicking a notification opens the app, not always the exact message.
- The island shows on the main display only.
- Windows has no documented way to choose the default sound device. FlowIsland uses the same internal interface as other sound switchers, which a future Windows update could change.

## Privacy

FlowIsland has no accounts or tracking. Its only network connection is to GitHub, to look for and download updates. It sends nothing about you beyond what any download does, and its version number. Turn off **Install updates automatically** and it connects only when you choose **Check now**. Notifications are kept in memory only. The settings file holds your choices, the ids of devices you unticked, and a count per app of what you open and dismiss. **Forget sorting habits** in the menu clears those counts.

## Roadmap

1. Rules per app, quiet hours and priority contacts
2. A proper settings window, with a warning level for each device
3. More than one display, and keyboard shortcuts
4. Battery history and time left

## Build from source

With [Rust](https://rustup.rs) on Windows:

```powershell
cargo test --lib
cargo build --release
```

From Linux with mingw-w64: `rustup target add x86_64-pc-windows-gnu`, then `cargo build --release --target x86_64-pc-windows-gnu`.

| Command | Does |
|---|---|
| `FlowIsland.exe --demo` | Runs with sample content |
| `FlowIsland.exe --report` | Writes down the devices it can see |
| `FlowIsland.exe --snapshot DIR` | Draws every state to files, for design work |

`src/core` holds the logic and has no Windows code, so its tests run anywhere. `src/win` holds the window, drawing and device access. See [the design notes](docs/design.md) and [the changelog](CHANGELOG.md).

### Releases

Every push to `main` is built and tested on Windows, including a full update from one version to another. If the version in `Cargo.toml` has no release yet, one is published with the matching part of `CHANGELOG.md` as its notes, and installed copies pick it up. To release, raise the version, add its section to the changelog and merge.

## Contributing

Bug reports and device reports are welcome in [issues](https://github.com/ox1d3x3/flowisland/issues). For a device that is missing or shows a wrong level, attach `report.txt` as described under [Troubleshooting](#troubleshooting). For code, run `cargo test --lib` first and add a line to the changelog.

## Credits

Made by [Ox1d3x3](https://github.com/ox1d3x3). Reading wireless batteries builds on the work of [Battery Hub](https://github.com/battery-hub/battery-hub), HeadsetControl, OpenRazer and Solaar; see [NOTICE.md](NOTICE.md).

## Licence

FlowIsland is open source under the [MIT licence](LICENSE). Copyright © 2026 Ox1d3x3.
