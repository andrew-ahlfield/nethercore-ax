# Linux Console port: status and map

The `linux-console-wip` branch of this fork builds and plays the Console on Linux: the launcher, live local play, split keyboard and mouse, gamepads, DevKit test runs and a two-Console match on one machine. Checked on Linux Mint (X11) with a real Xbox pad, and under Xvfb with lavapipe.

## Building

Install the packages in CONTRIBUTING.md (on Ubuntu: `libasound2-dev`, `libudev-dev`, `pkg-config`, CMake and GCC), then:

```sh
cargo build --release --bin ax-console --bin ax-devkit
```

Optional at run time: `zenity` or `kdialog` for the **Open a cartridge** picker and error dialogs.

## Playing

- `ax-console` opens the launcher. `ax-console GAME.axrom` opens it on one cartridge. **Play locally** starts live play.
- `ax-console window GAME.axrom --session session.json --ticks 4096 --split-kbm --out NEW_DIR` plays one session with two players on one keyboard and mouse.
- A gamepad joins with F8, as on Windows. A pad connected before launch joins by itself.
- `ax-devkit try NAME DIR` opens every windowed example in a play window, including Pulse and Cue.
- Library and progress live under `$XDG_DATA_HOME/Nethercore/AX` (default `~/.local/share/Nethercore/AX`). Windows uses `%LOCALAPPDATA%` for the same tree.

## How the port is built

`build.rs` sets a `desktop` cfg for Windows and Linux. Code that is portable once its Win32 calls are replaced moved from `cfg(windows)` to `cfg(desktop)`. Real Win32 calls stay on `cfg(windows)`, each with a Linux counterpart:

| Windows | Linux | Where |
|---|---|---|
| `GetKeyState` | held-key table fed from winit window and device events, by evdev scan code | local/held.rs |
| `MapVirtualKeyW`, `VK_*BUTTON` | scan code as the key id; own mouse ids; raw X11 buttons mapped to Windows numbering | local/held.rs, local/layout.rs |
| `GetSystemMetrics(SM_SWAPBUTTON)` | never swapped | local.rs |
| Windows.Gaming.Input | gilrs behind the same `Gamepad`/`GamepadReading` shape; only devices with a south button and a left stick count | local/wgi.rs |
| `ClipCursor` | `set_cursor_grab` (confined, else locked) | local/pointer.rs |
| clipboard-win | arboard (X11 and Wayland data control) | clipboard.rs |
| `GetOpenFileNameW`, `MessageBoxW` | zenity, then kdialog; stderr plus `zenity --error` | desktop.rs |
| `GetDriveTypeW`, reparse attributes | `statfs` network filesystem check; symlinked ancestors refused | launcher.rs |
| `IDXGIFactory4::IsCurrent`, `GetMonitorInfoW` | always current; whole monitor as the work area | video.rs |
| `PeekNamedPipe` | `FIONREAD` plus `poll` for hangup | main.rs |
| `GetBestInterface` | UDP connect route probe, matched against `if-addrs` | launcher/room.rs |
| DevKit job object | stdin pipe still carries the ready byte and liveness | apps/devkit/devkit.rs |

Two platform differences needed behaviour changes, not just a new call:

- X11 reports a covered window as `Occluded`; Windows only does so when it is minimized. Linux ignores `Occluded`, or a covered window would stop presenting and a networked match would time out.
- A process forked by another thread holds our open files until it execs. On Linux that briefly keeps a released `flock` (progress saves) or a closed pipe end alive. Progress retries its lease for about 50 ms, and the pipe hangup test waits it out.

## Tests

`./tools/check.sh ci` passes on Linux (Python 3.14 is needed for the tool tests, as CONTRIBUTING.md says). Tests that simulate a Windows share-mode lock stay Windows-only.

The desktop and GPU tests marked `#[ignore]` now build on Linux and pass under Xvfb with lavapipe, with real input devices hidden:

```sh
Xvfb :58 -screen 0 1920x1080x24 &
export DISPLAY=:58 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
bwrap --dev-bind / / --tmpfs /dev/input --tmpfs /run/udev \
  cargo test --locked --test console --test direct_peer -- --ignored --test-threads=1
```

Run the Console's own ignored tests one per process (`--exact NAME`): winit allows one event loop per process. `opus::wav::qoa_landmarks` needs ffmpeg 7 or later for its QOA decoder.

Dev builds optimize `sha2`: Linux keeps debug info inside the executable (about 370 MB), and a peer hashes its own executable before the first packet. Unoptimized, that missed the peer handshake wait.

## Known gaps

- Wayland: winit delivers raw `DeviceEvent::Key` only on X11, so split keyboard and mouse is X11 (or XWayland) only. Everything else should work on Wayland but is untested.
- Key labels in the controls screen are by US position (`KeyA` shows as `A`), not the active layout.
- No work-area inset: a fullscreen window covers panels.
- LAN and Internet play were checked only between two Consoles on one machine, not across machines.
- The user guides in `docs/` (console.md, peer-input.md) still describe the launcher and live play as Windows-only.
