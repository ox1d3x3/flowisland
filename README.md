# FlowIsland

Dynamic Island for Windows 11, written in Rust. Shows every notification, music, timers, volume and battery in one place, as a floating island or a Mac-style notch.

![FlowIsland](docs/preview.png)

## Run
1. Get the app from the latest [build](https://github.com/ox1d3x3/flowisland/actions/workflows/build.yml) (open the run, then **FlowIsland-app**), unzip it and open `FlowIsland.exe`. It is not signed yet, so SmartScreen may warn about it.
2. Turn on **Do not disturb** when the island asks. This stops Windows' own pop-ups.

## Use
| Do this | To |
|---|---|
| Click the island | Open the panel: music, timer, notifications |
| Click a notification | Open its app |
| Swipe sideways, or press the cross | Dismiss it |
| Hold the pointer over a pop-up | Keep it open |
| Right-click the island or tray icon | Settings, test notifications, Quit |

## Themes
Right-click the island:

| Menu | Choices |
|---|---|
| Theme | Black, White, or match Windows |
| Colour | From music and apps, Windows accent, or none |
| Background | Solid or glass |
| When idle | Stay bright, dim, or hide |

Black is the kindest to OLED screens.

## Smart sorting
Calls, one-time codes, security alerts and reminders come first, then messages, then everything else, with promotions last. Apps you open move up; apps you keep dismissing move down. Older items fade. It all happens on this PC; the app makes no network connections.

## Limits
- Buttons inside another app's notification, such as Reply, cannot be pressed from here. Windows offers no public way to do that.
- Clicking opens the app, not always the exact message.
- The island shows on the primary display only.

Settings and `log.txt` are in `%LOCALAPPDATA%\FlowIsland`. To remove the app, turn off "Start with Windows", quit, and delete the file and that folder.

## Build
On Windows with Rust installed: `cargo build --release`. From Linux: `./build-cross.sh` (needs mingw-w64 and the Rust source).
`cargo test` runs the logic tests. `FlowIsland.exe --demo` shows sample content.

Pushing to `main` builds and tests on Windows. Pushing a tag such as `v0.2.0` also publishes a release.

Dev: Mahabub Subhany (ox1d3x3)
