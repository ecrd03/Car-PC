# Car PC build plan

The target is a **2004 Lexus IS300** running this **Linux MacBook Pro (MacBookPro11,3)**. Develop on its built-in display and add a **7-inch touchscreen** later. Keep telemetry and media usable offline. Google Maps is the primary navigation destination. Use a USB FM transmitter for audio through the car’s FM radio.

## Seven-inch layout and Google Maps

- [x] Use a monochrome dashboard with Spotify home, Maps, Vehicle and Audio. Host Spotify in Chrome and Google Maps in an embedded WebKitGTK view. Show numeric readings above the map and skip gauges. Use no phone pairing, Android Auto, phone audio routing or lockouts.
- [ ] Validate USB GPS with gpsd and the native OpenStreetMap tracking view. Keep this separate from Google Maps route planning. Test at 800×480 and 1024×600.
- [ ] Verify whether fuel level and oil temperature are available independently. Keep oil and coolant temperature distinct. Estimate range only with measured usable fuel and calibrated consumption. Show unavailable for missing or stale data.

## Target architecture

The simulator is test-only. The daemon, database, hardware and voice services below are future work.

Use Rust for the device drivers, services, and application logic. Use eframe and egui for the native Rust touch UI. VS Code is the editor. Add C++ behind a small C interface only if a vendor SDK requires it or profiling identifies a specific bottleneck.

```text
USB OBD adapter → carpcd → latest readings → Unix socket → egui dashboard
                                └──→ bounded log queue → SQLite
MacBook → PipeWire → USB FM transmitter → car FM radio → speakers
Microphone → voice worker → local command checks → screen router / media player
ACC controller → power service → Linux shutdown
```

- **carpc-core** owns units, timestamps, data quality, screen state and command rules. Share types across Rust crates. Every reading includes its source and age.
- **carpcd** runs independently of the display under systemd. Use Tokio for serial I/O and timeouts. Publish the newest values through a permission-restricted local socket. A slow UI skips old frames. A slow disk drops log samples with a visible counter. Cap retention by size and age.
- **carpc-ui** launches in the graphical session. Use large touch targets, high contrast and local day/night scheduling. Reuse the existing DAY_START and NIGHT_START preferences. Keep GNOME setup optional because the development machine runs Cinnamon.
- **Power and voice** run separately. Only the power service can request OS shutdown. Voice has no shell, raw OBD or power access.

## Build order and acceptance tests

### 1. Prove responsiveness on the MacBook

- [x] Create a Cargo workspace with core, Linux integration, simulator and UI crates.
- [ ] Add the daemon and check stale readings and reconnect behavior with a real adapter. Test simulator fixtures separately from the production app.
- [ ] Measure frame timing with Spotify playing while Maps is open.

### 2. Read real telemetry while parked

- [ ] Start with one USB ELM327-compatible or OBDLink adapter. Use a stable device path and restricted serial permissions. Add Bluetooth after USB passes reconnect tests.
- [ ] Discover supported PIDs. Request RPM (01 0C), speed (01 0D) and coolant (01 05). Read stored codes (03) on demand. Keep an explicit read-only request list. Exclude clearing codes and actuator commands.
- [ ] Serialize requests. Aim for 5 Hz each for speed and RPM and 1 Hz for coolant, then adapt to measured round-trip times. Mark stale after three missed intervals and disconnected immediately on link loss. Back off and reconnect.
- [ ] Compare readings with a trusted scanner. Replay truncated, malformed and unsupported responses. Test adapter removal, disk full and daemon restart. Check whether the adapter continues drawing power after key-off.

### 3. Bench-test automotive power before installation

- [ ] Confirm vehicle voltage, computer power connector, display, USB load and peak startup draw. Plan for the MacBook’s MagSafe 2 input. Verify the charger rating and a compatible automotive DC supply under sustained load. Budget separately for the panel, hub and peripherals. Bench-test boot and wake on charger restoration before assuming automatic startup.
- [ ] The internal battery can keep the laptop running after external power is cut. Provide an independent ACC signal to Linux, verify shutdown on battery, and test closed-lid cooling and battery condition before mounting.
- [ ] Treat 6–24 V as a proposed operating range. Verify crank behavior, reverse polarity and load-dump protection separately. A load dump is a transient, not a fixed 14.5 V threshold. See [TI automotive input protection](https://www.ti.com/tool/TIDA-01167).
- [ ] Use a professionally reviewed, fused battery feed with ACC as a sense signal. Require independent low-voltage cutoff and a hardware shutdown deadline. Avoid the socket inverter. Select fuse, wiring, cutoff and delay from actual hardware and vehicle specifications.
- [ ] ACC on starts the computer. ACC off starts a configurable grace period. Cancel if ACC returns before shutdown begins. Otherwise flush logs, stop services and request shutdown. The controller cuts output after confirmed halt or its deadline. If ACC returns during shutdown, finish and restart.
- [ ] On a bench supply, test crank dips, rapid key cycles, low voltage and a hung OS. Pass 20 normal cycles without database damage. Measure parked draw across the entire installation and compare with the vehicle's standby budget before mounting.

### 4. Integrate audio and media

- [ ] Select a USB FM transmitter that accepts live USB audio from Linux. Verify it appears as a PipeWire output. A USB port for power or flash drives alone is insufficient for direct USB audio. If using a USB-powered transmitter with AUX input, connect the MacBook headphone output to it instead.
- [ ] Tune the transmitter and car radio to the same locally unused frequency. Test music and voice prompts with the engine off and running. Verify the frequency and audio output survive an ignition cycle.
- [ ] Route through PipeWire. Remember output selection, cap startup volume, duck music during prompts and recover after USB reconnect. Test engine-off and engine-running noise. Investigate grounding before adding an analog isolator.
- [ ] Connect Media to a local player via MPRIS. Verify play, pause and next offline.

### 5. Add navigation, context and Gemini Live

- [ ] Route voice requests through the same Google Maps launcher. Confirm ambiguous destinations while parked. Keep Climate hidden until vehicle-specific data is available. Start with display only.
- [ ] Begin with push-to-talk, a visible mic indicator and mute. Use [Gemini Live function calling](https://ai.google.dev/gemini-api/docs/live-tools) for show_screen, read_telemetry and media_control. Keep credentials outside the webview and repository. Send only requested data. Do not retain microphone recordings by default.
- [ ] Validate every request locally. Keep manual access available. Show brief alerts without interrupting navigation. Let the user override automatic screen changes. Never infer parked status from a single zero-speed sample.
- [ ] Test network loss, noisy audio, invalid commands, duplicate calls and stale vehicle data. Touch controls and telemetry must keep working when voice fails.

## Decisions before ordering parts

| Decision | Information needed |
| --- | --- |
| Vehicle integration | 2004 Lexus IS300 — verify market, existing stereo, amplifier and available inputs |
| Installed computer | MacBookPro11,3 — verify charging, boot behavior and cooling |
| Display | 7-inch touchscreen — measure dash opening, mounting depth, daylight visibility and resolution |
| Connectivity | USB ports, GPS source, microphone and hotspot availability |
| Budget | Total parts and installation limit |

Keep factory instruments and controls available. Complete bench and parked tests before any road evaluation. Have a passenger collect observations during road tests.
