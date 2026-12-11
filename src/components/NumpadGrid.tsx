import { Volume2, AppWindow, Terminal, Keyboard, Plus, ChevronLeft, ChevronRight } from "lucide-react";
import type { ActionConfig, ButtonConfig, HookStatus, NumpadKey } from "../types/numdeck";

interface NumpadGridProps {
  buttons: Partial<Record<NumpadKey, ButtonConfig>>;
  selectedKey: NumpadKey | null;
  flashingKey: NumpadKey | null;
  hookStatus: HookStatus | null;
  onSelectKey: (key: NumpadKey) => void;
  onCyclePage: (delta: -1 | 1) => void;
}

const ACTION_META: Record<
  ActionConfig["type"],
  { label: string; Icon: typeof Volume2; badgeClass: string }
> = {
  sound: {
    label: "SOUND",
    Icon: Volume2,
    badgeClass: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  },
  app: {
    label: "APP",
    Icon: AppWindow,
    badgeClass: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  },
  script: {
    label: "SCRIPT",
    Icon: Terminal,
    badgeClass: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  },
  hotkey: {
    label: "HOTKEY",
    Icon: Keyboard,
    badgeClass: "bg-violet-500/15 text-violet-300 border-violet-500/30",
  },
};

interface KeyTileProps {
  numpadKey: NumpadKey;
  keycap: string;
  config?: ButtonConfig;
  selected: boolean;
  flashing: boolean;
  className?: string;
  onClick: () => void;
}

function KeyTile({
  keycap,
  config,
  selected,
  flashing,
  className = "",
  onClick,
}: KeyTileProps) {
  const accent = config?.color || "#6366f1";
  const meta = config ? ACTION_META[config.action.type] : null;

  return (
    <button
      type="button"
      onClick={onClick}
      style={
        config
          ? {
              borderColor: flashing || selected ? accent : `${accent}55`,
              boxShadow: flashing
                ? `0 0 22px ${accent}66, inset 0 0 18px ${accent}33`
                : selected
                  ? `0 0 0 2px ${accent}55`
                  : undefined,
            }
          : undefined
      }
      className={`group relative flex flex-col justify-between overflow-hidden rounded-2xl border p-3 text-left transition-all duration-150 ${
        config
          ? "bg-deck-card/95 hover:-translate-y-0.5 hover:bg-[#1f273b]"
          : "border-deck-border/80 bg-deck-surface/70 hover:border-indigo-500/50 hover:bg-deck-card/60"
      } ${selected && !config ? "ring-2 ring-indigo-500/60" : ""} ${
        flashing ? "scale-[0.97]" : ""
      } ${className}`}
    >
      {/* Top Row: Keycap + Action Type Badge */}
      <div className="flex items-center justify-between gap-1">
        <span className="rounded-md bg-black/40 px-1.5 py-0.5 font-mono text-[11px] font-semibold text-slate-400">
          {keycap}
        </span>
        {meta && (
          <span
            className={`inline-flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[10px] font-semibold tracking-wide ${meta.badgeClass}`}
          >
            <meta.Icon className="h-2.5 w-2.5" />
            {meta.label}
          </span>
        )}
      </div>

      {/* Center Content */}
      {config ? (
        <div className="my-auto flex flex-col items-center justify-center py-1 text-center">
          <span className="text-2xl leading-none drop-shadow-sm">
            {config.icon || "⚡"}
          </span>
          <span className="mt-1.5 line-clamp-2 text-xs font-semibold text-slate-100">
            {config.label || "Untitled"}
          </span>
        </div>
      ) : (
        <div className="my-auto flex flex-col items-center justify-center text-slate-500 transition group-hover:text-indigo-300">
          <Plus className="h-5 w-5 opacity-60" />
          <span className="mt-1 text-[11px] font-medium">Assign</span>
        </div>
      )}

      {/* Bottom Accent Bar */}
      <div
        className="h-1 w-full rounded-full opacity-80"
        style={{ backgroundColor: config ? accent : "transparent" }}
      />
    </button>
  );
}

