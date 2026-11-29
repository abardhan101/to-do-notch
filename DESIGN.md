# To-Do Notch design reference

## Shared location and weather

Weather is the fourth screen: Tasks → Music → Time & Date → Weather. Opening either location-aware screen for the first time requests Windows device location on the native UI thread. There is no hardcoded city and no IP-based location lookup. If Windows denies permission or cannot obtain a position, the user can search for and explicitly select a city. The city label in Time & Date and Weather opens the same location picker. A detected position without a Windows civic city is labelled “Current location”; a timezone name is never presented as a detected city.

Coordinates are used with the Open-Meteo forecast API (`api.open-meteo.com`); manual city searches use its geocoding API (`geocoding-api.open-meteo.com`). Native requests use Windows WinHTTP with normal HTTPS certificate validation, fixed provider hosts, timeouts, response-size limits, and no API key. The forecast supplies the location's IANA timezone, current Celsius conditions, feels-like temperature, humidity, wind, and a three-day high/low forecast. Time, date, and week tiles all use this shared timezone even if the PC is configured for Los Angeles or another zone.

The selected location, mode, timezone, last weather response, and fetch time persist in local WebView storage. Saved device mode is re-detected on the first location-aware screen opening after an app restart. A manual selection is retained until changed. Weather refreshes every 15 minutes while a location-aware screen is expanded, and stale data refreshes on reopening. Failed updates retain cached conditions with an explicit saved-weather label. With no cache, no fabricated weather is displayed. The city picker grows the notch to 320 px; ordinary weather and clock screens remain 180 px.

Verification: frontend TypeScript/Vite and native builds passed. Browser fixtures tested an India location with the PC timezone set to Los Angeles, cross-midnight calendar dates, changing to Berlin, saved selection, denied Windows permission, empty city searches, offline cached weather, and four-screen navigation alongside music/volume checks. Live Windows location permission/position acquisition and external weather requests need a normal Windows app launch because managed execution restricts those services. Latest executable: `To-Do-Notch-Weather.exe` in the project root.

## Time & Date

Implemented from the supplied collapsed and expanded screenshots without additional Figma calls. This is the third screen; left and right arrows wrap through all screens in opposite directions.

Collapsed bounds stay 170 × 30, with local `hh:mm AM/PM` at x=20 and `dd MMM` right-aligned at x=150. Expanded bounds are 360 × 180. The clock row begins at (20,44), 320 × 31; the date row follows at y=85. Time and weekday/date use 26 px Inter 600, with a 16 px AM/PM suffix. The selected location and month/year are right-aligned in 14 px Inter 300 italic. Until a location timezone is available, the clock uses device time and offers “Set location” rather than claiming a city.

The display-only week strip starts at (20,126), spans 320 px, and contains seven evenly spaced 34 × 34 tiles with 8 px radii. Sunday is #FF3B3B, Saturday is #227BD2, and weekdays are #333333. The user's “next week, Sunday to Saturday” instruction is implemented as the upcoming Sunday through Saturday, including today when today is Sunday. Week dates use local calendar construction across month/year and DST boundaries. There are no date selection controls.

The clock reads local system time at minute boundaries and resynchronizes after focus, visibility changes, and wake/page-show events. Verification covered screenshot layout positions, 12-hour formatting, leap day and year boundaries, minute and midnight rollover, the upcoming-week rollover, both clock sizes, navigation in both directions, and existing music/volume interactions. TypeScript/Vite and the native bundled Windows build passed. Latest executable: `To-Do-Notch-Time-Date.exe` in the project root.

## Music and screen navigation

Music source: Figma section `24:397`, collapsed frame `24:18` and expanded frame `24:47`. Local captures are `design-reference/screenshots/music-collapsed.png` and `music-expanded.png`. Original exported vectors are under `design-reference/assets/music/`. Album art and track text are supplied by the active Windows media session.

The expanded music notch is 360 × 180 logical pixels. Its header has 14 px navigation chevrons at x=10 and x=336, with the Music label at x=34. Both arrows cycle between Tasks and Music; the task completion counter stays beside the right arrow on Tasks. Collapsed task appearance is unchanged. Collapsed Music uses a 16 px album image at (20,7), a truncated title, and the original 16 px audio indicator.

Expanded music positions: 60 × 60 album art at (20,44), 12 px corner radius; track text starts at x=88, with 13 px Inter 600 title and Inter 300 italic artist separated by 2 px. The original 18 px audio indicator sits at (322,65). Timeline row is (20,122), 320 × 13, using 11 px Inter 500 timestamps and a 4 px track with the design's #AF0640 → #E0B508 progress gradient. Transport row is (20,145), 320 × 18, with 22 px gaps and original previous/pause/next vectors.

