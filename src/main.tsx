import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import "@fontsource-variable/inter/wght-italic.css";
import divider from "../design-reference/assets/divider.svg";
import taskCompleted from "../design-reference/assets/task-completed.svg";
import taskOpen from "../design-reference/assets/task-open.svg";
import deleteIcon from "../design-reference/assets/delete.svg";
import returnIdle from "../design-reference/assets/return-idle.svg";
import returnActive from "../design-reference/assets/return-active.svg";
import { shapeAssets, useNotchMotion } from "./notch-motion";
import chevronLeft from "../design-reference/assets/music/chevron-left.svg";
import chevronRight from "../design-reference/assets/music/chevron-right.svg";
import { useMedia } from "./media";
import { useVolume } from "./volume";
import { CollapsedMusic, MusicPanel, musicAssets } from "./music";
import { useLocalClock } from "./date-time";
import { CollapsedDateTime, DateTimePanel } from "./date-time-view";
import { useLocationWeather } from "./weather";
import { CollapsedWeather, LocationPicker, WeatherPanel } from "./weather-view";
import { weatherAssets } from "./weather-icons";
import "./style.css";

type Task = { id: string; title: string; completed: boolean; createdAt: number };
type Edit = { id: string; title: string };
type TaskAction =
  | { type: "add"; title: string }
  | { type: "rename"; id: string; title: string }
  | { type: "toggle" | "delete"; id: string };

const assets = [...shapeAssets, divider, taskCompleted, taskOpen, deleteIcon, returnIdle, returnActive, chevronLeft, chevronRight, ...musicAssets, ...weatherAssets];
const screens = ["tasks", "music", "date-time", "weather"] as const;
type Screen = typeof screens[number];
const screenLabels: Record<Screen, string> = { tasks: "Tasks", music: "Music", "date-time": "Time & Date", weather: "Weather" };
const adjacentScreen = (screen: Screen, direction: number): Screen => screens[(screens.indexOf(screen) + direction + screens.length) % screens.length];

