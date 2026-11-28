# To-Do Notch for Windows implementation plan

The first milestone is a local reference for the five Figma states and a development environment check. See [DESIGN.md](DESIGN.md) for measurements and original assets. Native behavior is the first implementation milestone because window compositing, hit testing, and focus determine whether the utility works alongside other Windows apps.

## Architecture

- **Tauri 2 and Rust** own one frameless, transparent, topmost window, the tray, monitor selection, shortcut registration, startup settings, fullscreen detection, and persistence. The interface runs in the Windows WebView2 control with bundled assets.
- **React and TypeScript** own the UI, hover and editing states, accessible controls, and rendering. Use Motion to drive one interruptible geometry timeline. During transitions, coalesce size updates so the native window stays centered and follows the visible silhouette without accumulating queued resize requests. Leave the window idle between transitions.
- **Windows placement** uses the selected display's full physical bounds and per-monitor DPI. Apply size and position together on the UI thread without activating the window. Recompute on DPI and display topology changes. Persist the display identity, with a primary-monitor fallback when it is disconnected. Preserve the saved selection for reconnect.
- **Click-through and focus** are proof-of-concept requirements. Try a native window region derived from the rendered outline and test its interaction with WebView2, including its child window and the smoothing of the silhouette. Keep hover and window transitions non-activating. Verify that deliberate keyboard interaction can still focus the input or inline editor. Verify outside clicks against a separate process.
- **Local persistence** uses a versioned JSON file in the per-user app data directory. A single Rust writer serializes mutations and uses same-directory atomic replacement. Store an ordered task list with IDs, titles, completion flags, and creation timestamps, plus the tray preferences. Surface write failures and retain the last valid data.
- **Fullscreen detection** uses foreground-window and location-change events. Compare the foreground window with the full bounds of the notch's monitor, excluding the shell and the notch's own window. Reevaluate on display changes. Game, video, and exclusive fullscreen behavior require local verification.

Implementation references for [Win32 placement](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowpos), [window regions](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowrgn), and [window event hooks](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwineventhook).

## Development environment

| Check | Result |
| --- | --- |
| Windows | x64 host, Windows NT build 26300 |
| Workspace | Started empty, with no Git repository or package manifests |
| Node and npm | Node 22.14.0, npm 10.9.2 |
| WebView2 | Runtime directories found under Microsoft EdgeWebView. Confirm runtime initialization in the native prototype. |
| Rust and Cargo | Installed rustup with the stable x64 MSVC toolchain. Rust and Cargo both report 1.100.1. |
| MSVC and Windows SDK | Set up Visual Studio 2022 Build Tools with the C++ workload and Windows SDK 10.0.26100.0. |

The native build needs a verified Rust MSVC toolchain and the Visual Studio **Desktop development with C++** workload with a Windows SDK. [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/)

## Milestones and acceptance checks

| Phase | Deliverable | Verification |
| --- | --- | --- |
| 1. Design and environment | Design reference, screenshots, original SVGs, and this plan | Check all five exports against the requested node dimensions. Parse the SVGs and inspect their dimensions and silhouettes. Record the available build prerequisites. |
| 2. Native prototype | A tray-resident window that switches between the two notch outlines | Verify topmost behavior, zero top offset, centering, transparency, taskbar absence, and non-activating transitions. Test underlying clicks at transparent corners at 100%, 125%, 150%, and mixed DPI. Move across monitors, change resolution, and disconnect and reconnect a display. |
| 3. Visual implementation | All five states with the original SVG assets and locally bundled Inter | Compare captures with the saved references at 100% scaling, then check alignment and rendering at higher DPI. Verify long-title truncation and assets at their intrinsic sizes. |
| 4. Tasks and persistence | Create, toggle, delete, and edit tasks with immediate counters and offline storage | Exercise Enter and return-button submission, trimmed and empty input, edit commit and cancel, deletion, ordering, failed writes, restart, and offline launch. |
| 5. Motion and input | Hover delays, interruptible expansion and height animations, and the scrolling list | Repeatedly reverse animations and add or delete tasks during transitions. Verify the top-center anchor, editing focus, reduced-motion preference, and fixed header and input around the scrolling area. |
| 6. Windows integration | Tray monitor selection, startup toggle, configurable global shortcut, and fullscreen handling | Check persistence, shortcut conflicts and replacement, Windows sign-in startup, and fullscreen video and games on both the selected and another display. |
| 7. Packaging and performance | Per-user x64 NSIS installer executable | Install, run offline, and uninstall on Windows. Measure startup time, idle CPU, and memory, including the app's WebView2 processes. Record tested configurations and any limitations. |

## Proposed defaults

