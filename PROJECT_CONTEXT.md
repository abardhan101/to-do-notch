# To-Do Notch project context

Snapshot from November 27, 2026. The workspace is a Windows checkout of [To-Do Notch](https://github.com/abardhan101/to-do-notch). This handoff is derived from the checked-in code, local Git data, and the earlier implementation notes in [PLAN.md](PLAN.md). Use [DESIGN.md](DESIGN.md) and the local Figma exports for visual reference.

## Product and current status

To-Do Notch is a Windows 0.1.0 tray utility that puts a small black task counter at the top center of a chosen display. Hover expands it into a task list. Users can add, complete, rename, and delete tasks, select a display, opt into Windows startup, and choose a global shortcut. The app is offline and local to the current Windows user. The source has no server, account, sync, or network-backed tasks.

The checkout contains the implementation for all seven milestones in the plan, including the NSIS configuration. The main outstanding work is Windows compatibility verification and rebuilding on the reinstalled machine. The local installer and executables are surviving build outputs. Whether this build has been published as a GitHub Release is unverified.

## Git and workspace baseline

- Local branch main and the cached origin/main both point to c5fc03d6b35565795eb14a164400e3c91aecb7b2, the root commit titled “Initial To-Do Notch Windows release.”
- The HEAD reflog records an earlier root commit, 2367cad0fb28b036ee3b34a6d0120d67d8cbb2bf, followed by an amend. Both commit objects point to the same tree, 8f68fe7920c285d101604c04ee57def6e8d27c17. The amend changed commit metadata. A local Codex checkpoint ref points directly to that tree.
- All 36 tracked files matched HEAD and the Git index before this handoff was created. No other local branches, tags, stash refs, or untracked source files were found. Git was unavailable on PATH, so the review read the local refs, reflog, loose objects, and index directly. The GitHub page and API were unavailable to this review, so current remote refs, issues, PRs, and releases remain unverified.
- Ignored directories include node_modules, dist, src-tauri/target, and src-tauri/gen/schemas. The workspace retains dependencies, frontend output, standalone debug and release executables, and the release installer. Rebuild before using any surviving artifact as evidence for the current environment. The snapshot has no tracked CI configuration or frontend test harness.

## Code map

| File or directory | Responsibility |
| --- | --- |
| index.html, package.json, tsconfig.json | Vite entry point and scripts, React 19, TypeScript 5.9, Vite 7, Motion, Fontsource Inter, and Tauri JS and CLI dependencies. Exact dependency resolutions are in package-lock.json. |
| src/main.tsx | React task UI, startup loading, pointer and focus handling, add and edit forms, ordered mutation queue, Tauri commands and event listeners. |
| src/notch-motion.ts | Figma path extraction, interpolation and spring, reduced motion, and coalesced window placement commands. |
| src/style.css | Transparent layout, typography, task rows, fixed header and add field, scrollable list, focus styles, and task title ellipsis. |
| src-tauri/src/main.rs, build.rs | Windows entry point and Tauri build script. The non-Windows entry point prints a platform requirement. |
| src-tauri/src/notch.rs | Tauri setup, native window placement and regions, monitor resolution, window subclass, fullscreen visibility, and native-to-web events. |
| src-tauri/src/desktop.rs | Tray menu, Registry preferences, startup registration, global shortcuts, fullscreen hooks, and per-session single-instance mutex. |
| src-tauri/src/tasks.rs | Task schema, validation, locked disk writes, command handlers, and persistence tests. |
| src-tauri/Cargo.toml, Cargo.lock | Rust dependency manifests for Tauri 2, Win32 bindings, winreg, Kurbo, Serde, tempfile, and UUID. |
| src-tauri/tauri.conf.json, capabilities/default.json | Single notch window, CSP, local WebView capability, frontend build wiring, and NSIS packaging. |
| design-reference/, public/licenses/, src-tauri/icons/ | Five original design screenshots, source SVGs used by the UI, the Inter license, and the native icon. |

## UI and motion

- The hidden WebView loads saved tasks, fonts, and SVGs before publishing its first geometry frame. The visible app starts collapsed at 170 × 30 logical pixels. At full expansion it is 360 pixels wide and min(400, 96 + 27 × max(1, task count)) pixels high. Empty and one-task states share 123 pixels. Two rows use 150 and three use 177. The list scrolls within the capped panel.
- The five design states are collapsed, expanded, task creation, task added, and empty. Task creation shares the expanded outline. The original SVGs supply exact settled silhouettes at reference dimensions. CSS supplies the black surface presentation, Inter typography, muted empty counter, green populated counter, completed-title strikethrough, and 16-pixel controls. The SVGs give the accurate outline for transparent corners. Screenshot corner pixels include the design backdrop.
- A Motion spring interpolates width, height, shoulders, and lower corners, restarting from the last drawn frame after interruption. The WebView viewport reserves room for the transition so intermediate frames primarily update the window region. At rest it shrinks to the settled frame. The frontend keeps one native call in flight, replaces pending geometry with the latest frame, and skips identical placements. Reduced motion jumps to the destination.
- Hover opens after about 120 ms from rest and resumes immediately during a transition. Pointer leave schedules collapse after 150 ms. A focused text field holds the panel open. Native focus loss and browser blur dismiss it. The hotkey toggles state through the same React flow. Testing actual keyboard focus after a hotkey is worthwhile because the handler toggles state without explicitly focusing the add field.
- Enter or the return button submits the add field. The app trims titles and ignores blank submissions. A double-click or keyboard activation on a title opens an inline editor, Enter or blur commits it, and Escape cancels it. Completion and deletion have their own controls. Error text appears in the input placeholder, counter tooltip, and accessible status. The panel is inert while closing or before it is sufficiently visible.

## Frontend and native contracts

| Interface | Payload and effect |
| --- | --- |
| load_tasks | Returns the persisted ordered task array, or an empty array for a missing file. |
| change_task | Takes an action tagged add, rename, toggle, or delete and returns the full saved array. The UI serializes operations and renders the returned snapshot. Rust moves disk work to a blocking worker. |
| set_notch | Takes width, height, SVG path, viewportWidth, and viewportHeight. Rust validates the dimensions and path, applies the placement, and stores the latest accepted geometry. |
| notch-toggle | Native event emitted for the registered hotkey while the window is visible. |
| notch-error | Native tray error event carrying a string. The UI expands and surfaces the message. |

Rust parses the shared SVG contour with Kurbo, flattens it into a polygon, and scales it using the target monitor's DPI. SetWindowRgn clips both the visible top-level window and its clickable area, including WebView2. SetWindowPos places the viewport top center against the full physical monitor rectangle, including monitors with negative coordinates. The visible outline is centered inside the potentially wider viewport. The window uses topmost, no-activate placement and tool-window styling, while deliberate clicks can focus inputs. DPI and display messages queue a reapply and tray menu refresh.

Foreground and location-change Win32 hooks hide the notch when the foreground window covers the selected monitor. The comparison uses DWM extended frame bounds with a GetWindowRect fallback and a two-physical-pixel edge tolerance. It excludes the notch, minimized windows, the shell, and taskbars. The saved geometry is applied when the app becomes eligible to show again. There is no polling loop.

## Data and desktop settings

- Tasks live in %LOCALAPPDATA%com.todonotch.desktop	asks.json. The JSON object contains version 1 and a tasks array. Each task has id (UUID v4 string), title, completed, and createdAt (Unix milliseconds). New tasks append. Rename and toggle preserve identity, timestamp, and position.
- A sibling tasks.lock file serializes independent writers. Under the lock the mutation reloads the latest file, validates the action, writes a temporary file in the same directory, flushes it, and replaces the original. On failure the frontend keeps its last successful snapshot. Invalid JSON and unsupported versions are surfaced and preserved.
- Display and shortcut preferences live under HKCUSoftwareTo-Do Notch. Display stores the Tauri monitor name. With no saved choice, or while that name is unavailable, placement uses the primary monitor. The saved name is retained for reconnect.
- Shortcut is a DWORD index. 0 is Ctrl+Alt+Space (default), 1 is Ctrl+Shift+Space, 2 is Ctrl+Alt+F9, and 3 is Off. Changing the shortcut registers the replacement before releasing the old one. Registry write failure rolls back the new registration. The tray offers these presets.
- “Start with Windows” is opt-in and writes the quoted executable path under HKCUSoftwareMicrosoftWindowsCurrentVersionRun, value To-Do Notch. The option reflects presence of that value. Launching from a different build location can matter because startup records the path of the currently running executable.
- A named Localcom.todonotch.desktop.instance mutex keeps a second app process from creating another notch in the same session. Quit from the tray before switching between development and installed builds. The separate task-file lock also protects against independent writers.

## Build and run on Windows

The project expects Node/npm, a Windows x64 Rust MSVC toolchain, Visual Studio C++ Build Tools and a Windows SDK, and WebView2. PLAN.md records Node 22.14.0, npm 10.9.2, Rust/Cargo 1.100.1, and Windows SDK 10.0.26100.0 on the earlier machine setup. Those are historical observations. Rust uses std file locking in tasks.rs, so choose a toolchain that supports it.

In the post-reinstall audit, Git, Node/npm, and Cargo were unavailable on PATH, and a WebView2 runtime directory was present. The audit was static. No builds, tests, installation, or live Windows checks were rerun. Check the current setup before relying on the earlier results. [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/)

Run from the workspace root after restoring the toolchain:

| Command | Outcome |
| --- | --- |
| npm ci | Restore frontend dependencies from the lockfile. |
| npm run tauri dev | Launch the native app and Vite on 127.0.0.1:1420. A standalone browser preview lacks the Tauri IPC and Windows shell integration. |
| npm run build | Run TypeScript checking and build the frontend into dist. |
| cargo test --manifest-path src-tauri/Cargo.toml | Run the seven existing Windows Rust tests. Build the frontend first if dist is missing. |
| npm run tauri build -- --debug --no-bundle | Build src-tauri/target/debug/todo-notch.exe. |
| npm run tauri build -- --bundles nsis | Build the per-user installer at src-tauri/target/release/bundle/nsis/To-Do Notch_0.1.0_x64-setup.exe. |

The release bundles web assets locally and uses the Evergreen WebView2 runtime. Offline installation on a machine without WebView2 is a separate packaging scenario. Preserve the app identifier and data path for compatibility with existing task files.

## Verification history and open checks

PLAN.md records passed historical TypeScript/Vite and Windows builds, comparisons of all five designs at 100% DPI, and 100% DPI checks of window bounds, topmost behavior, non-activating transitions, transparent-corner click-through, input focus, hover dismissal, and close reversal. Inter appeared slightly heavier in WebView2 than in Figma. The installed release passed shortcut, single-instance, borderless fullscreen hide/restore, installation, uninstall with startup-entry cleanup, and reinstall on a single 1920 × 1080 display. Historical measurements were about 1.04 seconds to appear, 0.031 CPU seconds over eight warm idle seconds, and 365.3 MiB summed working sets including shared WebView2 pages.

The seven Rust tests cover ordered task round-trip, damaged-file preservation, inaccessible destination handling, concurrent additions, quoted startup Registry path, fullscreen bounds, and top-center placement math at 100%, 125%, and 150%, including negative monitor coordinates. The geometry test verifies calculations. Native WebView hit testing, focus, and clipping still need real displays.

- Re-establish a clean build and rerun all seven tests. Smoke-test the rebuilt Windows app with disposable task data and verify add/edit/delete, restart, offline use, error handling, long titles, and overflow.
- Test click-through against a separate process at 125%, 150%, and mixed DPI. Check monitor switching, negative coordinates, resolution changes, hot-plug, primary fallback, and reconnect on hardware. Windows sign-in launch and exclusive fullscreen games remain unverified. Test fullscreen on both the selected and another display.
- Exercise reduced motion, fast reversals and row mutations mid-transition, keyboard access after hotkey expansion, and shortcut conflict behavior. Source inspection found that startup shortcut registration errors are currently ignored by setup, while tray changes emit an error. This is a review finding without a reproduced failure.
- PLAN.md mixes early proposals with completed phase notes. Use the code for current behavior. Tray preferences are in the Registry, the display menu selects primary or a named display, and shortcut choices are fixed presets. The prototype's “Move to next display” entry is historical.

For future work, start with the relevant component in the code map and keep visual geometry and native hit testing in sync. Use DESIGN.md for pixel-level layout and PLAN.md for historical acceptance criteria. No staged implementation or separately identified next feature was recovered.
