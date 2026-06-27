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

/// Fetch model-path suggestions once when a modal mounts (scans ./models).
export function useModelSuggestions(): ModelSuggestions {
  const [models, setModels] = useState<ModelSuggestions>(EMPTY_SUGGESTIONS);
  useEffect(() => {
    listModelSuggestions()
      .then(setModels)
      .catch((e) => console.error("list_model_suggestions failed", e));
  }, []);
  return models;
}

const FAST_MS = 33; // ~30 fps while active, mirrors egui's 33ms running repaint
const IDLE_MS = 250; // ~4 fps when idle, mirrors egui's 100ms idle repaint (relaxed)

function cadence(snap: UiSnapshot | null): number {
  if (!snap) return FAST_MS;
  const busy =
    statusIsRunning(snap.status) ||
    snap.advanced_settings_open ||
    snap.first_run_wizard_open;
  return busy ? FAST_MS : IDLE_MS;
}

/// Drives the per-frame poll loop: `tick()` (housekeeping) then `get_snapshot()`.
/// Returns the latest snapshot; components render from it and fire-and-forget
/// commands, observing results on the next poll.
export function useSnapshot(): UiSnapshot | null {
  const [snap, setSnap] = useState<UiSnapshot | null>(null);
  const snapRef = useRef<UiSnapshot | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const alive = useRef(true);

  useEffect(() => {
    alive.current = true;

    const poll = async () => {
      try {
        await tick();
        const next = await getSnapshot();
        if (!alive.current) return;
        snapRef.current = next;
        setSnap(next);
      } catch (e) {
        // Backend not ready yet (e.g. during startup); retry on next tick.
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
      if (timer.current !== undefined) window.clearTimeout(timer.current);
    };
  }, []);

  return snap;
}
