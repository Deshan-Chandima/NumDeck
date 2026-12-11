import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DeckTriggerMode, HookStatus, KeyInterceptEvent } from "./types/numdeck";

export default function App() {
  const [status, setStatus] = useState<HookStatus | null>(null);
  const [lastEvent, setLastEvent] = useState<KeyInterceptEvent | null>(null);

  const refreshStatus = async () => {
    try {
      const next = await invoke<HookStatus>("get_hook_status");
      setStatus(next);
    } catch (err) {
      console.error("Failed to fetch hook status:", err);
    }
  };

  useEffect(() => {
    refreshStatus();

    const unlistenKey = listen<KeyInterceptEvent>("numdeck://key-intercepted", (event) => {
      setLastEvent(event.payload);
    });

    const unlistenState = listen<HookStatus>("numdeck://hook-status", (event) => {
      setStatus(event.payload);
    });

    return () => {
      unlistenKey.then((fn) => fn());
      unlistenState.then((fn) => fn());
    };
  }, []);

  const setTriggerMode = async (mode: DeckTriggerMode) => {
    const next = await invoke<HookStatus>("set_trigger_mode", { mode });
    setStatus(next);
  };

  const toggleDeckEnabled = async () => {
    const next = await invoke<HookStatus>("toggle_deck_mode");
    setStatus(next);
  };

  return (
    <main className="flex h-full flex-col items-center justify-center bg-deck-bg p-8 text-slate-100">
      <div className="w-full max-w-xl rounded-2xl border border-deck-border bg-deck-surface p-6 shadow-2xl">
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-2xl font-bold tracking-tight">NumDeck</h1>
            <p className="text-xs text-slate-400">Phase 1 — Low-Level Keyboard Hook Verification</p>
          </div>
          <span
            className={`rounded-full px-3 py-1 text-xs font-semibold ${
              status?.is_deck_active
                ? "bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/40"
                : "bg-slate-700/50 text-slate-300 ring-1 ring-slate-600"
            }`}
          >
            {status?.is_deck_active ? "DECK ACTIVE" : "PASSTHROUGH"}
          </span>
        </div>

        <div className="mt-6 grid grid-cols-2 gap-3 text-sm">
          <div className="rounded-xl border border-deck-border bg-deck-card p-3">
            <div className="text-xs text-slate-400">NumLock State</div>
            <div className="mt-1 font-semibold">
              {status ? (status.numlock_on ? "ON" : "OFF") : "—"}
            </div>
          </div>
          <div className="rounded-xl border border-deck-border bg-deck-card p-3">
            <div className="text-xs text-slate-400">Last Swallowed Key</div>
            <div className="mt-1 font-mono font-semibold text-indigo-300">
              {lastEvent ? `${lastEvent.key} (${lastEvent.action})` : "None yet"}
            </div>
          </div>
        </div>

        <div className="mt-5 flex flex-wrap items-center gap-3">
          <button
            onClick={toggleDeckEnabled}
            className="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white transition hover:bg-indigo-500"
          >
            {status?.deck_mode_enabled ? "Disable Deck Mode" : "Enable Deck Mode"}
          </button>
          <button
            onClick={() =>
              setTriggerMode(
                status?.trigger_mode === "numlock_on" ? "numlock_off" : "numlock_on"
              )
            }
            className="rounded-lg border border-deck-border bg-deck-card px-4 py-2 text-sm font-medium text-slate-200 transition hover:border-indigo-500/60"
          >
            Trigger:{" "}
            {status?.trigger_mode === "numlock_off" ? "NumLock OFF" : "NumLock ON"}
          </button>
        </div>
      </div>
    </main>
  );
}
