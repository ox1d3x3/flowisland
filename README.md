<div align="center">

# FlowIsland

**A live island for Windows 11.** Notifications, music, sound, timers and wireless batteries in one small shape at the top of the screen.

[![Build](https://github.com/ox1d3x3/flowisland/actions/workflows/build.yml/badge.svg)](https://github.com/ox1d3x3/flowisland/actions/workflows/build.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D6)
![Rust](https://img.shields.io/badge/Rust-native-B7410E)

[Install](#install) · [Features](#features) · [Controls](#controls) · [Settings](#settings) · [Supported devices](#supported-devices) · [Troubleshooting](#troubleshooting) · [Roadmap](#roadmap)

![The panel, the Sound page and the white theme](docs/preview.png)

</div>

FlowIsland is a single program of about 1 MB, written in Rust. It needs no installer, no administrator rights and no browser engine. It draws only when something changes, and it makes no network connections.

## Install

1. Download `FlowIsland-app.zip` from the [latest release](https://github.com/ox1d3x3/flowisland/releases/latest) and unzip it.
2. Open `FlowIsland.exe`. It is not code-signed, so Windows may show **Windows protected your PC**. Choose **More info**, then **Run anyway**.
3. Allow access to notifications if Windows asks.
4. Turn on **Do not disturb** when the island suggests it. This stops Windows' own pop-ups. Notifications still arrive in the island and in Notification Center.

To start it with Windows, right-click the island and choose **Start with Windows**.

**Update:** quit FlowIsland, replace the file and open it again. Your settings are kept.
**Remove:** turn off **Start with Windows**, quit, then delete the program and `%LOCALAPPDATA%\FlowIsland`.

## Features

![A notification, device messages, music with a timer, and batteries on the closed island](docs/states.png)

### Notifications
- Every notification opens from the island. Click to open the app, swipe to dismiss, or hold the pointer over it to keep it open.
- One-time codes get a **Copy** button.
- **Smart sorting** puts calls, codes, security alerts and reminders first, then messages, and promotions last. It learns from what you open and dismiss, on this PC only.

### Wireless devices
- Battery levels for mice, keyboards, headsets and controllers, over Bluetooth and many USB receivers.
- **Always show batteries** keeps up to three levels on the closed island, also while music plays. Untick any device you don't want there.
- A message when a device connects or disconnects, and a warning at 20%. A mouse that falls asleep is dimmed, not reported as disconnected.

### Sound
- Choose the output and the microphone without opening Windows settings.
- Volume and mute for the output, the microphone and each app.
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

### Also
- Timers of 5, 15, 25 and 45 minutes, shown beside music when both run.
- Laptop battery and charging messages.
- Hides while a game, video or presentation is full screen.

## Controls

| Do this | To |
|---|---|
| Click the island | Open or close the panel |
| Turn the wheel over the closed island | Change the volume |
| Click the headphones button | Open the Sound page |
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
| Theme | Black, White, Match Windows | Black |
| Colour | From music and apps, Windows accent, None | From music and apps |
| Background | Solid, Glass | Solid |
| When idle | Stay bright, Dim, Hide | Dim |
| Size | 85%, 100%, 115%, 130% | 100% |
| Wireless devices › Read wireless devices | On or off | On |
| Wireless devices › Always show batteries | On or off, then tick devices | Off |
| Wireless devices › Tell me when devices connect | On or off | On |
| Wireless devices › Warn when a battery is low | On or off | On |
| Glow on the media bar | On or off | On |
| Notification sound | On or off | On |
| Show volume changes | On or off | On |
| Hide in full screen | On or off | On |
| Start with Windows | On or off | Off |

With **Always show batteries** on, **Hide** dims the island instead, so the levels stay in view.

## Supported devices

| Connection | Devices |
|---|---|
| Bluetooth | Any paired device whose battery Windows shows in its own settings. Others appear without a level. |
| Logitech | Mice and keyboards with HID++ 2.0 on Bolt, Unifying and Lightspeed receivers; G533, G535, G633, G733, G933, G PRO and PRO X Wireless headsets |
| Razer | About 100 product ids for wireless mice and keyboards, including Viper, DeathAdder, Basilisk, Naga, Cobra and BlackWidow models |
| SteelSeries | Arctis 1, 7, 7+ and 9; Arctis Nova 3P, 5, 7 and Pro Wireless |
| HyperX | Cloud Alpha, Cloud Flight, Cloud II, Cloud II Core, Cloud III, Cloud III S and Cloud Stinger 2, all Wireless |
| Corsair | HS80, Virtuoso and Void wireless headsets; Slipstream receivers; K65 Plus Wireless |
| Sony | DualSense, DualSense Edge and DualShock 4 by USB. By Bluetooth, only while a game or Steam uses their full mode. |
| Xbox | Wireless controllers, in the four steps Windows reports |

The receivers are read with publicly documented protocols. **Not every model has been tried with FlowIsland yet.** If yours is missing or wrong, [open an issue](https://github.com/ox1d3x3/flowisland/issues) with the report described below.

## Troubleshooting

**No notifications appear.** Open the panel. If it says Windows is blocking access, choose **Fix this** and allow FlowIsland.

**Everything pops up twice.** Turn on Do not disturb in Windows.

**A device is missing or shows no level.** Turn it on and use it for a moment, then wait a minute. Close the maker's own software if it is open, as it can hold the device. To see what FlowIsland finds, run `FlowIsland.exe --report` in the program's folder, then open `report.txt` in `%LOCALAPPDATA%\FlowIsland`. It lists product ids, device names and sound devices, but no addresses or serial numbers.

**The volume of an app is not listed.** Apps appear once they have played sound on the current output.

**Something else.** `log.txt` in the same folder says what went wrong.

## Limits

- Buttons inside another app's notification, such as Reply, can't be pressed from here. Windows offers no public way to do that.
- Clicking a notification opens the app, not always the exact message.
- The island shows on the main display only.
- Windows has no documented way to choose the default sound device. FlowIsland uses the same internal interface as other sound switchers, which a future Windows update could change.

## Privacy

FlowIsland makes no network connections and has no accounts or tracking. Notifications are kept in memory only. The settings file holds your choices, the ids of devices you unticked, and a count per app of what you open and dismiss. **Forget sorting habits** in the menu clears those counts.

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

Every push to `main` is built and tested on Windows. Pushing a tag such as `v1.0.0` also publishes a release.

## Credits

Made by Mahabub Subhany ([ox1d3x3](https://github.com/ox1d3x3)). Reading wireless batteries builds on the work of [Battery Hub](https://github.com/battery-hub/battery-hub), HeadsetControl, OpenRazer and Solaar; see [NOTICE.md](NOTICE.md).
