import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  X,
  FolderOpen,
  Play,
  Trash2,
  Save,
  Volume2,
  AppWindow,
  Terminal,
  Keyboard,
  Search,
  RefreshCw,
} from "lucide-react";
import type { ActionConfig, ButtonConfig, InstalledAppInfo, NumpadKey } from "../types/numdeck";

interface KeyEditorDrawerProps {
  selectedKey: NumpadKey | null;
  existing?: ButtonConfig;
  onClose: () => void;
  onSave: (button: ButtonConfig) => Promise<void>;
  onClear: (key: NumpadKey) => Promise<void>;
  onTest: (action: ActionConfig) => Promise<void>;
}

const COLOR_SWATCHES = [
  "#6366f1",
  "#8b5cf6",
  "#ec4899",
  "#ef4444",
  "#f59e0b",
  "#10b981",
  "#06b6d4",
  "#3b82f6",
];

const EMOJI_PRESETS = ["🔊", "🎵", "🚨", "👏", "🚀", "💻", "🎮", "🔇", "⏯️", "⚡", "🔥", "🎯"];

const HOTKEY_PRESETS = [
  "Ctrl+Shift+M",
  "MediaPlayPause",
  "MediaNext",
  "MediaPrev",
  "VolumeMute",
  "Alt+F4",
  "Win+D",
];

const KEY_LABELS: Record<NumpadKey, string> = {
  Numpad0: "Numpad 0",
  Numpad1: "Numpad 1",
  Numpad2: "Numpad 2",
  Numpad3: "Numpad 3",
  Numpad4: "Numpad 4",
  Numpad5: "Numpad 5",
  Numpad6: "Numpad 6",
  Numpad7: "Numpad 7",
  Numpad8: "Numpad 8",
  Numpad9: "Numpad 9",
  NumpadDecimal: "Numpad .",
  NumpadDivide: "Numpad /",
  NumpadMultiply: "Numpad *",
  NumpadEnter: "Numpad Enter",
  NumpadAdd: "Numpad +",
  NumpadSubtract: "Numpad -",
};

