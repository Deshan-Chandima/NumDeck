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
  ActionFeedbackEvent,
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
  const [lastActivity, setLastActivity] = useState<{
    text: string;
    ok: boolean;
  } | null>(null);

  const flashTimer = useRef<number | null>(null);
  const toastTimer = useRef<number | null>(null);

  const showToast = useCallback((message: string) => {
    setToast(message);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2400);
  }, []);

  const refreshAudioDevices = useCallback(async () => {
    try {
      const devices = await invoke<AudioDeviceInfo[]>("list_audio_devices");
      setAudioDevices(devices);
    } catch (err) {
      console.error("Failed to list audio devices:", err);
    }
  }, []);

  const syncLiveStatus = useCallback(async () => {
    try {
      const status = await invoke<HookStatus>("get_hook_status");
      setHookStatus(status);
    } catch {
      // ignore transient errors during shutdown
    }
  }, []);

  useEffect(() => {
    let cancelled = false;

    const init = async () => {
      try {
        const [cfg, status, devices] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<HookStatus>("get_hook_status"),
          invoke<AudioDeviceInfo[]>("list_audio_devices"),
        ]);
        if (!cancelled) {
          setConfig(cfg);
          setHookStatus(status);
          setAudioDevices(devices);
        }
      } catch (err) {
        console.error("Failed to initialize NumDeck:", err);
      }
    };
    init();

    const cleanups: Array<() => void> = [];
    const register = async <T,>(eventName: string, handler: (payload: T) => void) => {
      const unlisten = await listen<T>(eventName, (event) => {
        if (!cancelled) handler(event.payload);
      });
      if (cancelled) {
        unlisten();
      } else {
        cleanups.push(unlisten);
      }
    };

    register<KeyInterceptEvent>("numdeck://key-intercepted", (payload) => {
      setFlashingKey(payload.key);
      if (flashTimer.current) window.clearTimeout(flashTimer.current);
      flashTimer.current = window.setTimeout(() => setFlashingKey(null), 240);
      setLastActivity({
        text: `Key: ${payload.key} (${payload.action.replace("_", " ")})`,
        ok: true,
      });
    });

    register<HookStatus>("numdeck://hook-status", (payload) => {
      setHookStatus(payload);
    });

    register<AppConfig>("numdeck://config-updated", (payload) => {
      setConfig(payload);
    });

    register<PageChangedEvent>("numdeck://page-changed", (payload) => {
      showToast(`Switched to page: ${payload.name}`);
      setLastActivity({
        text: `Page switched → ${payload.name}`,
        ok: true,
      });
    });

    register<ActionFeedbackEvent>("numdeck://action-feedback", (payload) => {
      setLastActivity({
        text: `${payload.key} (${payload.label}): ${payload.message}`,
        ok: payload.ok,
      });
      if (!payload.ok) {
        showToast(`Action failed: ${payload.message}`);
      }
    });

    // Keep live NumLock LED badge synced while the Settings window is open
    // (0% background CPU when window is closed to tray, since WebView2 is destroyed).
    const onFocus = () => {
      syncLiveStatus();
    };
    window.addEventListener("focus", onFocus);
    const pollId = window.setInterval(syncLiveStatus, 600);

    return () => {
      cancelled = true;
      window.removeEventListener("focus", onFocus);
      window.clearInterval(pollId);
      for (const fn of cleanups) fn();
    };
  }, [showToast, syncLiveStatus]);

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

      {/* Live Status Footer */}
      <footer className="flex items-center justify-between border-t border-deck-border bg-deck-surface/80 px-5 py-1.5 text-[11px] text-slate-400">
        <div className="flex items-center gap-2 truncate">
          <span
            className={`h-2 w-2 shrink-0 rounded-full ${
              hookStatus?.running ? "bg-emerald-400" : "bg-rose-400"
            }`}
          />
          <span className="truncate">
            {lastActivity ? (
              <span className={lastActivity.ok ? "text-slate-200" : "text-rose-300"}>
                {lastActivity.text}
              </span>
            ) : (
              "Ready — press NumLock to toggle Deck Mode, Numpad +/- to switch pages"
            )}
          </span>
        </div>
        <span className="shrink-0 font-mono text-[10px] text-slate-500">
          Hook: {hookStatus?.running ? "ACTIVE" : "STOPPED"} · NumLock:{" "}
          {hookStatus?.numlock_on ? "ON" : "OFF"}
        </span>
      </footer>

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
