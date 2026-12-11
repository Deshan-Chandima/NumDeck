import { useEffect, useState } from "react";
import { X, RefreshCw, VolumeX, Cpu } from "lucide-react";
import type { AppSettings, AudioDeviceInfo, DeckTriggerMode } from "../types/numdeck";

interface SettingsPanelProps {
  open: boolean;
  settings: AppSettings;
  devices: AudioDeviceInfo[];
  onClose: () => void;
  onRefreshDevices: () => Promise<void>;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onStopAllSounds: () => Promise<void>;
}

export default function SettingsPanel({
  open,
  settings,
  devices,
  onClose,
  onRefreshDevices,
  onSaveSettings,
  onStopAllSounds,
}: SettingsPanelProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [refreshing, setRefreshing] = useState(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings, open]);

  if (!open) return null;

  const updateAndSave = async (partial: Partial<AppSettings>) => {
    const next = { ...draft, ...partial };
    setDraft(next);
    await onSaveSettings(next);
  };

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      await onRefreshDevices();
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs">
      <div className="w-full max-w-lg rounded-2xl border border-deck-border bg-deck-surface shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-deck-border px-5 py-4">
          <div>
            <h2 className="text-base font-bold text-slate-100">NumDeck Settings</h2>
            <p className="text-xs text-slate-400">
              Deck trigger, dual soundboard routing, and startup behavior
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-deck-card hover:text-slate-100"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* Body */}
        <div className="space-y-5 p-5 text-sm">
          {/* Deck Mode Trigger */}
          <div>
            <label className="mb-2 block text-xs font-semibold uppercase tracking-wider text-slate-400">
              Deck Mode Trigger
            </label>
            <div className="grid grid-cols-2 gap-2.5">
              {(
                [
                  { id: "numlock_on", title: "NumLock ON", desc: "Active when NumLock LED is lit" },
                  { id: "numlock_off", title: "NumLock OFF", desc: "Active when NumLock LED is off" },
                ] as { id: DeckTriggerMode; title: string; desc: string }[]
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => updateAndSave({ trigger_mode: opt.id })}
                  className={`rounded-xl border p-3 text-left transition ${
                    draft.trigger_mode === opt.id
                      ? "border-indigo-500 bg-indigo-500/15"
                      : "border-deck-border bg-deck-card/70 hover:border-slate-500"
                  }`}
                >
                  <div className="text-xs font-bold text-slate-100">{opt.title}</div>
                  <div className="mt-0.5 text-[11px] text-slate-400">{opt.desc}</div>
                </button>
              ))}
            </div>
          </div>

          {/* Dual Audio Output */}
          <div className="space-y-3 rounded-xl border border-deck-border bg-deck-bg/50 p-4">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                Dual Audio Output (Soundboard)
              </span>
              <button
                type="button"
                onClick={handleRefresh}
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium text-indigo-300 hover:bg-indigo-500/15"
              >
                <RefreshCw className={`h-3 w-3 ${refreshing ? "animate-spin" : ""}`} />
                Refresh
              </button>
            </div>

            <div>
              <label className="mb-1 block text-xs text-slate-300">
                Primary Output Device (Your Headset / Speakers)
              </label>
              <select
                value={draft.primary_audio_device ?? ""}
                onChange={(e) =>
                  updateAndSave({
                    primary_audio_device: e.target.value || null,
                  })
                }
                className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
              >
                <option value="">System Default Output</option>
                {devices.map((dev) => (
                  <option key={dev.name} value={dev.name}>
                    {dev.name} {dev.is_default ? "(Default)" : ""}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label className="mb-1 block text-xs text-slate-300">
                Secondary Output Device (Optional — e.g. VB-Audio Virtual Cable)
              </label>
              <select
                value={draft.secondary_audio_device ?? ""}
                onChange={(e) =>
                  updateAndSave({
                    secondary_audio_device: e.target.value || null,
                  })
                }
                className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
              >
                <option value="">None (Primary Only)</option>
                {devices.map((dev) => (
                  <option key={dev.name} value={dev.name}>
                    {dev.name} {dev.is_default ? "(Default)" : ""}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Toggles */}
          <div className="space-y-2.5">
            <label className="flex cursor-pointer items-center justify-between rounded-xl border border-deck-border bg-deck-card/60 px-3.5 py-2.5">
              <div>
                <div className="text-xs font-semibold text-slate-100">Start with Windows</div>
                <div className="text-[11px] text-slate-400">
                  Launch NumDeck automatically on login
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(e) => updateAndSave({ autostart: e.target.checked })}
                className="h-4 w-4 accent-indigo-500"
              />
            </label>

            <label className="flex cursor-pointer items-center justify-between rounded-xl border border-deck-border bg-deck-card/60 px-3.5 py-2.5">
              <div>
                <div className="text-xs font-semibold text-slate-100">Status Notifications</div>
                <div className="text-[11px] text-slate-400">
                  Show toast when switching pages or toggling Deck Mode
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.notifications_enabled}
                onChange={(e) => updateAndSave({ notifications_enabled: e.target.checked })}
                className="h-4 w-4 accent-indigo-500"
              />
            </label>
          </div>

          {/* Ultra-Low RAM Info */}
          <div className="flex items-start gap-2.5 rounded-xl border border-indigo-500/25 bg-indigo-500/10 p-3 text-[11px] text-indigo-200">
            <Cpu className="mt-0.5 h-4 w-4 shrink-0 text-indigo-400" />
            <span>
              Closing this window destroys the WebView2 UI to free RAM (&lt;15 MB background
              footprint) while keeping your keyboard hook, audio engine, and system tray active.
            </span>
          </div>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between border-t border-deck-border px-5 py-3.5">
          <button
            type="button"
            onClick={onStopAllSounds}
            className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3.5 py-2 text-xs font-semibold text-rose-300 transition hover:bg-rose-500/25"
          >
            <VolumeX className="h-4 w-4" />
            Stop All Sounds
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500"
          >
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
