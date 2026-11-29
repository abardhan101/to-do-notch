import { invoke } from "@tauri-apps/api/core";
import { animate } from "motion";
import { useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import collapsedShape from "../design-reference/assets/notch-collapsed.svg";
import emptyShape from "../design-reference/assets/notch-empty.svg";
import expandedShape from "../design-reference/assets/notch-expanded.svg";
import addedShape from "../design-reference/assets/notch-task-added.svg";
import musicShape from "../design-reference/assets/music/notch-expanded.svg";
import musicSvg from "../design-reference/assets/music/notch-expanded.svg?raw";
import weatherShape from "../design-reference/assets/weather/notch-expanded.svg";
import weatherSvg from "../design-reference/assets/weather/notch-expanded.svg?raw";
import collapsedSvg from "../design-reference/assets/notch-collapsed.svg?raw";
import emptySvg from "../design-reference/assets/notch-empty.svg?raw";
import expandedSvg from "../design-reference/assets/notch-expanded.svg?raw";
import addedSvg from "../design-reference/assets/notch-task-added.svg?raw";

type Point = readonly [number, number];
type Curve = readonly [Point, Point, Point];
type Segment = Curve | readonly [Point];

const collapsedHeight = 30;
const mix = (from: number, to: number, progress: number) => from + (to - from) * progress;
const clamp = (value: number) => Math.min(1, Math.max(0, value));
const mixPoint = (from: Point, to: Point, progress: number): Point =>
  [mix(from[0], to[0], progress), mix(from[1], to[1], progress)];

function split(start: Point, [a, b, end]: Curve, progress: number): [Curve, Curve] {
  const first = mixPoint(start, a, progress);
  const second = mixPoint(a, b, progress);
  const third = mixPoint(b, end, progress);
  const left = mixPoint(first, second, progress);
  const right = mixPoint(second, third, progress);
  const middle = mixPoint(left, right, progress);
  return [[first, left, middle], [right, third, end]];
}

// Figma's collapsed SVG has three shoulder curves and a circular lower corner.
const collapsedShoulder: Segment[] = [
  [[1.0242, 0.528834]],
  [[4.17007, 2.15317], [5.74301, 2.96534], [6.89104, 4.15901]],
  [[7.90638, 5.21471], [8.67742, 6.48058], [9.14963, 7.86711]],
  [[9.68354, 9.43482], [9.68354, 11.2051], [9.68354, 14.7455]],
];
const [firstCorner, lastCorners] = split([9.68354, 18], [
  [9.68354, 24.6274], [15.0561, 30], [21.6836, 30],
], 1 / 3);
const collapsedCorner = [firstCorner, ...split(firstCorner[2], lastCorners, 1 / 2)];

// Lower corner coordinates are expressed relative to the bottom edge.
const expandedCorner: Curve[] = [
  [[0.50633, -16.639], [0.50633, -12.159], [2.25023, -8.736]],
  [[3.7842, -5.726], [6.23189, -3.278], [9.24248, -1.744]],
  [[12.6651, 0], [17.1455, 0], [26.1063, 0]],
];

function pathFrom(svg: string) {
  const path = svg.match(/<path\b[^>]*\sd="([^"]+)"/)?.[1];
  if (!path) throw new Error("Missing Figma notch path");
  return path;
}

const savedShapes = new Map([
  [30, { asset: collapsedShape, path: pathFrom(collapsedSvg) }],
  [123, { asset: emptyShape, path: pathFrom(emptySvg) }],
  [150, { asset: expandedShape, path: pathFrom(expandedSvg) }],
  [177, { asset: addedShape, path: pathFrom(addedSvg) }],
  [180, { asset: musicShape, path: pathFrom(musicSvg) }],
  [224, { asset: weatherShape, path: pathFrom(weatherSvg) }],
]);

export const shapeAssets = [...savedShapes.values()].map(({ asset }) => asset);

