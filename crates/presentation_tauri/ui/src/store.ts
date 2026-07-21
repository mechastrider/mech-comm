import { useEffect, useRef, useState } from "react";

import { getSnapshot, listModelSuggestions, refreshInitial, tick } from "./api";
import {
  statusIsRunning,
  type ModelSuggestions,
  type UiSnapshot,
} from "./types";

const EMPTY_SUGGESTIONS: ModelSuggestions = {
  vosk_folders: [],
  sherpa_folders: [],
  vad_onnx: [],
};

/// Fetch model-path suggestions when a modal mounts (scans ./models).
/// Call `refresh` after a download finishes so Install badges update.
export function useModelSuggestions(): {
  models: ModelSuggestions;
  refresh: () => void;
} {
  const [models, setModels] = useState<ModelSuggestions>(EMPTY_SUGGESTIONS);
  const refresh = () => {
    listModelSuggestions()
      .then(setModels)
      .catch((e) => console.error("list_model_suggestions failed", e));
  };
  useEffect(() => {
    refresh();
  }, []);
  return { models, refresh };
}

const FAST_MS = 33; // ~30 fps while the voice pipeline is active
const IDLE_MS = 250; // ~4 fps when idle

/// Native pickers and focused text fields break when React re-renders under
/// WebView2/Windows (dropdown closes, caret jumps, keystrokes lost).
function shouldPauseSnapshotPaint(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target instanceof HTMLSelectElement) return true;
  if (target instanceof HTMLTextAreaElement) return true;
  if (!(target instanceof HTMLInputElement)) return false;
  if (target.list !== null) return true;
  switch (target.type) {
    case "text":
    case "search":
    case "number":
    case "password":
    case "email":
    case "url":
    case "tel":
      return true;
    default:
      return false;
  }
}

function cadence(snap: UiSnapshot | null): number {
  if (!snap) return FAST_MS;
  return statusIsRunning(snap.status) ? FAST_MS : IDLE_MS;
}

/// Drives the per-frame poll loop: `tick()` (housekeeping) then `get_snapshot()`.
/// Returns the latest snapshot; components render from it and fire-and-forget
/// commands, observing results on the next poll.
export function useSnapshot(): UiSnapshot | null {
  const [snap, setSnap] = useState<UiSnapshot | null>(null);
  const snapRef = useRef<UiSnapshot | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const alive = useRef(true);
  const editingRef = useRef(false);

  useEffect(() => {
    alive.current = true;

    const flushSnapshot = () => {
      const latest = snapRef.current;
      if (latest) setSnap(latest);
    };

    const releaseEditing = () => {
      editingRef.current = shouldPauseSnapshotPaint(document.activeElement);
      if (!editingRef.current) {
        flushSnapshot();
      }
    };

    const onFocusIn = (event: FocusEvent) => {
      if (shouldPauseSnapshotPaint(event.target)) {
        editingRef.current = true;
      }
    };

    const onFocusOut = (event: FocusEvent) => {
      if (!shouldPauseSnapshotPaint(event.target)) return;
      releaseEditing();
    };

    // Pause before focus moves — WebView2 closes native <select> menus on re-render.
    const onPointerDown = (event: Event) => {
      if (event.target instanceof HTMLSelectElement) {
        editingRef.current = true;
      }
    };

    const onSelectChange = (event: Event) => {
      if (event.target instanceof HTMLSelectElement) {
        queueMicrotask(releaseEditing);
      }
    };

    document.addEventListener("focusin", onFocusIn, true);
    document.addEventListener("focusout", onFocusOut, true);
    document.addEventListener("mousedown", onPointerDown, true);
    document.addEventListener("change", onSelectChange, true);

    const poll = async () => {
      try {
        await tick();
        const next = await getSnapshot();
        if (!alive.current) return;
        snapRef.current = next;
        const editing =
          editingRef.current || shouldPauseSnapshotPaint(document.activeElement);
        if (!editing) {
          setSnap(next);
        }
      } catch (e) {
        console.error("poll failed", e);
      }
      if (!alive.current) return;
      timer.current = window.setTimeout(poll, cadence(snapRef.current));
    };

    refreshInitial()
      .catch((e) => console.error("refresh_initial failed", e))
      .finally(poll);

    return () => {
      alive.current = false;
      document.removeEventListener("focusin", onFocusIn, true);
      document.removeEventListener("focusout", onFocusOut, true);
      document.removeEventListener("mousedown", onPointerDown, true);
      document.removeEventListener("change", onSelectChange, true);
      if (timer.current !== undefined) window.clearTimeout(timer.current);
    };
  }, []);

  return snap;
}