Playback controls reflect the source app's supported operations. The seek control supports dragging and keyboard input and commits on release. Missing artwork uses a neutral placeholder; no active session shows a short empty state. Playing, paused, and live/unknown-duration media are handled without fabricated track information. The last selected screen remains selected when the notch collapses.

The audio-wave icon is a volume button in both music states. Clicking it opens an in-notch slider for the default Windows playback device, with a percentage and mute/unmute action. Dragging and keyboard changes apply immediately; writes are serialized and coalesced. While open, the slider reads external changes once per second. It closes on Escape, an outside click, collapse, or a screen change. Clicking the collapsed icon expands the notch before showing the slider. Volume remains available without an active media session.

Verification on November 29, 2026: TypeScript/Vite production build and native Rust check/build passed. Browser interaction checks covered layout coordinates, play/pause, next, keyboard seeking, unsupported controls, both music sizes, the empty state, and returning to Tasks. Six Rust tests passed in the managed execution environment. Its sandbox denied access to the Windows media broker and startup Registry test key, so those two integration checks require a normal Windows PowerShell session. The native executable at `src-tauri/target/debug/todo-notch.exe` bundles the frontend using `tauri/custom-protocol`.

Source is the **To-Do Notch** section `11:212` in Figma. The five notch frames below are the application reference. Desktop frames, wallpaper, and icons are presentation context. Measurements are in Figma pixels and map to logical pixels in the app. [Figma section](https://www.figma.com/design/UMzZlO29nNQTP5gz2FwxMp/Untitled?node-id=11-212)

## States

| State | Figma node | Bounds | Reference content | Screenshot |
| --- | --- | --- | --- | --- |
| Collapsed | `11:46` | 170 × 30 | `Tasks`, `1/2` | [Collapsed](design-reference/screenshots/collapsed.png) |
| Expanded | `11:52` | 360 × 150 | `1/2`, completed “Design portfolio”, open “Delete this list”, idle input | [Expanded](design-reference/screenshots/expanded.png) |
| Task creation | `11:107` | 360 × 150 | Same two rows, “Create a task now” in the input, active return icon | [Task creation](design-reference/screenshots/task-creation.png) |
| Task added | `11:134` | 360 × 177 | `1/3`, third open row “Create a task now”, idle input | [Task added](design-reference/screenshots/task-added.png) |
| Empty | `11:174` | 360 × 123 | Muted `0/0`, centered “Nothing to do...”, idle input | [Empty](design-reference/screenshots/empty.png) |

## Silhouette

The shape is a solid black (`#000000`) custom vector with a flat edge at y = 0. The outer bounds are anchored at the top center of the full monitor. The original SVG paths are the source for the exact contour.

| State | Shape layer | Geometry | Original SVG |
| --- | --- | --- | --- |
| Collapsed | `11:43` | Top spans x = 0–170. Inward shoulders settle at x ≈ 9.684 and 160.316, with the curves ending at y ≈ 14.746. The circular lower corners start at y = 18 and have a 12 px radius. | [notch-collapsed.svg](design-reference/assets/notch-collapsed.svg) |
| Expanded and task creation | `11:53`, `11:108` | Top spans x = 0–360. The sides inset ≈ 0.506 px by y = 25. The smoothed lower corners start at y = 124.4 with a 25.6 px vertical span. | [notch-expanded.svg](design-reference/assets/notch-expanded.svg) |
| Task added | `11:135` | Same expanded edge profile. The sides reach the inset at y = 29.5 and the lower corners start at y = 151.4. | [notch-task-added.svg](design-reference/assets/notch-task-added.svg) |
| Empty | `11:175` | Same expanded edge profile. The sides reach the inset at y = 20.5 and the lower corners start at y = 97.4. | [notch-empty.svg](design-reference/assets/notch-empty.svg) |

At an arbitrary expanded height, the exported shapes imply reaching the 0.506 px inset at one-sixth of the height and preserving the 25.6 px lower-corner profile. Use the saved paths to verify the endpoints of any interpolation. Figma's PNG screenshots have opaque corner pixels from the reference backdrop. Use the SVGs to evaluate the outline and transparent areas. Use the screenshots to compare the layout and appearance inside the notch.

## Layout

Coordinates start at the top left of each notch frame.

| Element | Position and dimensions |
| --- | --- |
| Collapsed header | x = 20, y = 7, 130 × 16. Label left and counter right. |
| Expanded header | x = 10, y = 7, 340 × 17. Label left and counter right. |
| Divider | From x = 10 to 350 at y = 34. Round stroke caps extend 0.5 px past those endpoints. |
| Task rows | x = 10, y = 44 + 27 × row index (zero-based), 340 × 17. Leave 10 px between rows. Center the 16 px controls vertically. The completion control starts at x = 10, the title at x = 36, and the delete control at x = 334. |
| Add-task input | x = 10, 340 × 32, 8 px radius, white at 6% opacity. Top y = 108 for two rows, 135 for three, and 81 for empty. Bottom inset is 10 px. Padding is 10 px horizontally and 8 px vertically. The text starts at x = 20 and the return icon at x = 324. |
| Empty message | Horizontally centered at y = 49, 17 px high. |

## Typography and colors

Use upright Inter with the variable weight values below. Figma uses automatic line height for the header, tasks, and empty state. The reference text boxes measure 16 px high at 13 px and 17 px high at 14 px. Input text has an explicit 16 px line height.

| Text | Size | Weight | Tracking | Fill |
| --- | --- | --- | --- | --- |
| Collapsed Tasks | 13 px | 450 | −2% (−0.26 px) | White at 80% |
| Expanded Tasks | 14 px | 450 | −2% (−0.28 px) | White at 80% |
| Counter | 13 px collapsed, 14 px expanded | 500 | 0 | `#5CCE3F` in the populated references. Empty reference is white at 50%. |
| Open task | 14 px | 500 | 0 | White at 80% |
| Completed task | 14 px | 500 | 0 | White at 50%, strikethrough |
| Input placeholder | 14 px | 450 | 0 | White at 50% |
| Input text | 14 px | 450 | 0 | Solid white |
| Empty message | 14 px | 500 | 0 | White at 50% |

## Control assets

| Asset | Intrinsic bounds | Details |
| --- | --- | --- |
| [task-completed.svg](design-reference/assets/task-completed.svg) | 16 × 16 | Green `#5CCE3F` circle with a black 2.5 px check stroke |
| [task-open.svg](design-reference/assets/task-open.svg) | 16 × 16 | 7.25 px radius circle, 1.5 px white stroke at 60% |
| [delete.svg](design-reference/assets/delete.svg) | 16 × 16 | `#6D6D6D`, 1.2 px rounded stroke |
| [return-idle.svg](design-reference/assets/return-idle.svg) | 16 × 16 | `#878787`, 1.6 px rounded stroke |
| [return-active.svg](design-reference/assets/return-active.svg) | 16 × 16 | White, 1.6 px rounded stroke |
| [divider.svg](design-reference/assets/divider.svg) | 341 × 1 | `#141414`, 1 px rounded stroke over a 340 px centerline |

## V1 behavior derived from the brief

- A single row uses a 123 px expanded height, consistent with the 27 px step between the two- and three-row designs. The empty state has its own 123 px layout. Cap the expanded height at about 400 logical pixels and scroll only the list.
- Apply the empty counter treatment to the collapsed `0/0` state. The Figma section shows that treatment in the expanded empty state. The populated states show a green counter.
- Use a single-line ellipsis for long displayed task titles. An inline editor exposes the full title, and its input can scroll horizontally.
- Derive native hit testing from the same shape used for rendering. This includes the shoulders and lower corners. Verify the resulting physical-pixel bounds at multiple Windows DPI settings.

## Weather (November 29, 2026)

Figma section `33:693`, collapsed frame `30:490`, expanded frame `30:547`.
The expanded weather notch is 360 x 224. Below the shared header/divider,
current conditions and six forecast rows occupy 165 x 170 cards at (10,44)
and (185,44), with 10 px padding and 10 px corners. Current card: #152F56;
forecast card: #191919. Temperature: Inter 48/58, weight 500. Forecast: 15/18.
The exact exported silhouette is in design-reference/assets/weather/notch-expanded.svg.

Weather icons are unmodified static fill SVGs from @meteocons/svg-static 0.1.0
(MIT, Bas Milius), bundled under design-reference/assets/weather/icons;
license: public/licenses/meteocons.txt. WMO weather codes select the icon;
current conditions use the API's is_day flag and forecast rows use day icons.

Open-Meteo supplies current Celsius conditions and six daily forecasts using
location coordinates, automatic timezone, and its default Best Match models.
No API key. Refreshes every 15 minutes while weather/time is selected, including
collapsed weather, and when connectivity returns. Click the condition to refresh;
click the city to change location. Saved conditions remain available if updates
fail; an asterisk and tooltip identify failed or stale updates. Open-Meteo and
Meteocons attribution is included in tooltips and the location picker.
Free Open-Meteo usage is for personal/noncommercial use.

Validation: frontend typecheck and Vite build, Windows Cargo build, icon-code
coverage and static asset checks, and visual review of both reference layouts.
Existing Rust suite: 6 passed; startup registry and Windows media integration
tests fail with access denied in the restricted execution session. Live Windows
location permissions, device weather fetches and monitor/DPI behavior need a
normal desktop run.