function makeFrame(progress: number, height: number) {
  const width = Math.round(mix(170, 360, progress));
  const knownShape = ((progress === 0 && height === 30) || progress === 1)
    ? savedShapes.get(height)
    : undefined;
  if (knownShape) return { width, height, progress, ...knownShape };
  const shoulder = collapsedShoulder.map((segment) => segment.map(([x, y]) => {
    const fraction = y / 14.7455;
    return mixPoint([x, y], [0.50633 * fraction, height / 6 * fraction], progress);
  }));
  const straight: Point[] = [[mix(9.68354, 0.50633, progress), height - mix(12, 25.6, progress)]];
  const corner = collapsedCorner.map((segment, index) => segment.map(([x, y], part) => {
    const [toX, offset] = expandedCorner[index][part];
    return mixPoint([x, height + y - collapsedHeight], [toX, height + offset], progress);
  }));
  const side = [...shoulder, straight, ...corner];
  const point = ([x, y]: Point, mirror: boolean) =>
    `${Number((mirror ? width - x : x).toFixed(3))} ${Number(y.toFixed(3))}`;
  const command = (segment: Point[], mirror: boolean) =>
    (segment.length === 1 ? "L" : "C") + segment.map((p) => point(p, mirror)).join(" ");
  const ends = [[0, 0] as Point, ...side.map((segment) => segment[segment.length - 1])];
  const right = side.map((segment) => command(segment, true));
  const left = side.map((segment, index) =>
    command([...segment.slice(0, -1).reverse(), ends[index]], false)).reverse();
  const path = [`M0 0H${width}`, ...right, "L" + point(ends[ends.length - 1], false), ...left, "Z"].join(" ");
  return { width, height, progress, path, asset: undefined };
}

const collapsed = makeFrame(0, collapsedHeight);
type Frame = typeof collapsed;
type Viewport = Pick<Frame, "width" | "height">;
type Placement = { frame: Frame; viewport: Viewport };

export function useNotchMotion(ready: boolean, expanded: boolean, targetHeight: number, onError: (error: unknown) => void) {
  const [frame, setFrame] = useState(collapsed);
  const drawn = useRef(collapsed);
  const submitted = useRef<Placement | null>(null);
  const pending = useRef<Placement | null>(null);
  const inFlight = useRef<Promise<void> | null>(null);

  function publish(next: Frame, viewport: Viewport = next) {
    pending.current = { frame: next, viewport };
    if (inFlight.current) return inFlight.current;
    inFlight.current = Promise.resolve().then(async () => {
      while (pending.current) {
        const placement = pending.current;
        const latest = placement.frame;
        pending.current = null;
        const previous = submitted.current;
        if (drawn.current !== latest) {
          flushSync(() => setFrame(latest));
          drawn.current = latest;
        }
        if (previous?.frame.path === latest.path && previous.frame.width === latest.width &&
            previous.frame.height === latest.height && previous.viewport.width === placement.viewport.width &&
            previous.viewport.height === placement.viewport.height) {
          continue;
        }
        try {
          await invoke("set_notch", {
            width: latest.width,
            height: latest.height,
            path: latest.path,
            viewportWidth: placement.viewport.width,
            viewportHeight: placement.viewport.height,
          });
          submitted.current = placement;
        } catch (error) {
          onError(error);
        }
      }
    }).finally(() => {
      inFlight.current = null;
      const latest = pending.current;
      if (latest) void publish(latest.frame, latest.viewport);
    });
    return inFlight.current;
  }

  useLayoutEffect(() => {
    if (!ready) return;
    const from = drawn.current;
    const to = expanded ? makeFrame(1, targetHeight) : collapsed;
    let active = true;
    let control: ReturnType<typeof animate> | undefined;
    const start = requestAnimationFrame(() => {
      if (matchMedia("(prefers-reduced-motion: reduce)").matches ||
          (from.progress === to.progress && from.height === to.height)) {
        publish(to);
        return;
      }
      // Resize WebView2 once for the transition. Only the shaped, clickable
      // region changes with each spring frame, so the browser needn't resize too.
      const viewport = {
        width: Math.max(from.width, to.width, submitted.current?.viewport.width ?? 0),
        height: Math.max(from.height, to.height, submitted.current?.viewport.height ?? 0),
      };
      void publish(from, viewport).then(() => {
        if (!active) return;
        let settled = false;
        const settle = () => {
          if (settled) return;
          settled = true;
          void publish(to);
        };
        control = animate(0, 1, {
          type: "spring",
          stiffness: expanded ? 380 : 440,
          damping: expanded ? 33 : 39,
          mass: 1,
          restDelta: 0.002,
          restSpeed: 0.02,
          onUpdate: (value) => {
            if (settled) return;
            if (value >= 0.997) {
              settle();
              return;
            }
            const progress = clamp(value);
            void publish(makeFrame(
              mix(from.progress, to.progress, progress),
              Math.round(mix(from.height, to.height, progress)),
            ), viewport);
          },
          onComplete: settle,
        });
      });
    });
    return () => {
      active = false;
      cancelAnimationFrame(start);
      control?.stop();
      pending.current = null;
    };
  }, [ready, expanded, targetHeight]);

  return frame;
}