function Notch() {
  const [screen, setScreen] = useState<Screen>("tasks");
  const now = useLocalClock();
  const media = useMedia();
  const [tasks, setTasks] = useState<Task[]>([]);
  const [ready, setReady] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const volume = useVolume(screen === "music" && expanded);
  const locationWeather = useLocationWeather(screen === "date-time" || screen === "weather");
  const [draft, setDraft] = useState("");
  const [edit, setEdit] = useState<Edit | null>(null);
  const [error, setError] = useState("");
  const surface = useRef<HTMLElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const pointerInside = useRef(false);
  const operations = useRef(Promise.resolve());
  const adding = useRef(false);
  const savingEdit = useRef(false);

  const completed = tasks.filter((task) => task.completed).length;
  const naturalHeight = screen === "tasks" ? 96 + 27 * Math.max(1, tasks.length)
    : (screen === "date-time" || screen === "weather") && locationWeather.editing ? 320 : screen === "weather" ? 224 : 180;
  const frame = useNotchMotion(ready, expanded, expanded ? Math.min(400, naturalHeight) : 30, (cause) => {
    setError("Couldn’t resize the notch");
    console.error(cause);
  });
  const panelOpacity = Math.min(1, Math.max(0, (frame.progress - 0.46) / 0.46));

  useEffect(() => {
    let active = true;
    const loadTasks = invoke<Task[]>("load_tasks").then((saved) => {
      if (active) setTasks(saved);
    }).catch((cause: unknown) => {
      if (active) setError("Couldn’t load saved tasks");
      console.error(cause);
    });
    const loadAssets = Promise.all([
      document.fonts.load('450 14px "Inter Variable"'),
      document.fonts.load('500 14px "Inter Variable"'),
      ...assets.map((src) => {
        const image = new Image();
        image.src = src;
        return image.decode();
      }),
    ]).catch(console.error);
    void Promise.all([loadTasks, loadAssets]).then(() => {
      if (active) setReady(true);
    });
    return () => {
      active = false;
      window.clearTimeout(timer.current);
    };
  }, []);

  useEffect(() => {
    let active = true;
    function dismiss() {
      const focused = document.activeElement;
      if (focused instanceof HTMLElement && surface.current?.contains(focused)) focused.blur();
      window.clearTimeout(timer.current);
      pointerInside.current = false;
      setExpanded(false);
    }
    const subscription = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (active && !focused) dismiss();
    }).catch(console.error);
    const commands = Promise.all([
      getCurrentWindow().listen("notch-toggle", () => {
        window.clearTimeout(timer.current);
        setExpanded((open) => !open);
      }),
      getCurrentWindow().listen<string>("notch-error", ({ payload }) => {
        setError(payload);
        setExpanded(true);
      }),
    ]).catch(console.error);
    window.addEventListener("blur", dismiss);
    return () => {
      active = false;
      window.removeEventListener("blur", dismiss);
      void subscription.then((unlisten) => unlisten?.());
      void commands.then((unlisteners) => unlisteners?.forEach((unlisten) => unlisten()));
    };
  }, []);

  function schedule(next: boolean) {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const active = document.activeElement;
      if (!next && active instanceof HTMLInputElement && surface.current?.contains(active)
        && (active.type === "text" || active.matches(":active"))) return;
      setExpanded(next);
    }, next ? (frame.progress > 0 ? 0 : 120) : 150);
  }

  function pointerEntered() {
    if (pointerInside.current) return;
    pointerInside.current = true;
    schedule(true);
  }

  function switchScreen(direction: number) {
    const focused = document.activeElement;
    if (focused instanceof HTMLInputElement) focused.blur();
    window.clearTimeout(timer.current);
    setScreen(current => adjacentScreen(current, direction));
  }

  function toggleVolume() {
    window.clearTimeout(timer.current);
    setExpanded(true);
    volume.toggle();
  }

  function changeTask(action: TaskAction) {
    const pending = operations.current.then(() => invoke<Task[]>("change_task", { action }));
    operations.current = pending.then((saved) => {
      setTasks(saved);
      setError("");
    }, (cause: unknown) => {
      setError("Couldn’t save tasks");
      console.error(cause);
    });
    return pending;
  }

  function addTask(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!draft.trim() || adding.current) return;
    adding.current = true;
    void changeTask({ type: "add", title: draft }).then(() => {
      setDraft((current) => current === draft ? "" : current);
      requestAnimationFrame(() => {
        const list = surface.current?.querySelector(".task-list");
        if (list) list.scrollTop = list.scrollHeight;
      });
    }, () => undefined).finally(() => { adding.current = false; });
  }

  function finishEdit(task: Task, title: string) {
    if (savingEdit.current) return;
    const clean = title.trim();
    if (!clean || clean === task.title) {
      setEdit(null);
      return;
    }
    savingEdit.current = true;
    void changeTask({ type: "rename", id: task.id, title: clean }).then(() => {
      setEdit((current) => current?.id === task.id ? null : current);
    }, () => undefined).finally(() => { savingEdit.current = false; });
  }

  return (
    <main
      ref={surface}
      className="notch"
      style={{ width: frame.width, height: frame.height }}
      onPointerEnter={pointerEntered}
      onPointerMove={pointerEntered}
      onPointerLeave={() => {
        pointerInside.current = false;
        schedule(false);
      }}
      onBlur={() => {
        if (!pointerInside.current) schedule(false);
      }}
    >
      {frame.asset ? (
        <img className="shape" src={frame.asset} alt="" />
      ) : (
        <svg className="shape" width={frame.width} height={frame.height} aria-hidden="true">
          <path d={frame.path} fill="black" />
        </svg>
      )}
      <header style={{ marginInline: 20 - 10 * frame.progress, fontSize: 13 + frame.progress, lineHeight: `${16 + frame.progress}px` }}>
        {screen === "music" && frame.progress < 0.46 ? <CollapsedMusic media={media.media} volume={volume} onVolumeToggle={toggleVolume} />
          : screen === "date-time" && frame.progress < 0.46 ? <CollapsedDateTime now={now} state={locationWeather} />
          : screen === "weather" && frame.progress < 0.46 ? <CollapsedWeather state={locationWeather} /> : <>
          <div className="header-start">
            {frame.progress > 0.46 && <button className="nav-arrow" type="button" aria-label={`Previous screen: ${screenLabels[adjacentScreen(screen, -1)]}`} onClick={() => switchScreen(-1)} disabled={!expanded}><img src={chevronLeft} alt="" /></button>}
            <span>{screenLabels[screen]}</span>
          </div>
          <div className="header-end">
            {screen === "tasks" && <span className={tasks.length ? "count" : "count muted"} title={error || undefined}>{completed}/{tasks.length}</span>}
            {frame.progress > 0.46 && <button className="nav-arrow" type="button" aria-label={`Next screen: ${screenLabels[adjacentScreen(screen, 1)]}`} onClick={() => switchScreen(1)} disabled={!expanded}><img src={chevronRight} alt="" /></button>}
          </div>
        </>}
      </header>
      <span className="sr-only" role="status">{error}</span>
      {(expanded || frame.progress > 0) && (
        <div className="panel" style={{ opacity: panelOpacity }} inert={!expanded || panelOpacity < 0.85}>
          <img className="divider" src={divider} alt="" />
          {screen === "music" ? <MusicPanel {...media} volume={volume} onVolumeToggle={toggleVolume} />
            : (screen === "date-time" || screen === "weather") && locationWeather.editing ? <LocationPicker state={locationWeather} />
            : screen === "date-time" ? <DateTimePanel now={now} state={locationWeather} />
            : screen === "weather" ? <WeatherPanel state={locationWeather} /> : <>
          {tasks.length ? (
            <div className="task-list" role="list" tabIndex={naturalHeight > 400 ? 0 : undefined} aria-label="Task list">
              {tasks.map((task) => (
                <div className={task.completed ? "task completed" : "task"} role="listitem" key={task.id}>
                  <button
                    className="icon"
                    type="button"
                    aria-label={`Complete ${task.title}`}
                    aria-pressed={task.completed}
                    onClick={() => void changeTask({ type: "toggle", id: task.id }).catch(() => undefined)}
                  >
                    <img src={task.completed ? taskCompleted : taskOpen} alt="" />
                  </button>
                  {edit?.id === task.id ? (
                    <input
                      className="task-title editor"
                      aria-label="Edit task title"
                      autoFocus
                      value={edit.title}
                      onFocus={(event) => event.currentTarget.select()}
                      onChange={(event) => setEdit({ id: task.id, title: event.target.value })}
                      onBlur={(event) => finishEdit(task, event.currentTarget.value)}
                      onKeyDown={(event) => {
                        if (event.nativeEvent.isComposing) return;
                        if (event.key === "Enter") finishEdit(task, event.currentTarget.value);
                        if (event.key === "Escape") setEdit(null);
                      }}
                    />
                  ) : (
                    <button
                      className="task-title"
                      type="button"
                      title={task.title}
                      onClick={(event) => {
                        if ((event.detail === 0 || event.detail === 2) && !savingEdit.current) {
                          setEdit({ id: task.id, title: task.title });
                        }
                      }}
                    >
                      {task.title}
                    </button>
                  )}
                  <button
                    className="icon"
                    type="button"
                    aria-label={`Delete ${task.title}`}
                    onClick={() => void changeTask({ type: "delete", id: task.id }).catch(() => undefined)}
                  >
                    <img src={deleteIcon} alt="" />
                  </button>
                </div>
              ))}
            </div>
          ) : (
            <div className="task-list">
              <p className="empty-message">Nothing to do...</p>
            </div>
          )}
          <form className="add" onSubmit={addTask}>
            <input
              type="text"
              aria-label="Add a task"
              placeholder={error || "Add a task"}
              autoComplete="off"
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
            />
            <button className="icon" type="submit" aria-label="Create task" disabled={!draft.trim()}>
              <img src={draft.trim() ? returnActive : returnIdle} alt="" />
            </button>
          </form>
          </>}
        </div>
      )}
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<Notch />);
