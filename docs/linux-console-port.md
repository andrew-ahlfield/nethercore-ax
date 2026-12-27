# Linux Console port: status and map

Work in progress on the `linux-console-wip` branch of this fork. It does not build yet.

## What already works on Linux (upstream `main`, unmodified)

- `cargo build --bin ax-console` and `cargo build --bin ax-devkit` succeed with the packages in CONTRIBUTING.md.
- `ax-devkit copy pulse pulse` and `ax-devkit export pulse pulse.axrom` produce ROMs.
- `ax-console window pulse.axrom --session session.json --ticks 240 --neutral --out r1` opens a Vulkan window and draws the game (checked under Xvfb with lavapipe). Headless `run`, `draw` and `check-*` commands work as upstream CI says.

## What is missing for live play

`window --split-kbm` and the launcher's **Play locally** are compiled only on Windows. The branch adds a `desktop` cfg in build.rs (set for Windows and Linux) and starts moving portable `cfg(windows)` gates onto it. Every step pulls in the next module, because the Windows code is one connected unit:

main.rs live path -> presentation.rs `Host`/`Desktop` (all of it: scene, prompts, monitor overlay)
-> video.rs (`Player`) -> launcher `controls`, `playing`, `library`, `progress`
-> launcher `room` and `direct::Invitation` (online play, which can stay Windows-only).

## Real Win32 calls that need a Linux counterpart

| File | Call | Linux plan |
|---|---|---|
| local.rs | `GetKeyState`, `GetSystemMetrics(SM_SWAPBUTTON)` | track held keys and buttons from winit events; no swap |
| local/layout.rs | `MapVirtualKeyW`, `VK_*BUTTON` | use the scancode as the key id; own button ids |
| local/pads.rs | Windows.Gaming.Input | gilrs (new dependency) or evdev |
| local/pointer.rs | `GetClipCursor`/`ClipCursor` | winit `set_cursor_grab` |
| video.rs | `IDXGIFactory4::IsCurrent`, `GetMonitorInfoW` | always current; monitor size from winit |
| presentation/monitor.rs, launcher.rs | clipboard-win | arboard or skip paste |
| launcher.rs | `GetDriveTypeW`, file attributes | statvfs or skip |
| desktop.rs | `GetOpenFileNameW`, `MessageBoxW` | zenity/xdg portal; stderr |
| main.rs | `PeekNamedPipe` (DevKit pairing) | poll(2) on stdin |
| launcher/room.rs, direct/wire | sockets, pipes, adapters | keep Windows-only for now |

At the point this branch stopped, `cargo build --bin ax-console` reported 80 errors, mostly launcher/library.rs, playing.rs and controls.rs depending on Windows-only `Launcher` fields.
