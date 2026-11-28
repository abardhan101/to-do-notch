# To-Do Notch design reference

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
