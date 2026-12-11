import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Settings, VolumeX, Power, Grid3x3 } from "lucide-react";
import NumpadGrid from "./components/NumpadGrid";
import KeyEditorDrawer from "./components/KeyEditorDrawer";
import PageSwitcherBar from "./components/PageSwitcherBar";
import SettingsPanel from "./components/SettingsPanel";
import type {
  ActionConfig,
  AppConfig,
  AppSettings,
  AudioDeviceInfo,
  ButtonConfig,
  HookStatus,
  KeyInterceptEvent,
  NumpadKey,
  PageChangedEvent,
} from "./types/numdeck";

export default function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [hookStatus, setHookStatus] = useState<HookStatus | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedKey, setSelectedKey] = useState<NumpadKey | null>(null);
  const [flashingKey, setFlashingKey] = useState<NumpadKey | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const flashTimer = useRef<number | null>(null);
  const toastTimer = useRef<number | null>(null);

  const showToast = useCallback((message: string) => {
    setToast(message);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2200);
  }, []);

  const refreshAudioDevices = useCallback(async () => {
    try {
      const devices = await invoke<AudioDeviceInfo[]>("list_audio_devices");
      setAudioDevices(devices);
    } catch (err) {
      console.error("Failed to list audio devices:", err);
    }
  }, []);

  useEffect(() => {
    const init = async () => {
      try {
        const [cfg, status, devices] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<HookStatus>("get_hook_status"),
          invoke<AudioDeviceInfo[]>("list_audio_devices"),
        ]);
        setConfig(cfg);
        setHookStatus(status);
        setAudioDevices(devices);
      } catch (err) {
        console.error("Failed to initialize NumDeck:", err);
      }
    };
    init();

    const unlistenKey = listen<KeyInterceptEvent>("numdeck://key-intercepted", (event) => {
      setFlashingKey(event.payload.key);
      if (flashTimer.current) window.clearTimeout(flashTimer.current);
      flashTimer.current = window.setTimeout(() => setFlashingKey(null), 240);
    });

    const unlistenHook = listen<HookStatus>("numdeck://hook-status", (event) => {
      setHookStatus(event.payload);
    });

    const unlistenCfg = listen<AppConfig>("numdeck://config-updated", (event) => {
      setConfig(event.payload);
    });

    const unlistenPage = listen<PageChangedEvent>("numdeck://page-changed", (event) => {
      showToast(`Switched to page: ${event.payload.name}`);
    });

    return () => {
      unlistenKey.then((fn) => fn());
      unlistenHook.then((fn) => fn());
      unlistenCfg.then((fn) => fn());
      unlistenPage.then((fn) => fn());
    };
  }, [showToast]);

  const activePage = config?.pages[config.active_page_index] ?? null;

  const handleToggleDeck = async () => {
    const next = await invoke<HookStatus>("toggle_deck_mode");
    setHookStatus(next);
    showToast(next.deck_mode_enabled ? "Deck Mode enabled" : "Deck Mode paused (Passthrough)");
  };

  const handleStopAll = async () => {
    await invoke("stop_all_sounds");
    showToast("Stopped all sounds");
  };

  const handleSelectPage = async (index: number) => {
    const next = await invoke<AppConfig>("set_active_page", { index });
    setConfig(next);
  };

  const handleCyclePage = async (delta: -1 | 1) => {
    if (!config || config.pages.length === 0) return;
    const len = config.pages.length;
    const nextIdx = (config.active_page_index + delta + len) % len;
    await handleSelectPage(nextIdx);
  };

  const handleAddPage = async (name: string) => {
    const next = await invoke<AppConfig>("add_page", { name });
    setConfig(next);
  };

  const handleRenamePage = async (pageId: string, name: string) => {
    const next = await invoke<AppConfig>("rename_page", { pageId, name });
    setConfig(next);
  };

  const handleDeletePage = async (pageId: string) => {
    const next = await invoke<AppConfig>("delete_page", { pageId });
    setConfig(next);
  };

  const handleReorderPages = async (orderedIds: string[]) => {
    const next = await invoke<AppConfig>("reorder_pages", { orderedIds });
    setConfig(next);
  };

  const handleSaveButton = async (button: ButtonConfig) => {
    if (!activePage) return;
    const next = await invoke<AppConfig>("upsert_button", {
      pageId: activePage.id,
      button,
    });
    setConfig(next);
    showToast(`Saved "${button.label}"`);
  };

  const handleClearButton = async (key: NumpadKey) => {
    if (!activePage) return;
    const next = await invoke<AppConfig>("clear_button", {
      pageId: activePage.id,
      key,
    });
    setConfig(next);
    showToast("Key cleared");
  };

  const handleTestAction = async (action: ActionConfig) => {
    try {
      await invoke("test_action", { action });
      showToast("Action triggered");
    } catch (err) {
      showToast(`Action failed: ${String(err)}`);
    }
  };

  const handleSaveSettings = async (settings: AppSettings) => {
    const next = await invoke<AppConfig>("save_settings", { settings });
    setConfig(next);
  };

  return (
    <div className="flex h-full flex-col bg-deck-bg text-slate-100">
      {/* Top Header */}
      <header className="flex items-center justify-between border-b border-deck-border bg-deck-surface/90 px-5 py-3">
        <div className="flex items-center gap-3">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-600/20 text-indigo-400 ring-1 ring-indigo-500/40">
            <Grid3x3 className="h-5 w-5" />
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h1 className="text-base font-bold tracking-tight">NumDeck</h1>
              <span
                className={`rounded-full px-2.5 py-0.5 text-[10px] font-bold tracking-wider ${
                  hookStatus?.is_deck_active
                    ? "bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/40"
                    : "bg-slate-700/60 text-slate-300 ring-1 ring-slate-600"
                }`}
              >
                {hookStatus?.is_deck_active ? "DECK ACTIVE" : "PASSTHROUGH"}
              </span>
            </div>
            <p className="text-[11px] text-slate-400">
              Trigger: {hookStatus?.trigger_mode === "numlock_off" ? "NumLock OFF" : "NumLock ON"}{" "}
              · Click any key tile to configure
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleStopAll}
            className="inline-flex items-center gap-1.5 rounded-xl border border-rose-500/35 bg-rose-500/10 px-3 py-2 text-xs font-semibold text-rose-300 transition hover:bg-rose-500/20"
          >
            <VolumeX className="h-3.5 w-3.5" />
            Stop Sounds
          </button>

          <button
            type="button"
            onClick={handleToggleDeck}
            className={`inline-flex items-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-semibold transition ${
              hookStatus?.deck_mode_enabled
                ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25"
                : "border-deck-border bg-deck-card text-slate-300 hover:border-indigo-500/50"
            }`}
          >
            <Power className="h-3.5 w-3.5" />
            {hookStatus?.deck_mode_enabled ? "Deck Enabled" : "Deck Paused"}
          </button>

          <button
            type="button"
            onClick={() => setSettingsOpen(true)}
            className="inline-flex items-center gap-1.5 rounded-xl border border-deck-border bg-deck-card px-3 py-2 text-xs font-semibold text-slate-200 transition hover:border-indigo-500/60 hover:text-white"
          >
            <Settings className="h-3.5 w-3.5" />
            Settings
          </button>
        </div>
      </header>

      {/* Main Content */}
      <main className="flex flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
        {config && (
          <PageSwitcherBar
            pages={config.pages}
            activeIndex={config.active_page_index}
            onSelectPage={handleSelectPage}
            onAddPage={handleAddPage}
            onRenamePage={handleRenamePage}
            onDeletePage={handleDeletePage}
            onReorderPages={handleReorderPages}
          />
        )}

        <div className="flex flex-1 items-center justify-center py-1">
          <NumpadGrid
            buttons={activePage?.buttons ?? {}}
            selectedKey={selectedKey}
            flashingKey={flashingKey}
            hookStatus={hookStatus}
            onSelectKey={setSelectedKey}
            onCyclePage={handleCyclePage}
          />
        </div>
      </main>

      {/* Key Editor Drawer */}
      <KeyEditorDrawer
        selectedKey={selectedKey}
        existing={selectedKey ? activePage?.buttons[selectedKey] : undefined}
        onClose={() => setSelectedKey(null)}
        onSave={handleSaveButton}
        onClear={handleClearButton}
        onTest={handleTestAction}
      />

      {/* Settings Modal */}
      {config && (
        <SettingsPanel
          open={settingsOpen}
          settings={config.settings}
          devices={audioDevices}
          onClose={() => setSettingsOpen(false)}
          onRefreshDevices={refreshAudioDevices}
          onSaveSettings={handleSaveSettings}
          onStopAllSounds={handleStopAll}
        />
      )}

      {/* Lightweight In-App Toast */}
      {toast && (
        <div className="pointer-events-none fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-indigo-500/40 bg-deck-surface/95 px-4 py-2 text-xs font-semibold text-indigo-200 shadow-xl backdrop-blur">
          {toast}
        </div>
      )}
    </div>
  );
}
