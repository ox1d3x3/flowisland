# Changelog

## 1.30.0

### Added
- **The search has a bar of its own in the middle of the screen.** It opens out of a small drop on the display the pointer is on, shows only the field at first, and unfolds its results as you type. The Down key, or a click on **Suggestions**, shows your most used apps and open windows before you type anything.
- **Settings › Search and keys › Where it opens** chooses between the middle and the island. Everything the search can do works the same in both places.

### Changed
- The search now opens in the middle at first. To have it back on the island, choose **On the island** there.

## 1.29.1

### Fixed
- **Holding Enter, or a double click, could restart the PC from the search** without waiting for an answer. Restarting, shutting down, signing out and emptying the Recycle Bin now need Enter pressed a second time, at least half a second after the first.
- Results reached with the mouse wheel in the search had no pictures.
- A folder on a PC that is switched off no longer holds up the whole search, and a command with such a path no longer stops the island.

### Better
- Monitors are asked for their brightness only once the island has finished opening, and less often. Some are slow to answer.
- PCs without a built-in screen are no longer asked for one each time.
- The log now also tells when the search or a monitor doesn't answer.

## 1.29.0

### Added
- **Search everything.** The quick search has grown into one field for the whole PC: apps, files and folders, open windows, the pages of Windows' settings, what you copied, sums, units such as `10 km in miles`, number bases, timers, commands after `>` and the web after `?`. It can also put the PC to sleep, restart it or empty the Recycle Bin. What could cost you work asks once more.
- **Your own keys for it.** Alt + Space and Ctrl + Space are one click away under **Settings › Search and keys**, and any other keys can be pressed in. The search has its own switch now, so it works without the other shortcuts, and it is on from the start with Ctrl + Alt + Space.
- **A new look.** A wider panel whose results glide to their places, a mark that follows the arrow keys, the rest of the name shown in grey as you type (Right takes it over), and one kind of result at a time with Tab.
- **More to do with a result.** Ctrl + Enter starts an app as administrator, shows a file in its folder or closes a window. Ctrl + C copies a path. The foot of the panel shows what works, and can be clicked.
- Type a path such as `C:\` to walk through folders, and `brighter`, `darker`, `night light` or `displays` for your monitors.
- The text can be edited anywhere now: arrow keys, Home, End, Delete, and Ctrl + A to mark all of it.

### Good to know
- Files are found by name through Windows' own index. Nothing typed leaves the PC, unless you press Enter on a web result, which opens in your browser.
- PowerToys Run uses Alt + Space as well. Give it other keys or switch it off before you choose those here.

## 1.28.0

### Added
- **Brightness for every display**, from a slider on the open island or with Ctrl + Alt + Page Up and Page Down. It works for monitors that take commands over their cable (DDC/CI) and for built-in screens.
- **A page for your displays**, from the button beside that slider or the taskbar icon's menu. Click a display for what else it takes: contrast, colour temperature, red, green and blue, picture mode, its own volume, its input, HDR, and how bright ordinary windows are in HDR.
- **Refresh rate with one click**, for each display. A rate you have not used before goes back by itself after 15 seconds unless you keep it.
- **Night light** on and off from the open island or with Ctrl + Alt + L, and its strength on the displays page.
- **Settings › Island › Displays** chooses whether the slider and the shortcuts change all displays together, and can switch all of this off.

### Good to know
- What a monitor can do is up to its maker, so the page shows only what yours answers to. If it answers to nothing, look for **DDC/CI** in the monitor's own menu. Televisions seldom have it.
- The shortcuts work once shortcuts are on under **Settings › Shortcuts**.
- Windows has no documented way to switch the night light. FlowIsland changes the same setting as Windows' own switch, which a future update of Windows could move.

## 1.27.2

### Fixed
- **Short stops right after signing in.** Just then Windows can take up to a fifth of a second to find the notification sound or to read a font. Both are now loaded beside the picture instead of holding it up.
- Something copied while another program held on to the clipboard was missing in the list. Now FlowIsland looks again a little later.

### Changed
- The log names a part of FlowIsland that gets no answer from Windows or a device for a minute and a half, which was not noticed before.
- Every version is now tested by opening and closing the island, the menu and the settings many times, to see that no memory or other resources are left behind.

## 1.27.1

### Fixed
- **The island opened and closed by itself, over and over.** With many items on it, the closed island is wider than the open one. A pointer resting at its end opened it, was then beside it, and below it again once it had closed. Now the pointer has to really move onto the island to open it, and it stays open for a moment so that you can follow.
- A pointer right beside the closed island no longer opens it.

## 1.27.0

### Added
- **A small view while you play.** Over a full-screen game the island shrinks to the load of processor and graphics, the battery of a wireless mouse and headset, and the microphone, crossed out while it is muted. Clicks go through it to the game.
- Pop-ups are held back while you play, except for what may interrupt quiet hours: calls, codes, alarms and people you named.
- Choose under **Settings › Behaviour** whether it comes in games, in everything that is full screen, or not at all. It is on for games, unless you had **Minimise in full screen** on.

### Good to know
- It shows over borderless games and most others. A game that takes the display for itself alone (exclusive full screen) hides every other window, this one too.
- FlowIsland looks at which program covers the display, and never into the game itself.

## 1.26.0

### Added
- **Quick search.** Press Ctrl + Alt + Space, or the magnifying glass on the open island, and type:
  - the name of an **app** to open it. Initials and parts of a name work too, such as `vsc`, and what you open often comes first.
  - a **sum**, such as `15% of 80` or `1,250 * 12`. Enter copies the result.
  - a **timer** of any length, such as `10 min` or `1h 30`.
  - something the island does, such as `quiet`, `clipboard` or `lock`.
- The shortcut works once shortcuts are on under **Settings › Shortcuts**, where you can choose other keys for it.

## 1.25.0

### Added
- **Lyrics that follow the song.** The line that is sung takes the place of the title on the closed island. Open the page with all the words with the new button beside the title, and click a line to jump there. Scroll to read ahead; it follows the song again after five seconds.
- They come from [LRCLIB](https://lrclib.net), a free collection, and are **switched off at first**: to find them, FlowIsland sends it the title, artist and length of what plays. The page has a button to switch them on, and **Settings › Island › Music** has the choice to look them up only when you open the page.

### Changed
- The position in a song is exact to a fraction of a second.

## 1.24.0

### Added
- **What you copied.** The island keeps the last 30 texts and pictures you copied. Click one to copy it again. Open the list from the island, the taskbar icon's menu, or with Ctrl + Alt + C once shortcuts are on.
- It leaves out what apps mark as private, as password managers do. The list is in memory only and is gone when FlowIsland closes. Switch it off under **Settings › Island › Clipboard**.

## 1.23.1

### Fixed
- **Half a minute without an island after starting it.** It waited for the taskbar to show before it came in. Where the taskbar is hidden or changed by another program, that took 30 seconds each time. It now comes in at once when the desktop is already there.

## 1.23.0

### Added
- **Your next meeting.** Add a calendar under **Settings › Calendar** and the island shows the next meeting from half an hour before, with the time left. A card comes up ten minutes before and again when it begins, with a **Join** button for Zoom, Teams, Google Meet, Webex and others. Choose how early, or switch it off.
- **Your days on the calendar page**: a dot on each day with something on it, and what comes next. Click a day to see that one.
- The greeting names the next meeting of the day.
- Works with Google Calendar, Outlook, iCloud and every calendar that has a link in iCal format, and with .ics files. Each calendar is added with its own link, so there is nothing to sign in to.

## 1.22.0

### Changed
- **Less work while nothing happens.** The island was drawn again every second although nothing had changed, and looked for devices and notifications just as often with the display off.
- The log says how often Windows really shows a new picture, to find out why movement is uneven on some days.

### Fixed
- **The island comes back after any crash**, also one inside a driver, and the log says where it was. If it keeps crashing, it stops after three times in ten minutes.
- **A new version that crashes in its first two minutes gives way to the one before.** Until now that worked for ten seconds only.
- **Calling off a shutdown closed the island.**
- After a reset of the graphics driver the island could go on without the graphics card, and slower, until it was started again. It now goes back to the card by itself.
- At high refresh rates a short delay could cost a picture more than it had to.
- The last minutes of the battery history are kept when Windows shuts down.

## 1.21.0

### Added
- **The island comes in with an animation.** A drop falls from the top of the screen, stretches, and becomes the greeting.

### Changed
- **The greeting comes right after the start**, and says more: your name, the weather, rain on its way, the emptiest battery, and notifications that wait. If the network isn't there yet, the weather follows as soon as it is.
- **Sooner there after you sign in.** Windows holds the programs in its startup list back for a while. FlowIsland now also sets up a job in Task Scheduler, for your account only and without administrator rights, that starts it at once. **Start with Windows** and Task Manager still switch it off.

### Fixed
- Sound, music and notifications were looked for again only after 10 to 30 seconds when Windows wasn't ready yet.
- Should something go wrong in the first minute, FlowIsland starts once more instead of staying away.

## 1.20.0

### Added
- **The island greets you.** A minute after it starts: good morning, afternoon or evening with your name, and a short look at the weather, each with a sign that moves. Then it goes back to normal.
  - About every ten minutes it shows one thing that is new: rain on its way, a low battery, a change in the weather, tomorrow's forecast, or notifications that wait. Without news it stays as it is.
  - The greeting comes back with the next part of the day, and after you were away for half an hour.
  - Never over music, downloads, notifications, full screen or quiet hours, and not while an app uses the microphone or you are away.
  - Under **Settings › Island** you switch it off, choose how often, and say what to call you.

### Changed
- **A new menu for the taskbar icon**, in the island's own look: four switches on top, then the pages, then the program itself. It stays open while you change several things, and works with the arrow keys.
- The settings' pages are in groups. Devices is now called Batteries.
- The weather page follows your clock: 3 PM or 15:00.

### Fixed
- **A quick click on the island could get lost**, mostly the one on Settings.
- **Start with Windows did nothing after the program was moved.** Windows kept starting the copy in the old folder, or nothing if it was gone, while the switch showed on. The entry now follows the program. The switch also shows when it was turned off in Task Manager, and says so if Windows leaves the program out because its file is set to always run as administrator.

## 1.19.0

### Added
- **Settings › General, with "Install permanently".** FlowIsland runs without installing, as before. One press gives it a place to stay, an entry in Start and in Windows' list of apps, and lets it start with Windows.
  - Opened from Downloads, Desktop, Documents, Pictures or a zip file, it goes to `C:\Program Files\FlowIsland` without asking where. Windows asks for your permission once.
  - In any other folder it asks: stay there, or go to Program Files.
- **Updates stay silent in Program Files.** Two jobs in Windows' Task Scheduler put new versions in place, and bring the old one back if a new one doesn't start.
- **A clean way to remove it**, from Windows' list of apps or its own settings. It gives Windows its pop-ups back, and asks whether to keep your settings.
- `--install`, `--install --here` and `--uninstall --quiet` for scripts.
- The report says how FlowIsland is installed, and whether it runs as administrator, which stops files from being dropped on it.
- **Say what a sound device is.** If its picture is wrong, click the picture on the Sound page, or choose under **Settings › Sound**. FlowIsland remembers it, on any port.

### Changed
- **Start with Windows** moved to the General page.
- Less work each time you switch between apps, so that the island's motion isn't held up.
- **Check now answers where you asked.** With the settings open, "Up to date" shows on their Updates page and no longer on the island. A download shows there as well, with its progress. Chosen from the taskbar icon's menu, the answer is on the island as before.
- **Sound devices are recognised from several clues**, not only the words in their name: the same device over Bluetooth or its receiver, its own name, what Windows takes it for, and whether it comes with a microphone. More headsets, earbuds and speakers are known by name.
- **The open settings leave the island more time.** Beside a moving island they take less than half the processor time they did, which matters most on fast displays.
- **The settings need half the memory**, as both windows now share one way to the graphics card.
- The detailed log counts late pictures every ten seconds, so that a stutter can be traced to what was going on.

### Fixed
- Task Manager and the file's properties show the right version.
- **The taskbar icon's menu closes when you click anywhere else**, also when Windows keeps the keyboard with another app.
- **A page chosen in that menu waits five seconds for your pointer**, instead of closing before you get there.
- A headset that Windows calls "Headset Earphone", such as HyperX ones, no longer shows earbuds.

## 1.16.0

### Added
- **You choose what always shows.** Settings › Island has one list with the time, date, weather, batteries, processor, graphics, memory, network, free disk space and volume. Set each to **Always**, **When needed** or **Off**, and drag them into the order you like.
  - *Always* keeps it on the closed island, also beside music and a timer, and while the island hides itself.
  - *When needed* shows it when it matters, such as a low battery, a processor over 80% busy or a fast download.
- A live picture of your island above the list, by itself and beside music.
- "A little", "The usual" and "Everything" to start from.
- Free disk space and volume on the closed island.
- Music can stay on the island while paused, or never show there.

### Changed
- When something joins or leaves the island, it fades over while the island grows or shrinks.
- Your choices from before are kept. Processor, graphics, memory and network that you had on now also show beside music.

## 1.15.0

### Changed
- **The music bars show the music itself.** Each bar follows its own range, from bass on the left to treble on the right. Before, all four moved with the loudness and a made-up wave set them apart.
- They adapt to quiet and loud music, and stand still when nothing plays. If Windows doesn't let the sound be followed, such as when an app has the device to itself, they go by the loudness as before.
- FlowIsland listens to the PC's sound only while music plays and the bars are on the screen. It turns the sound into four numbers at once and keeps none of it. It never uses the microphone.

## 1.14.0

### Fixed
- **Restart to update** no longer leaves a frozen Settings window on the screen for ten seconds. The window closes at once and opens again in the new version. The update to this version itself can still do it once, as the old version carries it out.

### Added
- **Choose the profile of your keyboard.** Click it on the open island, or on the Devices page. A keyboard on its cable now shows there too, if it has profiles to choose from.
  - Keychron with magnetic switches (HE and TMR), on the cable.
  - Wooting Two HE (ARM), 60HE, 60HE+, 60HE v2, 80HE, 80HE+ and UwU. The choice lasts until the keyboard is unplugged.
  - MCHOSE Ace 68 Air II and III, Ace 68 II, Ace 68 V2 III and Mix 87 III.
  - AULA HERO 68 XS, on the cable.
- The profile is read back after each change. Keys, lights and switch settings are never touched.

## 1.13.0

### Added
- **The mouse page for more brands.** Each change is read back from the mouse, as before.
  - ASUS ROG and TUF: profile, polling rate up to 1K and DPI, for the Chakram, Chakram X, Gladius II, Keris, Keris Wireless and AimPoint, Harpe, Spatha X, Strix Impact and Impact II, Strix Carry, Pugio, TUF M3 Gen II and M4 Air. Models behind the shared Omni receiver are not included yet.
  - Rapoo: polling rate up to 4K and the DPI stages, for the VT and V series with 4K or HSDM. Their battery now shows for more models too.
  - Pulsar X3: polling rate and the DPI stages of the profile in use.

## 1.12.0

### Added
- **A page for your mouse.** Click it on the open island, or on the Devices page, to choose its onboard profile, polling rate and DPI, without the maker's software or website. **Change this DPI** moves the one in use up or down.
- For ATK, VXE, VGN and other mice with the same chip: profiles 1 to 4, up to the fastest rate of the receiver, and the DPI stages of the profile in use. Changes are kept in that profile, in the mouse. Models that FlowIsland doesn't know for certain show their stages without a number, and up to 1K.
- For Logitech G mice and keyboards: the profiles that are switched on in the device, and **Custom** for a rate and DPI of your own, which last until the mouse is switched off.
- For Razer mice: DPI and a polling rate of up to 1K.
- Only what a device says it can do is offered, and rates and stored values are read back after each change. FlowIsland never pairs, resets or updates a device.

## 1.11.0

### Added
- **Set up notifications with one press.** The first card and **Settings › Alerts** now turn on Do not disturb in Windows for you, so that only the island shows notifications. **Put it back** restores what was there before. No administrator is needed. If Windows forgets it after a restart, FlowIsland sets it again, unless you turned it off yourself.
- **A second battery warning.** When a wireless device is nearly empty, the island says so once more and for longer. The first warning stays longer too.

### Better
- **Downloads have the bubble beside the island.** They no longer take the island over, so music, timers and messages stay on it. The bubble pulls away when a download begins, counts what has arrived, names the file when you point at it, and takes you to it when it is done.
- **The button at the top right of the open island opens Settings**, and so does the right mouse button. The short menu is now only on the icon beside the clock. A right-click on a notification still offers its app's rule.
- Looking for full-screen apps, and showing a file in its folder, no longer hold the island up while Explorer is busy.
- The preview in Settings is redrawn less often while the island moves, which leaves more time for the movement itself.
- Unfinished files left behind in the Downloads folder are looked at every five seconds instead of twice a second.
- The detailed log names what was slow.

### Fixed
- At the very first start, Windows' question about sharing your location no longer covers the island's first card. It comes after you have answered the card.

## 1.10.0

### Added
- **A second bubble for updates.** When an app or part of Windows is being installed or updated, a bubble pulls away from the island and shows how far it is. The island itself carries on: music, notifications and hover work as before. Point at the bubble for the name, click it for the details, and it slips back in when all is done.
- Apps from the Microsoft Store and FlowIsland's own updates show a percentage. For Windows and driver updates the ring turns instead, because Windows doesn't tell how far those are. Programs that update themselves, such as browsers, are not seen.
- See it at once with **Settings › Alerts › Send samples**. The same page can switch it off.

## 1.9.0

### Fixed
- **Choosing Quick, or clicking close to any button in Settings, could make FlowIsland seem frozen.** A press that ended beside the button left the settings window holding the mouse, so the island and even the window's own cross got no clicks. A press now always lets go of the mouse, and FlowIsland notices and corrects it if that should ever happen in another way.
- The island stands still no more while the settings window is moved by its title bar.
- Media and sound controls try again when Windows isn't ready for them right after signing in. Before, they stayed away until the next start.

### Better
- **This PC opens smoothly.** Its lines glide instead of jumping once a second, numbers ease to their new value, and the first reading is there when the page opens.
- Settings are written away from the screen's own thread, so a slow disk can't hold up a movement. They survive a power cut, and one setting that can't be read no longer costs the others.
- Nothing is drawn or measured while the display is off.
- After a crash FlowIsland starts again by itself.

### Added
- **System load on the closed island**: processor, graphics, memory and network, any of them together. Choose under **Settings › Island** or in the right-click menu.
- **Detailed log**, off at first, under **Settings › Advanced**. It notes what happens to the millisecond and where it gets stuck, but never titles, texts, files or people.
- **Make a report** gathers the logs, settings and devices in one file without names, towns, files or app names, shows it to you and opens the page where you can send it. Nothing is sent by itself.

## 1.8.0

### Added
- **File shelf.** Drag files or folders onto the island to keep them at hand. The shelf opens under them; drag one out again wherever you need it, drag everything out at once, or click a file to open it. It holds up to 30.
- Files stay where they are: the shelf only remembers the place, and taking something off it deletes nothing.
- **Settings › Island** can switch this off.

## 1.7.0

### Added
- **Downloads.** While a browser saves something to your Downloads folder, the island shows its name and how much is there; the open island adds the speed, for up to three files. When a file is complete the island says so, and a click shows it in its folder. Works with Chrome, Edge, Firefox, Opera and other browsers based on them.
- **Settings › Alerts** can switch this off. FlowIsland looks only at names and sizes in that folder. Browsers don't tell other apps how large a file will be, so there is no percentage.

## 1.6.0

### Added
- **How busy your PC is**: a page with the processor, graphics, memory and network over the last minute, the room left on Windows' drive, and how long the PC has been on. Open it with the chip at the top of the island, or from the right-click menu.
- **Settings › Island › Processor load** keeps the processor's load on the closed island. It is off at first.
- Nothing is read while nobody looks, so this costs no power.

## 1.5.0

### Added
- **Microphone and camera alerts.** The island says when an app begins to use the microphone or the camera. An orange dot for the microphone and a green one for the camera stay on it for as long as they are in use, also while music plays.
- The open island lists who is listening or watching. Click an app to get to Windows' switches for it.
- **Settings › Alerts** can switch this off. FlowIsland reads the notes Windows keeps for its own privacy settings, never a sound or a picture.

## 1.4.0

### Added
- **Battery history with the time left.** Click a device's level on the Devices page to see how its battery went over a day, a week or a month, when it was charged, how much an hour of use takes and how long it will still last. FlowIsland learns that from real use, so it needs a few percent first; time in which a device sleeps or the PC is off doesn't count.
- The Devices page shows the time left, or until full, beside each device.
- **Settings › Devices** can switch the history off or delete it. It covers thirty days and stays on your PC.

## 1.3.0

### Added
- **Rules for each app**: smart, always show, silent or block. Set them under **Settings › Apps**, or right-click a notification in the island.
- **Quiet hours**, on a schedule or right now with the moon in the panel. Calls, security codes, alarms, chosen people and apps you set to always show still get through; the rest waits in the list. A small moon on the closed island says that it is quiet.
- **Keyboard shortcuts** that work in every app: open the island, open or dismiss the notification on show, mute the microphone, switch output or sound profile, and quiet now. They are off until you switch them on, and you can choose your own keys.
- **Sound profiles**: save an output with its microphone, then switch both with one click on the Sound page, in the right-click menu or by shortcut.
- Settings pages for apps, quiet hours, sound and shortcuts.

## 1.2.2

### Fixed
- **The island and Settings stood still for up to a second**, above all while the pointer moved: a page opened late, and the light stayed behind the pointer. FlowIsland waited for Windows to confirm each picture, and on some PCs that answer doesn't always come. It now follows the beat of the screen instead, and a new picture takes the place of one that hasn't been shown yet, so nothing is left to wait for.
- The island keeps moving while its right-click menu is open.

## 1.2.1

### Fixed
- **Stutter, and freezing with the settings window open.** Pictures could pile up faster than Windows shows them, and then drawing stopped, at times for seconds. Each picture now waits for the screen first, which also shows the pointer's newest position.
- The island and the settings window keep moving while FlowIsland asks for a town.
- A fast mouse, such as one with an 8 kHz receiver, can't hold drawing up any more.

### Changed
- With **Open on hover** off, the first click opens the whole island. Choose the calendar, weather or batteries from there. With it on, resting the pointer opens the whole island too.
- Open on hover reacts after 0.08 seconds instead of 0.22.
- The log says how even motion was on your display, and where drawing got stuck if it did.

## 1.2.0

### Added
- **Settings window** with a live preview of the island. The right-click menu keeps only what you use often.
- **Themes**: sixteen of them, besides black, white and following Windows.
- **Your own colours**: choose a background, an accent and a second colour, save up to twelve combinations, and share one as a code. Text always stays readable.
- **Feel**: calm, fluid, lively or quick motion.
- The display the island is on, its distance from the top and the shape of its corners.
- How long to rest the pointer before it opens, when it closes, when it dims and how far, how strong its light is, and at which level a battery is low.
- Reset all settings.

## 1.1.0

### Added
- The closed island shows the time, date, weather and batteries. Choose which in the menu; it grows and shrinks to fit. Click one to see more.
- **Weather**, with the next hours and days, for a town you choose or where Windows says you are.
- **Calendar** with week numbers.
- **Devices** page with every level, and a switch for each to keep it on the island.
- **Open on hover**: rest the pointer on the island and it opens. It can be switched off.
- Batteries of about 1,800 more mice, keyboards, headsets and controllers, among them Attack Shark, Rapoo, LAMZU, WLmouse, Glorious, MCHOSE, Keychron, NuPhy, Akko, AJAZZ, Darmoshark, ASUS, MSI, Alienware, Turtle Beach, Audeze, Jabra, Poly, EPOS, JBL, 8BitDo, GameSir, Flydigi and Nintendo.
- Headset page: noise cancelling, transparency, equaliser and more for Nothing, CMF, Sony, Bose, Sennheiser, Samsung, Huawei, Honor, OPPO, OnePlus and realme headsets, with the level of each earbud and the case.
- Batteries of AirPods and Beats, and of other earbuds that share them over Bluetooth.
- **Minimise in full screen**: the island slips away while a game, video or other full-screen app is open. Off unless you switch it on.

### Changed
- The wheel changes the volume over the open panel too, unless there is a list to scroll.
- "Hide in full screen" is replaced by the setting above.
- Pictures go straight from the graphics card to the screen, one for every refresh of the monitor: 60, 144, 240 Hz or more. Motion advances in even steps, text glides instead of jumping between pixels, and the music bars run at 60 pictures a second.
- Sharper album covers and app icons on 4K and 8K monitors. A change of monitor, resolution, scaling or refresh rate is followed at once.

## 1.0.2

### Added
- Batteries of ATK mice such as the A9, on every receiver ATK makes for them, and of the many mice and keyboards with the same chips inside: VXE, VGN, Pulsar, G-Wolves, DAREU, Redragon, HATOR, HECATE, Endgame Gear, CHERRY XTRFY, Pwnage, Corsair SABRE v2, AULA, Royal Kludge, MCHOSE and others.
- `--report` lists every USB and Bluetooth input device with its name, so a missing one is easy to spot.

### Changed
- A device that didn't answer is asked again after 15 seconds instead of a minute, as a mouse that is resting stays silent.

## 1.0.1

### Fixed
- The laptop's battery was missing from the island until its percentage first changed. It now shows from the start.

- Update checks try again without the Windows proxy settings when those lead nowhere, and sooner after a failure.

### Added
- Batteries of Nothing and CMF earbuds, which Windows doesn't show. The level is that of the emptier side.
- The date beside the time on the closed island. It can be switched off in the menu.
- Battery levels of any device Windows keeps one for, not only those paired by Bluetooth address.
- **Show every battery** in the menu, and connected devices without a known level are listed there too.

## 1.0.0

### Added
- Batteries of wireless mice, keyboards, headsets and controllers, and of a laptop itself, always on the closed island. Each kind of device has its own icon, low ones come first, and you pick which to show.
- Messages when a wireless device connects, disconnects or runs low.
- Sound page: choose the output and microphone, set and mute both, and set the volume of each app.
- Automatic updates: new versions are fetched from GitHub, checked and installed while the island is idle. If one can't run, the previous version comes back.
- Volume card: turn the wheel over the island for a large slider, the current loudness, the outputs with their icons and batteries, and a microphone switch. Shift and the wheel changes the output; a middle click mutes.
- Volume slider in the panel.
- Light around the played part of the media bar, coloured by the album art.
- `--report`, which writes down the devices the app can see.

### Changed
- Smoother motion: the old picture fades into the new one, parts of the panel arrive in turn, pages slide, and the music bars follow the real sound. All of it stops when animation effects are off in Windows.
- Larger media controls, placed under the progress bar.
- The panel shows three notifications at a time instead of four; scroll for the rest.

## 0.2.0
- Black and white themes, colour choices, and glass or solid background.

## 0.1.0
- Island and notch, notifications with smart sorting, music, timer, volume and battery.
