# To-Do Notch

A small Windows desktop notch for tasks, music, local time and weather.
Hover to expand it and use the arrows to move between screens.

## Download

Download **To-Do-Notch.exe** from the [latest release](https://github.com/abardhan101/to-do-notch/releases/latest).
Quit an older running copy from its tray menu before opening a new version.
The portable executable requires the Microsoft Edge WebView2 runtime.

## Features

- Local tasks with add, edit, complete and delete controls.
- Windows media playback controls and system volume.
- Local date, time and calendar strip.
- Current weather and six-day forecasts, with static filled Meteocons icons.
- Windows device location or a manually selected city; saved weather for offline use.
- Monitor selection, keyboard shortcut and optional Windows startup from the tray.

Weather uses Open-Meteo's free noncommercial API without an API key.
Coordinates and city searches are sent to Open-Meteo when using weather.
Weather refreshes every 15 minutes while its screen or local time is selected.
Click the condition to refresh and the city to change location.

## Development

Install Node.js, a Rust MSVC toolchain, Visual Studio C++ Build Tools with a
Windows SDK, and WebView2. Then run:

```powershell
npm ci
npm run tauri dev
```

Build a standalone executable with embedded frontend assets:

```powershell
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol
```

The executable is `src-tauri/target/release/todo-notch.exe`.
The local final copy is kept in `release/To-Do-Notch.exe`; generated binaries
are distributed through GitHub Releases instead of source control.

## Publishing

Push a version tag such as `v0.2.0` to run the Windows release workflow.
It builds the tagged source, creates a draft release, uploads the portable
executable and its SHA-256 checksum, then publishes it as the latest release.

## Credits

- [Open-Meteo](https://open-meteo.com/) weather and geocoding.
- [Meteocons](https://meteocons.com/) by Bas Milius, MIT license.
- Inter typeface, SIL Open Font License.

Bundled license notices are in `public/licenses/`.