export default function KeyEditorDrawer({
  selectedKey,
  existing,
  onClose,
  onSave,
  onClear,
  onTest,
}: KeyEditorDrawerProps) {
  const [label, setLabel] = useState("");
  const [icon, setIcon] = useState("🔊");
  const [color, setColor] = useState("#6366f1");
  const [actionType, setActionType] = useState<ActionConfig["type"]>("sound");

  const [soundPath, setSoundPath] = useState("");
  const [volume, setVolume] = useState(100);
  const [appTarget, setAppTarget] = useState("");
  const [appArgs, setAppArgs] = useState("");
  const [scriptCmd, setScriptCmd] = useState("");
  const [scriptDir, setScriptDir] = useState("");
  const [hotkeyCombo, setHotkeyCombo] = useState("Ctrl+Shift+M");
  const [saving, setSaving] = useState(false);
  const [installedApps, setInstalledApps] = useState<InstalledAppInfo[]>([]);
  const [loadingApps, setLoadingApps] = useState(false);
  const [appSearch, setAppSearch] = useState("");
  const [showAppPicker, setShowAppPicker] = useState(false);

  const loadInstalledApps = async () => {
    setLoadingApps(true);
    try {
      const list = await invoke<InstalledAppInfo[]>("list_installed_apps");
      setInstalledApps(list);
    } catch (err) {
      console.error("Failed to list installed apps:", err);
    } finally {
      setLoadingApps(false);
    }
  };

  useEffect(() => {
    if (selectedKey && actionType === "app" && installedApps.length === 0) {
      loadInstalledApps();
    }
  }, [selectedKey, actionType]);

  const filteredApps = useMemo(() => {
    const q = appSearch.trim().toLowerCase();
    if (!q) return installedApps;
    return installedApps.filter((a) => a.name.toLowerCase().includes(q));
  }, [installedApps, appSearch]);

  useEffect(() => {
    if (!selectedKey) return;
    if (existing) {
      setLabel(existing.label);
      setIcon(existing.icon || "⚡");
      setColor(existing.color || "#6366f1");
      setActionType(existing.action.type);
      if (existing.action.type === "sound") {
        setSoundPath(existing.action.path);
        setVolume(existing.action.volume);
      } else if (existing.action.type === "app") {
        setAppTarget(existing.action.target);
        setAppArgs(existing.action.args ?? "");
      } else if (existing.action.type === "script") {
        setScriptCmd(existing.action.command);
        setScriptDir(existing.action.working_dir ?? "");
      } else if (existing.action.type === "hotkey") {
        setHotkeyCombo(existing.action.keys);
      }
    } else {
      setLabel("");
      setIcon("🔊");
      setColor("#6366f1");
      setActionType("sound");
      setSoundPath("");
      setVolume(100);
      setAppTarget("");
      setAppArgs("");
      setScriptCmd("");
      setScriptDir("");
      setHotkeyCombo("Ctrl+Shift+M");
    }
  }, [selectedKey, existing]);

  if (!selectedKey) return null;

  const buildAction = (): ActionConfig => {
    switch (actionType) {
      case "sound":
        return { type: "sound", path: soundPath.trim(), volume };
      case "app":
        return {
          type: "app",
          target: appTarget.trim(),
          args: appArgs.trim() ? appArgs.trim() : null,
        };
      case "script":
        return {
          type: "script",
          command: scriptCmd.trim(),
          working_dir: scriptDir.trim() ? scriptDir.trim() : null,
        };
      case "hotkey":
        return { type: "hotkey", keys: hotkeyCombo.trim() };
    }
  };

  const pickFile = async (kind: "sound" | "app" | "script") => {
    const filters =
      kind === "sound"
        ? [{ name: "Audio Files", extensions: ["mp3", "wav", "ogg"] }]
        : kind === "app"
          ? [{ name: "Applications & Shortcuts", extensions: ["exe", "lnk", "url"] }]
          : [{ name: "Scripts", extensions: ["ps1", "bat", "cmd", "py"] }];

    const selected = await open({ multiple: false, filters });
    if (typeof selected === "string") {
      if (kind === "sound") {
        setSoundPath(selected);
        if (!label.trim()) {
          const base = selected.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") ?? "";
          setLabel(base);
        }
      } else if (kind === "app") {
        setAppTarget(selected);
        if (!label.trim()) {
          const base = selected.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") ?? "";
          setLabel(base);
        }
      } else {
        setScriptCmd(selected);
        if (!label.trim()) {
          const base = selected.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") ?? "";
          setLabel(base);
        }
      }
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave({
        key: selectedKey,
        label: label.trim() || KEY_LABELS[selectedKey],
        icon: icon.trim() || "⚡",
        color,
        action: buildAction(),
      });
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-40 flex justify-end bg-black/50 backdrop-blur-xs">
      <div className="flex h-full w-full max-w-md flex-col border-l border-deck-border bg-deck-surface shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-deck-border px-5 py-4">
          <div>
            <h2 className="text-base font-bold text-slate-100">
              Configure {KEY_LABELS[selectedKey]}
            </h2>
            <p className="text-xs text-slate-400">
              Assign a sound, app, silent script, or global hotkey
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
        <div className="flex-1 space-y-5 overflow-y-auto px-5 py-4 text-sm">
          {/* Label & Icon */}
          <div className="grid grid-cols-[1fr_84px] gap-3">
            <div>
              <label className="mb-1.5 block text-xs font-medium text-slate-300">Label</label>
              <input
                type="text"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                placeholder="e.g. Airhorn, Mute Mic..."
                className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-slate-100 placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1.5 block text-xs font-medium text-slate-300">Icon</label>
              <input
                type="text"
                value={icon}
                onChange={(e) => setIcon(e.target.value)}
                className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-center text-lg focus:border-indigo-500 focus:outline-none"
              />
            </div>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {EMOJI_PRESETS.map((em) => (
              <button
                key={em}
                type="button"
                onClick={() => setIcon(em)}
                className={`rounded-lg border px-2 py-1 text-base transition ${
                  icon === em
                    ? "border-indigo-500 bg-indigo-500/20"
                    : "border-deck-border bg-deck-card hover:border-slate-500"
                }`}
              >
                {em}
              </button>
            ))}
          </div>

          {/* Color Accent */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Accent Color
            </label>
            <div className="flex items-center gap-2">
              {COLOR_SWATCHES.map((swatch) => (
                <button
                  key={swatch}
                  type="button"
                  onClick={() => setColor(swatch)}
                  style={{ backgroundColor: swatch }}
                  className={`h-7 w-7 rounded-full transition ${
                    color === swatch
                      ? "scale-110 ring-2 ring-white ring-offset-2 ring-offset-deck-surface"
                      : "opacity-75 hover:opacity-100"
                  }`}
                />
              ))}
            </div>
          </div>

          {/* Action Type Selector */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">Action Type</label>
            <div className="grid grid-cols-4 gap-2">
              {(
                [
                  { id: "sound", label: "Sound", Icon: Volume2 },
                  { id: "app", label: "App/URL", Icon: AppWindow },
                  { id: "script", label: "Script", Icon: Terminal },
                  { id: "hotkey", label: "Hotkey", Icon: Keyboard },
                ] as const
              ).map(({ id, label: tabLabel, Icon }) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setActionType(id)}
                  className={`flex flex-col items-center gap-1 rounded-xl border py-2.5 text-xs font-semibold transition ${
                    actionType === id
                      ? "border-indigo-500 bg-indigo-500/20 text-indigo-200"
                      : "border-deck-border bg-deck-card text-slate-400 hover:text-slate-200"
                  }`}
                >
                  <Icon className="h-4 w-4" />
                  {tabLabel}
                </button>
              ))}
            </div>
          </div>

          {/* Action-specific Fields */}
          {actionType === "sound" && (
            <div className="space-y-4 rounded-xl border border-deck-border bg-deck-bg/50 p-4">
              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Audio File (.mp3, .wav, .ogg)
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={soundPath}
                    onChange={(e) => setSoundPath(e.target.value)}
                    placeholder="C:\Sounds\airhorn.mp3"
                    className="flex-1 rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => pickFile("sound")}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs font-medium text-slate-200 hover:border-indigo-500"
                  >
                    <FolderOpen className="h-4 w-4" />
                    Browse
                  </button>
                </div>
              </div>

              <div>
                <div className="mb-1.5 flex items-center justify-between text-xs">
                  <span className="font-medium text-slate-300">Volume</span>
                  <span className="font-mono font-semibold text-indigo-300">{volume}%</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={volume}
                  onChange={(e) => setVolume(Number(e.target.value))}
                  className="w-full accent-indigo-500"
                />
              </div>
            </div>
          )}

          {actionType === "app" && (
            <div className="space-y-3 rounded-xl border border-deck-border bg-deck-bg/50 p-4">
              {/* Installed PC App Picker */}
              <div>
                <div className="mb-1.5 flex items-center justify-between">
                  <label className="text-xs font-medium text-slate-300">
                    Pick Installed PC App
                  </label>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={loadInstalledApps}
                      className="inline-flex items-center gap-1 text-[11px] text-slate-400 hover:text-indigo-300"
                      title="Refresh installed apps"
                    >
                      <RefreshCw className={`h-3 w-3 ${loadingApps ? "animate-spin" : ""}`} />
                      Refresh
                    </button>
                    <button
                      type="button"
                      onClick={() => setShowAppPicker((v) => !v)}
                      className="text-[11px] font-semibold text-indigo-300 hover:text-indigo-200"
                    >
                      {showAppPicker ? "Hide list" : `Show apps (${installedApps.length})`}
                    </button>
                  </div>
                </div>

                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2.5 h-3.5 w-3.5 text-slate-500" />
                  <input
                    type="text"
                    value={appSearch}
                    onFocus={() => setShowAppPicker(true)}
                    onChange={(e) => {
                      setAppSearch(e.target.value);
                      setShowAppPicker(true);
                    }}
                    placeholder="Search installed apps (e.g. Chrome, VS Code, Discord)..."
                    className="w-full rounded-lg border border-deck-border bg-deck-card py-2 pl-8 pr-3 text-xs text-slate-100 placeholder-slate-500 focus:border-indigo-500 focus:outline-none"
                  />
                </div>

                {showAppPicker && (
                  <div className="mt-2 max-h-40 overflow-y-auto rounded-lg border border-deck-border bg-deck-surface/95 p-1">
                    {loadingApps ? (
                      <div className="px-2.5 py-2 text-xs text-slate-400">Scanning PC apps...</div>
                    ) : filteredApps.length === 0 ? (
                      <div className="px-2.5 py-2 text-xs text-slate-500">
                        No matching apps found
                      </div>
                    ) : (
                      filteredApps.map((app) => {
                        const isSelected = appTarget === app.path;
                        const fileName = app.path.split(/[\\/]/).pop() ?? app.path;
                        return (
                          <button
                            key={app.path}
                            type="button"
                            onClick={() => {
                              setAppTarget(app.path);
                              setAppArgs(app.args ?? "");
                              setLabel(app.name);
                              setShowAppPicker(false);
                              setAppSearch("");
                            }}
                            className={`flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left text-xs transition ${
                              isSelected
                                ? "bg-indigo-600/30 text-indigo-200"
                                : "text-slate-200 hover:bg-deck-card"
                            }`}
                          >
                            <div className="min-w-0 flex-1">
                              <div className="truncate font-medium">{app.name}</div>
                              <div className="truncate font-mono text-[10px] text-slate-400">
                                {fileName}
                              </div>
                            </div>
                            <span className="shrink-0 text-[10px] text-slate-500">Select</span>
                          </button>
                        );
                      })
                    )}
                  </div>
                )}
              </div>

              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Executable, Shortcut, or URL
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={appTarget}
                    onChange={(e) => setAppTarget(e.target.value)}
                    placeholder="https://github.com or C:\App\app.exe"
                    className="flex-1 rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => pickFile("app")}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs font-medium text-slate-200 hover:border-indigo-500"
                  >
                    <FolderOpen className="h-4 w-4" />
                    Browse
                  </button>
                </div>
              </div>
              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Arguments (optional)
                </label>
                <input
                  type="text"
                  value={appArgs}
                  onChange={(e) => setAppArgs(e.target.value)}
                  placeholder="--new-window"
                  className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
                />
              </div>
            </div>
          )}

          {actionType === "script" && (
            <div className="space-y-3 rounded-xl border border-deck-border bg-deck-bg/50 p-4">
              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Script File (.ps1, .bat, .py) or CLI Command
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={scriptCmd}
                    onChange={(e) => setScriptCmd(e.target.value)}
                    placeholder="C:\Scripts\deploy.ps1 or ipconfig /flushdns"
                    className="flex-1 rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => pickFile("script")}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs font-medium text-slate-200 hover:border-indigo-500"
                  >
                    <FolderOpen className="h-4 w-4" />
                    Browse
                  </button>
                </div>
                <p className="mt-1.5 text-[11px] text-slate-400">
                  Runs silently in the background via Windows CREATE_NO_WINDOW.
                </p>
              </div>
              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Working Directory (optional)
                </label>
                <input
                  type="text"
                  value={scriptDir}
                  onChange={(e) => setScriptDir(e.target.value)}
                  placeholder="D:\Projects"
                  className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 text-xs text-slate-100 focus:border-indigo-500 focus:outline-none"
                />
              </div>
            </div>
          )}

          {actionType === "hotkey" && (
            <div className="space-y-3 rounded-xl border border-deck-border bg-deck-bg/50 p-4">
              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Key Combination
                </label>
                <input
                  type="text"
                  value={hotkeyCombo}
                  onChange={(e) => setHotkeyCombo(e.target.value)}
                  placeholder="Ctrl+Shift+M"
                  className="w-full rounded-lg border border-deck-border bg-deck-card px-3 py-2 font-mono text-xs text-indigo-200 focus:border-indigo-500 focus:outline-none"
                />
              </div>
              <div className="flex flex-wrap gap-1.5">
                {HOTKEY_PRESETS.map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setHotkeyCombo(preset)}
                    className="rounded-md border border-deck-border bg-deck-card px-2 py-1 font-mono text-[11px] text-slate-300 hover:border-indigo-500 hover:text-white"
                  >
                    {preset}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between gap-2 border-t border-deck-border px-5 py-4">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => onTest(buildAction())}
              className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-3 py-2 text-xs font-semibold text-emerald-300 transition hover:bg-emerald-500/25"
            >
              <Play className="h-3.5 w-3.5" />
              Test Action
            </button>
            {existing && (
              <button
                type="button"
                onClick={async () => {
                  await onClear(selectedKey);
                  onClose();
                }}
                className="inline-flex items-center gap-1 rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs font-semibold text-rose-300 transition hover:bg-rose-500/20"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Clear
              </button>
            )}
          </div>

          <button
            type="button"
            disabled={saving}
            onClick={handleSave}
            className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:opacity-50"
          >
            <Save className="h-3.5 w-3.5" />
            Save Key
          </button>
        </div>
      </div>
    </div>
  );
}
