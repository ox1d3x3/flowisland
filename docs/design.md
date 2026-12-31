# FlowIsland design (approved 2026-12-31)

**Intent.** A ColorOS 17 style live island for Windows 11 that fully replaces Windows notification pop-ups and sorts them intelligently. "FlowIsland" is a working name.

**Goals.** Rust, stable, light, interactive. Every toast appears in the island. Optional macOS-style notch. OLED safe. Dynamic theme.

**Non-goals.** Pressing buttons that belong to another app's toast (no official Windows API). AI services, or any network use besides updates. Injection into other processes.

**Anti-goals.** Redrawing while nothing changes; covering full-screen games; losing notifications.

## Approaches
1. **Native Rust, Direct2D (picked).** Small and fast; most work.
2. Tauri/WebView: quick to style, but far heavier in memory.
3. Rust UI toolkit (Slint/egui): less control over the shape and transparency.

## Behaviour
- **Idle:** black pill with time and unread count, or a notch joined to the screen edge.
- **New notification:** the shape springs open with icon, app, title, text. Click opens the app, swipe dismisses, hover pauses. One-time codes get a Copy button.
- **Expanded:** click the pill. Header, music, timer, sorted notifications grouped by app.
- **Smart sorting, all on-device:** score = kind urgency + what the user tends to open or dismiss per app, fading with age. Calls and codes outrank messages, which outrank promotions. Higher score also shows first and longer. Nothing is silently dropped.
- **Live activities:** music and timer; both at once splits the pill. Volume and battery appear briefly.
- **Theme:** black, white or matching Windows; accent from album art, then app icon, then Windows accent colour.
- **OLED:** true black, pixel shift each minute, dim or hide when idle.
- **Full screen:** hides; missed notifications remain in the list.
- **Replacing pop-ups:** the user turns on Do Not Disturb (Windows has no public API for it). First run explains this and opens the right settings page.

- **Wireless devices:** Bluetooth levels and connections come from Windows; USB receivers are asked directly, only for known product ids. Silence means asleep, not disconnected.
- **Sound:** output, microphone and per-app volume, and choosing the default device. The volume keys show a small message; the wheel or the pointer opens the volume card. A notification waits until the card closes.
- **Updates:** `update.json` on the latest release names the version and checksum. Download, compare, trial start, swap by renaming, restart when idle, and go back if the new version fails at once.

## Builder calls
- Choosing the default sound device uses `IPolicyConfig`, which Microsoft does not document. If it ever goes away, only that action stops working; the failure is logged.
- Device conversations live in `core/battery.rs` behind a small trait, so they are tested without hardware.
- Glows are drawn from small generated textures and notch corners from Bezier curves, so they render the same everywhere.
- Drawing goes to a layered window via Direct2D instead of DirectComposition: clicks pass through transparent pixels natively, and this path can be exercised under Wine.
- Use the live notification event when Windows allows it, otherwise check once a second. This avoids needing a certificate to run the app.
