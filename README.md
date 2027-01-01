<div align="center">

<img src="docs/icon.png" width="88" alt="">

# FlowIsland

**A live island for Windows 11**

Notifications, music, volume, weather and wireless batteries<br>in one small, fluid shape at the top of your screen.

[![Release](https://img.shields.io/github/v/release/ox1d3x3/flowisland?style=flat-square&label=release&color=2f81f7)](https://github.com/ox1d3x3/flowisland/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/ox1d3x3/flowisland/FlowIsland-app.zip?style=flat-square&displayAssetName=false&label=downloads&color=2ea043)](https://github.com/ox1d3x3/flowisland/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/ox1d3x3/flowisland/build.yml?branch=main&style=flat-square&label=CI)](https://github.com/ox1d3x3/flowisland/actions/workflows/build.yml)
[![Last commit](https://img.shields.io/github/last-commit/ox1d3x3/flowisland/main?style=flat-square&label=updated)](https://github.com/ox1d3x3/flowisland/commits/main)
[![Open issues](https://img.shields.io/github/issues/ox1d3x3/flowisland?style=flat-square&label=issues)](https://github.com/ox1d3x3/flowisland/issues)
[![Stars](https://img.shields.io/github/stars/ox1d3x3/flowisland?style=flat-square&label=stars)](https://github.com/ox1d3x3/flowisland/stargazers)

[![MIT licence](https://img.shields.io/badge/license-MIT-2ea043?style=flat-square)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows%2011-0078D6?style=flat-square)
![Built with Rust](https://img.shields.io/badge/built%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white)
![Size](https://img.shields.io/badge/one%20file-3%20MB-555?style=flat-square)

### [Download for Windows 11](https://github.com/ox1d3x3/flowisland/releases/latest/download/FlowIsland-app.zip)

[What's new](CHANGELOG.md) · [Report a bug](https://github.com/ox1d3x3/flowisland/issues/new) · [All releases](https://github.com/ox1d3x3/flowisland/releases)

<br>

<img src="docs/demo.webp" width="820" alt="The island opening on hover, a headset connecting, a security code, music, volume and themes">

<br>

![The panel, the Sound page and the white theme](docs/preview.png)

</div>

## Why FlowIsland

| | |
|---|---|
| **One place for everything** | Notifications, music, volume, weather, timers and batteries share one shape that grows when you need it. |
| **Sorted for you** | Calls, codes and reminders come first, promotions last. It learns from what you open, on your PC only. |
| **Light** | One program of about 2 MB. It draws only when something changes. |
| **Looks after itself** | Checks every update before installing it, and goes back if a new version can't run. |
| **Open source** | Free to use, change and share under the MIT licence. |
| **Private** | No account and no tracking. It connects to GitHub for updates and to Open-Meteo for the weather, and you can switch off both. Calendars and lyrics connect only once you add or switch them on. |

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
- [Ideas](#ideas)
- [Build from source](#build-from-source)
- [Contributing](#contributing)
- [Credits](#credits)
- [Licence](#licence)

</details>

## Install

**Needs:** Windows 11. It runs without installing, and without administrator rights.

1. Download [`FlowIsland-app.zip`](https://github.com/ox1d3x3/flowisland/releases/latest/download/FlowIsland-app.zip) and unzip it.
2. Open `FlowIsland.exe`. It is not code-signed, so Windows may show **Windows protected your PC**. Choose **More info**, then **Run anyway**.
3. To keep it, press **Install permanently** under **Settings › General**. It then appears in Start and in Windows' list of apps, and starts with Windows. **Start with Windows**, on the same page, also works without installing. It adds FlowIsland to Windows' startup list and sets up a job in Task Scheduler for your account, as Windows starts its list late.
   - Opened from Downloads, Desktop, Documents, Pictures or a zip file, it goes to `C:\Program Files\FlowIsland`. Windows asks for your permission once. You can then delete the download.
   - In any other folder it asks whether to stay there, which needs no permission, or to go to Program Files.
4. Allow access to notifications if Windows asks.
5. Press **Set it up** when the island offers it. This turns on **Do not disturb** in Windows, which stops its own pop-ups. Notifications still arrive in the island and in Notification Center. Apps on Windows' priority list may still pop up.

| To | Do this |
|---|---|
| **Update** | FlowIsland does this itself, see [Updates](#updates). To do it by hand, quit, replace the file and open it again. Your settings are kept. |
| **Start with Windows** | Right-click the island › **Settings** › **General**. |
| **Remove** | Windows **Settings** › **Apps** › **Installed apps** › FlowIsland › **Uninstall**. It asks whether to keep your settings. If you never installed it, turn off **Start with Windows**, quit, then delete the program and `%LOCALAPPDATA%\FlowIsland`. |

## Features

### On the closed island
- Time, date, weather and batteries, in that order. Choose which to show; the island grows and shrinks to fit.
- **Greeting and news.** The island comes in when you sign in and greets you by name, with the weather, rain on its way, the emptiest battery and waiting notifications. Later it shows one new thing now and then, such as rain on its way or a low battery. Never over music, downloads, full screen or quiet hours. Choose how often, or switch it off, under **Settings › Island**.
- **Open on hover.** Rest the pointer on the island for a moment and it opens. Switch it off if you prefer to click.
- From the open island, choose the date for a calendar with week numbers, the weather for the next hours and days, or a battery for every device with its level.

![The volume card, batteries on the closed island, a notification, device messages, and music with a timer](docs/states.png)

### Notifications
- Every notification opens from the island. Click to open the app, swipe to dismiss, or hold the pointer over it to keep it open.
- One-time codes get a **Copy** button.
- **A rule for each app**: smart, always show, silent or block. Right-click a notification to choose one on the spot.
- **Quiet hours** hold pop-ups and sounds back, on a schedule or whenever you press the moon. Calls, security codes, alarms and people you name can still get through.
- **Smart sorting** puts calls, codes, security alerts and reminders first, then messages, and promotions last. It learns from what you open and dismiss, on this PC only.

### Meetings
- **The next meeting with its countdown**, on the closed island from half an hour before, and a card with a **Join** button ten minutes before and when it begins. Choose how early under **Settings › Calendar**.
- **Join** knows Teams, Zoom, Google Meet, Webex, Whereby, GoTo, Jitsi, Chime, Slack, Discord, Tencent Meeting, VooV, Feishu, Lark and DingTalk. Other links get no button, as anyone can send an invitation.
- The calendar page marks the days with something on them and lists what comes next. Click a day for that one.
- For Google Calendar, Outlook, iCloud and any other calendar with a link in iCal format, and for .ics files. The settings page says where each one keeps that link. Some services pass changes on with a delay.

### Wireless devices
- Battery levels for mice, keyboards, headsets and controllers, over Bluetooth and the USB receivers of more than 80 brands.
- Up to four levels stay on the closed island, also while music plays. A laptop's own battery is one of them. Switch off any you don't want there under **Settings › Batteries**, or show only those that are low or charging.
- **Battery history**: click a level on the Devices page for a chart of the last day, week or month, how much an hour of use takes and how long the battery still lasts. It is learned from your own use and stays on your PC.
- Separate icons for mice, keyboards, headphones, earbuds, speakers, controllers, phones, watches, pens and laptops. A low battery moves to the front and turns red; a charging one is green with a bolt.
- A message when a device connects or disconnects, and a warning at 20%. A mouse that falls asleep is dimmed, not reported as disconnected.

### Themes
- Sixteen ready-made themes, plain black and white, and one that follows Windows' light or dark setting.
- Mix your own: a background, an accent and a second colour that bars and light run into. Text is adjusted so that any mix stays readable.
- Save up to twelve, share one as a short code, or let **Surprise me** choose.

### Mice and keyboards
- Click your mouse for its own page: **profile, polling rate and DPI**, without the maker's software.
- For ATK, VXE, VGN and others with the same chip, for Logitech G, Razer, ASUS ROG and TUF, Rapoo's 4K series and the Pulsar X3. What it shows depends on what the mouse can do.
- ATK and its relatives keep a change in the profile in use. Logitech keeps its profiles as they are: a change switches to **Custom**, which lasts until the mouse is switched off.
- Keyboards with profiles of their own have a page to choose one: Logitech G, Keychron HE and TMR, Wooting, several of MCHOSE's Ace and Mix series, and the AULA HERO 68 XS.

### Headsets
- Click your headset for its own page: noise cancelling, transparency and their strength, equaliser, and switches such as pausing when you take it off. What it shows depends on what the headset can do.
- For Nothing, CMF, Sony, Bose, Sennheiser, Samsung, Huawei, Honor, OPPO, OnePlus and realme, over Bluetooth.
- The level of each earbud and the case, also for AirPods and Beats.

### Sound
- **Volume card.** Turn the wheel over the island, or point at the volume message. It has a large slider that also shows how loud the sound is right now, up to four outputs to switch between, and a microphone switch.
- **Sound profiles.** Save an output with its microphone and switch both at once, such as a headset for calls and speakers for the rest.
- **Sound page.** Every output and microphone, and the volume of each app.
- A message when sound moves to another device.

### Media
- Album art, title, previous, play, next, and a bar you can click to jump.
- Four bars that show the music itself, from bass to treble.
- The played part of the bar glows in the colour of the album art.
- **Lyrics** that follow the song, on the closed island and on a page of their own where a click on a line jumps there. They come from LRCLIB and are off until you switch them on with the button beside the title. Not every song has them, and some only without times.
- Works with any player that appears in Windows' own media controls.

### Displays
- **Brightness** of every display that takes it from the PC, from the open island or with a shortcut, together or one by one.
- **Refresh rate** with one click for each display. A new one goes back by itself after 15 seconds unless you keep it.
- **Night light** on or off from the open island, and its strength.
- **What else a monitor offers**: contrast, colour temperature, red, green and blue, picture mode, volume, input and HDR. Only what yours answers to is shown.

### Look
- Floating island or Mac-style notch.
- Black, white, or matching Windows, with a solid or glass background.
- Colour from album art and app icons, from Windows, or none.
- Kind to OLED: true black, small position shifts, and dimming or hiding when idle.

### Motion
- Springs that can change direction at any moment, old and new content fading into each other, and music bars that move with the real sound.
- One picture for every refresh of your display: 60, 144, 240 Hz or more. Nothing is drawn when nothing changes.
- Sharp on any display up to 8K. A change of display, resolution, scaling or refresh rate is followed at once.
- Turning off **Animation effects** in Windows turns off the motion here too.

### Also
- [Keyboard shortcuts](#keyboard-shortcuts) that work in every app, with keys of your choice.
- Timers of 5, 15, 25 and 45 minutes, shown beside music when both run.
- Laptop battery and charging messages.
- **Search everything**: one field for apps, files and folders, open windows, Windows' settings, what you copied, sums, units, timers and the web, in a bar in the middle of the screen or on the island. Press Ctrl + Alt + Space, or choose your own keys such as Alt + Space under **Settings › Search and keys**. [How to use it](#search).
- **Clipboard**: the last 30 texts and pictures you copied. Click one to copy it again. It leaves out what apps mark as private, as password managers do.
- **File shelf**: drag files onto the island, and out again wherever you need them. They stay where they are on your PC.
- **Downloads**: while a browser saves to your Downloads folder, a bubble beside the island shows how much has arrived. Music and everything else stay on the island. Point at it for the name, and click it once the file is complete to find it in its folder.
- **App and Windows updates**: a bubble pulls away from the island and shows how far they are, while the island carries on as usual. Microsoft Store apps and FlowIsland's own updates show a percentage. Windows and driver updates only show that they are under way, because Windows tells no more.
- **How busy the PC is**: processor, graphics, memory and network over the last minute, room on the drive and time since the start. Each can stay on the closed island, or come up only when it is busy.
- **Microphone and camera**: a message when an app begins to use one, and an orange or green dot for as long as it does. The open island names the app.
- **Small view in games**: the load of processor and graphics, the battery of a wireless mouse and headset, and the microphone. Clicks go through it, and pop-ups wait. It can't show over games in exclusive full screen, so choose borderless there. A shortcut still opens the whole island.
- Can slip away while a video or presentation is full screen.

## Controls

| Do this | To |
|---|---|
| Rest the pointer on the island | Open the panel |
| Click the date, the weather or a battery in the panel | Open the calendar, the weather or your devices |
| Click the island | Open or close the panel |
| Click a headset | Open its page |
| Turn the wheel over the closed island | Change the volume and open the volume card |
| Turn the wheel over the open panel | Change the volume, or scroll a long list |
| Hold Shift and turn the wheel | Switch to the next output |
| Middle-click the closed island | Mute or unmute |
| Click the output button in the panel, or the sliders button on the volume card | Open the Sound page |
| Click a speaker or microphone icon | Mute or unmute |
| Click a notification | Open its app |
| Swipe sideways, or press the cross | Dismiss it |
| Press the moon beside **Notifications** | Hold pop-ups back, or let them come again |
| Right-click a notification | Choose a rule for its app |
| Right-click the island, or press the sliders at its top right | Open Settings |
| Click the icon beside the clock | The menu: the switches you use most, the island's pages, what it shows, Settings and Quit |

### Search

<p align="center"><img src="docs/search.png" width="560" alt="The search bar in the middle of the screen, with what it found for three letters"></p>

It opens as a bar in the middle of the display the pointer is on. **Settings › Search and keys › Where it opens** moves it to the island at the top instead. Press Down before typing for your most used apps and open windows.

| Type | To get |
|---|---|
| `note`, `vsc` | Apps, by any part of the name or its first letters |
| `tax 2026` | Files and folders with these words in the name |
| `C:\`, `~\`, `%temp%` | What is in that folder, as you type |
| `outlook` | A window that is open. Enter switches to it |
| `wifi`, `refresh rate` | The page in Windows' settings |
| `15% of 80`, `10 km in miles`, `72 f to c`, `255 in hex` | The answer, and Enter copies it |
| `10 min` | A timer |
| `github.com` | The page in your browser |
| `> ipconfig` | A command, as in Windows' Run |
| `? anything` | A search on the web, with Google, Bing, DuckDuckGo or Brave |
| `brighter`, `night light`, `displays` | Your monitors |
| `restart`, `sleep`, `empty` | The PC does it. What could cost you work asks once more |

The arrow keys choose, **Enter** opens, and **Right** completes what you type. **Tab** shows one kind of result only. **Ctrl + Enter** does the other thing: an app starts as administrator, a file shows in its folder, a window closes. **Ctrl + C** copies the path of a file.

Files come from Windows' own search index, which covers your user folders. Under **Settings › Privacy and security › Searching Windows**, choose *Enhanced* to have it cover the whole PC. Where the index is switched off, FlowIsland looks through Desktop, Documents, Downloads, Pictures, Music and Videos by itself.

To use **Alt + Space** while PowerToys Run is installed, give PowerToys Run other keys or switch it off first, or both want the same keys.

### Keyboard shortcuts

Switch them on under **Settings › Search and keys**. The one for the search has its own switch there, and is on from the start. Click one there to choose other keys, or press Backspace to remove it. If Windows or another app already uses the keys, the page says so.

| At first | To |
|---|---|
| Ctrl + Alt + I | Open or close the island |
| Ctrl + Alt + N | Open the notification on show, or copy its code |
| Ctrl + Alt + D | Dismiss the notification on show |
| Ctrl + Alt + M | Mute or unmute the microphone |
| Ctrl + Alt + O | Switch to the next output |
| Ctrl + Alt + P | Switch to the next sound profile |
| Ctrl + Alt + Q | Quiet now, or not any more |
| Ctrl + Alt + C | Show what was copied |
| Ctrl + Alt + Space | Search |
| Ctrl + Alt + Page Up, Page Down | Brighter, darker |
| Ctrl + Alt + L | Night light on or off |

On keyboards with an AltGr key, Ctrl + Alt is the same as AltGr. If you type characters with it, choose other keys.

## Settings

Right-click the island or its tray icon and choose **Settings**. Changes show at once, on the island and in the preview.

<p align="center"><img src="docs/settings.png" alt="The settings window in two themes, with the live preview, the themes and the colour picker"></p>

| Page | Setting | Choices | At first |
|---|---|---|---|
| **General** | Start with Windows | On or off | Off until you install it |
| **Themes** | Theme | Black, White, Match Windows, 16 themes, your own | Black |
| | Take the colour from | The theme, Music and apps, Windows, No colour | Music and apps |
| **Island** | Time, Date, Weather, Batteries, Processor, Graphics, Memory, Network, Free disk space, Volume, in any order | Always, When needed, Off | Batteries always, time, date and weather when needed |
| | Music on the island | Always, While it plays, Off | While it plays |
| | Weather | A town, or this PC's location; Celsius or Fahrenheit | This PC's location, and what is usual in your region |
| | Shape | Floating, Notch | Floating |
| | Size | 75% to 150% | 100% |
| | Distance from the top | 0 to 40 | 8 |
| | Display | Any connected one | The main one |
| | Remember what was copied | On or off | On |
| | Control the displays, and all of them together | On or off | On |
| | Lyrics | On the island, Page only, Off | Off |
| **Behaviour** | Open on hover | On or off, after 0.04 to 1 second | On, 0.08 seconds |
| | Close after the pointer leaves | 0.2 to 3 seconds | 0.7 seconds |
| | When idle | Stays bright, Dims, Hides; after 5 to 120 seconds; how bright | Dims to 42% after 20 seconds |
| | Small view | In games, In any full screen, Off | In games |
| | Hold pop-ups back in games | On or off | On |
| | Minimise in full screen | On or off | Off |
| **Alerts** | Notification sound, volume changes, apps using the microphone or camera, downloads, app and Windows updates, devices connecting | On or off | On |
| | Warn when a battery is below | Never, or 5% to 50% | 20% |
| **Calendar** | Your calendars | Links in iCal format, or .ics files | None |
| | Say when a meeting comes up | On or off, 0 to 30 minutes before | On, 10 minutes |
| **Apps** | A rule for each app that has sent something | Smart, Always show, Silent, Block | Smart |
| **Quiet hours** | Quiet now | On or off | Off |
| | On a schedule | From, until and the days it starts on | Off, 22:00 to 07:00 every day |
| | What gets through | Calls, security codes, alarms, people by name | All, and nobody by name |
| **Sound** | Sound profiles | Up to six | None |
| | What each sound device is | Headset, earbuds, speaker or screen | Recognised |
| **Search and keys** | Search from anywhere | On or off, any keys, in the middle or on the island, and where it looks on the web | On, in the middle |
| | Keyboard shortcuts | On or off, and any keys | Off |
| **Devices** | Read wireless devices, and which batteries the island shows | On or off | On |
| | Remember battery levels, or delete them | On or off | On |
| **Advanced** | Feel | Calm, Fluid, Lively, Quick | Fluid |
| | Background | Solid, Glass | Solid |
| | Coloured light | 0% to 200% | 100% |
| | Glow on the media bar, OLED pixel shift | On or off | On |
| | Corners when open | 8 to 28 | 28 |
| | Detailed log | On or off | Off |
| **Updates** | Install updates automatically | On or off | On |

While batteries are kept on the island, **Hide** dims the island instead, so the levels stay in view.

## Updates

FlowIsland looks for a new release on GitHub a minute after it starts and every six hours after that. When there is one, it:

1. downloads the new program and compares it with the SHA-256 checksum published beside it;
2. starts it once to see that it runs on your PC;
3. swaps it in when the island has been idle for half a minute, or when you quit. A running timer is never interrupted.

If the new version stops with an error in its first ten seconds, the previous one comes back and that version is not tried again. The checksum catches damaged downloads. The program is not code-signed, so trust in an update rests on this GitHub repository.

**Settings › Updates** has **Check now**, **What's new** and the switch for automatic updates. Installed in Program Files, which is closed to ordinary programs, updates are just as quiet: installing adds two jobs to Windows' Task Scheduler. One fetches the newest release from this page, checks it and puts it in place. The other brings the version before back if a new one doesn't start. Both run as Windows' own account, only when FlowIsland starts them, take no instructions, and go when you remove FlowIsland. Without installing, in a folder it can't write to, it tells you about new versions instead.

## Supported devices

Any Bluetooth device whose battery Windows knows, and **more than 1,900 mice, keyboards, headsets and controllers** with a USB receiver or cable.

<details>
<summary><b>Batteries, by brand</b></summary>

| Kind | Brands |
|---|---|
| Bluetooth | Any paired device whose battery Windows shows in its own settings, and AirPods, Beats, Nothing, CMF, Sony, Bose, Sennheiser, Samsung, Huawei, Honor, OPPO, OnePlus and realme earbuds and headphones. Others appear without a level. |
| Mice | AJAZZ, Alienware, ASUS, ATK, Attack Shark, AULA, Bloody, CHERRY, Cooler Master, Corsair, Cosmic Byte, DAREU, Darmoshark, Delux, ELECOM, Endgame Gear, EVGA, Fantech, Finalmouse, G-Wolves, Genesis, Gigabyte, Glorious, HATOR, HAVIT, HECATE, Hitscan, Huawei, HyperX, Inphic, IQUNIX, Keychron, LAMZU, Lemokey, Lenovo, Logitech, MCHOSE, MSI, Ninjutso, NZXT, Pulsar, Pwnage, Rapoo, Razer, Redragon, ROCCAT, Royal Kludge, Scyrox, Sony, Sprime, SteelSeries, Trust, Turtle Beach, VAXEE, VGN, VXE, Waizowl, WLmouse, Xiaomi, Zebronics, ZOWIE |
| Keyboards | AJAZZ, Akko, Alienware, ASUS, ATK, Attack Shark, AULA, CHERRY, Corsair, DAREU, EWEADN, GANSS, KRUX, Lofree, Logitech, MCHOSE, MelGeek, MSI, NuPhy, Razer, Royal Kludge, SteelSeries, VGN, Weikav, WOB and 8BitDo |
| Headsets | Alienware, ASTRO, ASUS, Audeze, Corsair, Edifier, ENDORFY, EPOS, FIFINE, Fractal Design, HATOR, HECATE, HyperX, Jabra, JBL, Lenovo, Logitech, Maono, MCHOSE, Poly, Razer, RODE, ROCCAT, Sony, SteelSeries, Turtle Beach, VGN, Yealink |
| Controllers | 8BitDo, Amazon Luna, ASUS, Beitong, Betop, Flydigi, GameSir, LeadJoy, Legion Go, Nintendo Switch, NVIDIA SHIELD, Sony (by USB; by Bluetooth only while a game uses their full mode), Steam, Xbox (in the four steps Windows reports) |

Not every model of a brand is covered. Brands that share a chip with one of these often work too.

</details>

The ways to read them come from [Battery Hub](https://github.com/battery-hub/battery-hub) and other open projects. **Most models have not been tried with FlowIsland itself yet.** If yours is missing or wrong, [open an issue](https://github.com/ox1d3x3/flowisland/issues) with the report described below.

## Troubleshooting

**No notifications appear.** Open the panel. If it says Windows is blocking access, choose **Fix this** and allow FlowIsland.

**A notification didn't pop up.** Look for the moon on the island: it is quiet, and the notification waits in the list. Otherwise see whether its app is set to Silent or Block under **Settings › Apps**.

**Everything pops up twice.** Press **Set it up** under **Settings › Alerts**. **Put it back** there undoes it; do that before you stop using FlowIsland, or Windows stays quiet.

**A device is missing or shows no level.** Turn it on and use it for a moment, then wait a minute. Close the maker's own software if it is open, as it can hold the device. To see what FlowIsland finds, run `FlowIsland.exe --report` in the program's folder, then open `report.txt` in `%LOCALAPPDATA%\FlowIsland`. It lists product ids, device names, sound devices and whether GitHub and the weather service can be reached, but no addresses or serial numbers.

**A headset's page says another app is using it.** Headsets talk to one app at a time. Close the maker's app on your phone.

**A monitor has no brightness slider.** It doesn't answer over its cable. Look for **DDC/CI** in the monitor's own menu and switch it on. Some docks, adapters and most televisions don't pass it on.

**No weather.** Windows only shares where the PC is if **Location** is on for desktop apps. Or choose a town under **Settings › Island**.

**The volume of an app is not listed.** Apps appear once they have played sound on the current output.

**Updates can't connect.** A firewall or security program may be blocking `FlowIsland.exe`; allow it to reach GitHub. The last lines of `report.txt` say what went wrong. You can always download a new version by hand.

**Something else, such as a stop or a crash.**

1. Turn on **Settings › Advanced › Detailed log**.
2. Let it go wrong again.
3. Choose **Make a report**. FlowIsland writes `FlowIsland report.txt`, shows it in its folder and opens a new issue on GitHub.
4. Look through the file, then drag it onto that page and describe what you did.

The report leaves out towns, people, files, sound profiles and app names, and your Windows user name. It does name your devices. Issues are public, so read it first; nothing is sent until you send it.

## Limits

- Buttons inside another app's notification, such as Reply, can't be pressed from here. Windows offers no public way to do that.
- Clicking a notification opens the app, not always the exact message.
- AirPods and Beats show their levels only. Windows can't reach their noise control without a special driver.
- Of the headset controls, only some have been tried on real hardware. Headsets of the same brand can differ.
- The island shows on one display at a time.
- Monitors differ in what they take from a PC, and some say they took a setting when they did not. Most have not been tried with FlowIsland itself yet.
- Windows has no documented way to switch the night light or set how bright ordinary windows are in HDR. FlowIsland uses Windows' own settings for both, which a future update could change.
- Windows has no documented way to choose the default sound device. FlowIsland uses the same internal interface as other sound switchers, which a future Windows update could change.

## Privacy

FlowIsland has no accounts or tracking. It connects to these places only:

- **GitHub**, to look for and download updates. It sends nothing about you beyond what any download does, and its version number. Turn off **Install updates automatically** and it connects only when you choose **Check now**.
- **[Open-Meteo](https://open-meteo.com)**, for the weather. It sends your position rounded to about a kilometre, or the name of the town you type, and nothing else. Untick **Weather** under **Show on the island** and it never connects there.
- **The calendars you add**, each at its own server, every 15 minutes. Without one it connects nowhere. Whoever has such a link can read the calendar, so the links are kept encrypted for your Windows account in `calendars.dat`, and never appear in the settings, a log or a report. Meetings are kept in memory only.
- **[LRCLIB](https://lrclib.net)**, for lyrics, only once you switch them on. It is sent the title, artist and length of what plays in any player Windows knows of, which includes videos in a browser. With **Page only**, it is asked only when you open that page. The words are kept in memory only.
- **The search engine you chose**, in your own browser, and only once you press Enter on a web result. Nothing is sent while you type: everything else the search finds comes from your PC.

For the music bars, FlowIsland follows what the PC plays while music plays and the bars are on the screen. It turns the sound into four numbers at once, and nothing is kept or sent. It never uses the microphone.

Notifications and what you copied are kept in memory only, and are gone when FlowIsland closes. What an app marks as private, as password managers do, is never kept. **Settings › Island** switches the clipboard list off. The settings file holds your choices, the town you picked, the ids of devices you unticked, your sound profiles, where the files on the shelf are, the names you let through quiet hours, the apps that sent notifications with your rule for each, a count per app of what you open and dismiss, and how often you opened an app from the search. What you type there, and the files you open from it, are never written down. **Settings › Alerts › Forget what it learned** clears those counts and every app without a rule. The detailed log, if you switch it on, notes kinds of events only, never titles, texts, files or people, and stays on your PC. A second file, `batteries.json`, holds thirty days of battery levels by device id; **Settings › Batteries** deletes it.

## Ideas

Everything planned so far is in. Tell what you miss in an [issue](https://github.com/ox1d3x3/flowisland/issues).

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

Made by [Ox1d3x3](https://github.com/ox1d3x3). Reading wireless batteries builds on the work of [Battery Hub](https://github.com/battery-hub/battery-hub), HeadsetControl, OpenRazer and Solaar, and the headset controls on that of several more; see [NOTICE.md](NOTICE.md). Weather data by [Open-Meteo.com](https://open-meteo.com), under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Lyrics come from [LRCLIB](https://lrclib.net) and belong to their authors.

## Licence

FlowIsland is open source under the [MIT licence](LICENSE). Copyright © 2026 Ox1d3x3.