export default function NumpadGrid({
  buttons,
  selectedKey,
  flashingKey,
  hookStatus,
  onSelectKey,
  onCyclePage,
}: NumpadGridProps) {
  const numlockOn = hookStatus?.numlock_on ?? false;
  const deckActive = hookStatus?.is_deck_active ?? false;

  const renderKey = (key: NumpadKey, keycap: string, className = "") => (
    <KeyTile
      key={key}
      numpadKey={key}
      keycap={keycap}
      config={buttons[key]}
      selected={selectedKey === key}
      flashing={flashingKey === key}
      className={className}
      onClick={() => onSelectKey(key)}
    />
  );

  return (
    <div className="mx-auto grid w-full max-w-[660px] grid-cols-4 grid-rows-5 gap-3 [grid-auto-rows:92px]">
      {/* Row 1: NumLock Indicator, /, *, - (Prev Page) */}
      <div
        className={`flex flex-col justify-between rounded-2xl border p-3 ${
          deckActive
            ? "border-emerald-500/40 bg-emerald-500/10"
            : "border-deck-border bg-deck-surface/60"
        }`}
      >
        <div className="flex items-center justify-between">
          <span className="font-mono text-[11px] font-semibold text-slate-400">NUM</span>
          <span
            className={`h-2.5 w-2.5 rounded-full ${
              numlockOn
                ? "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]"
                : "bg-slate-600"
            }`}
          />
        </div>
        <div className="text-center">
          <div className="text-xs font-bold tracking-wide text-slate-100">
            {deckActive ? "DECK ON" : "NORMAL"}
          </div>
          <div className="mt-0.5 text-[10px] text-slate-400">
            NumLock: {numlockOn ? "ON" : "OFF"}
          </div>
        </div>
        <div className="h-1" />
      </div>

      {renderKey("NumpadDivide", "/")}
      {renderKey("NumpadMultiply", "*")}

      <button
        type="button"
        onClick={() => onCyclePage(-1)}
        className={`flex flex-col justify-between rounded-2xl border border-deck-border bg-deck-surface/80 p-3 text-left transition hover:border-indigo-500/50 hover:bg-deck-card ${
          flashingKey === "NumpadSubtract" ? "scale-[0.97] border-indigo-400" : ""
        }`}
      >
        <span className="rounded-md bg-black/40 px-1.5 py-0.5 font-mono text-[11px] font-semibold text-slate-400 self-start">
          -
        </span>
        <div className="my-auto flex flex-col items-center text-indigo-300">
          <ChevronLeft className="h-5 w-5" />
          <span className="text-[11px] font-semibold">Prev Page</span>
        </div>
        <div className="h-1" />
      </button>

      {/* Row 2: 7, 8, 9, + (Next Page, spans 2 rows) */}
      {renderKey("Numpad7", "7")}
      {renderKey("Numpad8", "8")}
      {renderKey("Numpad9", "9")}

      <button
        type="button"
        onClick={() => onCyclePage(1)}
        className={`row-span-2 flex flex-col justify-between rounded-2xl border border-deck-border bg-deck-surface/80 p-3 text-left transition hover:border-indigo-500/50 hover:bg-deck-card ${
          flashingKey === "NumpadAdd" ? "scale-[0.97] border-indigo-400" : ""
        }`}
      >
        <span className="rounded-md bg-black/40 px-1.5 py-0.5 font-mono text-[11px] font-semibold text-slate-400 self-start">
          +
        </span>
        <div className="my-auto flex flex-col items-center text-indigo-300">
          <ChevronRight className="h-6 w-6" />
          <span className="mt-1 text-xs font-semibold">Next Page</span>
        </div>
        <div className="h-1" />
      </button>

      {/* Row 3: 4, 5, 6 */}
      {renderKey("Numpad4", "4")}
      {renderKey("Numpad5", "5")}
      {renderKey("Numpad6", "6")}

      {/* Row 4: 1, 2, 3, Enter (spans 2 rows) */}
      {renderKey("Numpad1", "1")}
      {renderKey("Numpad2", "2")}
      {renderKey("Numpad3", "3")}
      {renderKey("NumpadEnter", "Ent", "row-span-2")}

      {/* Row 5: 0 (spans 2 cols), . */}
      {renderKey("Numpad0", "0", "col-span-2")}
      {renderKey("NumpadDecimal", ".")}
    </div>
  );
}