- Start on the primary display. Expand after about 120 ms on hover and collapse after about 150 ms outside the silhouette. Suspend hover collapse while the input or editor has focus. A shortcut-triggered expansion stays open for keyboard use until explicitly closed, dismissed, or unfocused.
- Use `Ctrl+Alt+Space` as the initial shortcut. Provide tray controls for setting it, selecting a monitor, enabling Windows startup, and quitting. Report an unavailable shortcut and keep the previous binding if a replacement fails.
- Append new tasks to the end. Keep completed tasks in place. Plan for 123 logical pixels with one task and 27 pixels per additional row until the approximately 400-pixel height cap. Keep the divider, header, and input fixed while the task list scrolls.
- Use a per-user NSIS installer and the installed Evergreen WebView2 runtime for the target machine. The installed app runs offline with its local assets and data. Tauri also supports bundling an offline WebView2 installer if installation on a machine without the runtime needs to work offline. [Tauri Windows installer options](https://v2.tauri.app/distribute/windows-installer/)

## Phase 2 prototype

From the workspace root, run `npm ci` to restore frontend dependencies and `npm run tauri build -- --debug --no-bundle` for a standalone debug executable at `src-tauri/target/debug/todo-notch.exe`.

The prototype uses the collapsed and expanded Figma paths for both rendering and the native window region. Its two example rows and input let the prototype exercise hover, hit testing, and keyboard focus. The tray offers **Move to next display** and **Quit To-Do Notch**.

The TypeScript/Vite and native Windows builds passed. Live checks at 96 DPI (100% scaling) confirmed both window sizes, zero top offset, centering, topmost placement, a frameless client area, and tray-only window styles. A click on a transparent corner reached a separate window underneath. Showing and expanding the notch preserved the foreground window. The input took focus on click and held the notch open when the pointer left.

The connected display was the only one exposed to testing. Other scale factors, moving between displays, resolution changes, and hot-plug behavior remain unverified.

## Phases 3 and 4

The five states use the saved Figma geometry and icons, plus a locally bundled Inter variable font. The list grows by 27 logical pixels per row until the notch reaches 400 pixels. Additional rows scroll between the stationary header and add field.

Tasks are stored in `%LOCALAPPDATA%\com.todonotch.desktop\tasks.json` with IDs, titles, completion flags, timestamps, and list order. A separate lock file serializes writes across app instances. The app flushes a temporary file in the same directory before replacing the saved file. A failed mutation retains the prior data and reports an error in the notch.

Comparisons at 100% scaling covered all five Figma states. WebView2 rendered the bundled Inter slightly heavier than the Figma captures at the specified weights. The geometry and font settings follow [DESIGN.md](DESIGN.md).

## Phase 5 motion and focus

The notch uses a spring to morph its Figma outline and change height as rows are added or removed. Expanded content fades with the transition. The visible shape and the Windows click region share a path and stay centered at the top of the monitor. The WebView viewport is sized for the transition so intermediate frames only update the outline. Windows reduced motion skips the spring.

Pointer leave keeps an active text field open. Clicking another window clears focus and closes the notch. Live Windows testing at 100% scaling covered an outside click reaching the window underneath, reopening after dismissal, reversal during a close, and click-through outside the animated outline.

## Phases 6 and 7

The tray offers **Start with Windows**, **Display** selection, and **Global shortcut** choices of Ctrl+Alt+Space, Ctrl+Shift+Space, Ctrl+Alt+F9, or Off. Ctrl+Alt+Space is the initial shortcut. Windows startup is opt-in. The app saves the display and shortcut preferences per user and falls back to the primary display when the saved display is unavailable.

Fullscreen detection reacts to Windows foreground and position events. It hides the notch when the foreground window covers the selected monitor and restores it when that condition ends.

Build the per-user x64 NSIS release with `npm run tauri build -- --bundles nsis`. The resulting installer is `src-tauri/target/release/bundle/nsis/To-Do Notch_0.1.0_x64-setup.exe`.

The installed release passed global shortcut, single-instance, and borderless fullscreen hide and restore checks on a 1920 × 1080 display at 100% scaling. Installation, uninstall with startup-entry cleanup, and reinstall passed. Seven Rust tests covered task persistence, startup registration, fullscreen bounds, and anchor calculations at 100%, 125%, and 150% scaling, including negative monitor coordinates.

The installed notch appeared in about 1.04 seconds. After warmup, the app and its WebView2 processes used 0.031 CPU seconds over eight seconds. The sum of their working sets was 365.3 MiB, including shared pages. Physical mixed-DPI and multi-monitor checks, an actual Windows sign-in, and exclusive fullscreen games were unavailable or untested here.
