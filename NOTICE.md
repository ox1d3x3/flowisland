# Notices

FlowIsland itself is under the [MIT licence](LICENSE). This file covers the work of others.

`src/core/brands.json` and `brands.test.json` are made from Battery Hub's device table and drivers by the scripts in `tools/brands`, and are under its licence below.

The ways of reading batteries in `src/core/battery.rs`, `src/core/razer.rs` and `src/core/receivers.rs` were written for FlowIsland from protocol facts and product ids collected by others:

- [Battery Hub](https://github.com/battery-hub/battery-hub), used as the main reference, under the MIT licence below
- [HeadsetControl](https://github.com/Sapd/HeadsetControl), [OpenRazer](https://github.com/openrazer/openrazer), [Solaar](https://github.com/pwr-Solaar/Solaar) and the Linux kernel's HID drivers, where most of these protocols were first documented

The program includes the `windows`, `serde` and `serde_json` Rust libraries, each available under the MIT licence.

The headset controls in `src/core/headset` were written for FlowIsland from the message formats described by these projects and people. No code was taken from them.

- Nothing and CMF: [Bharadwaj Raju](https://bharadwaj-raju.github.io/posts/nothing-ear-2-on-linux) and [nothing-toolbox](https://github.com/marc-alexis-com/nothing-toolbox)
- Sony: [open-sound-connect](https://github.com/clever-mechanisms/open-sound-connect) and [SonyHeadphonesClient](https://github.com/mos9527/SonyHeadphonesClient)
- Bose: [bosectl](https://github.com/aaronsb/bosectl)
- Sennheiser: [momentum-control](https://github.com/Ariazonaa/momentum-control)
- Huawei and Honor: [freebuds-client](https://github.com/hrbtnog/freebuds-client)
- AirPods and Beats levels: [BatteryTray](https://github.com/qu1ncky/BatteryTray)

What the mouse page asks and changes comes from these, all under the MIT licence. FlowIsland's code is its own.

- ATK, VXE, VGN and relatives: [omarchy-atk-a9](https://github.com/Acid-hastam/omarchy-atk-a9)
- Logitech: [RGHub](https://github.com/fuminux/RGHub) and [OpenLogi](https://github.com/AprilNEA/OpenLogi)
- ASUS: [libratbag](https://github.com/libratbag/libratbag) and [control-center](https://github.com/Artwinter/control-center)
- Rapoo: [rapoo-control](https://github.com/nico2525nn/rapoo-control)
- Pulsar: [mousectl](https://github.com/D3m0nZOnFire/mousectl)

How the keyboards tell and change their profile was learned from the notes of [keyboard-protocol](https://github.com/OpenMouse-Project/keyboard-protocol). It is under the AGPL, so no code was taken from it.

Weather data by [Open-Meteo.com](https://open-meteo.com), under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). FlowIsland rounds it for display.

Product names belong to their owners. FlowIsland is not connected with any of them.

## Battery Hub

MIT License

Copyright (c) 2026 Battery Hub contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
