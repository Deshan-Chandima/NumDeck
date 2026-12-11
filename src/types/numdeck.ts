export type DeckTriggerMode = "numlock_on" | "numlock_off";

export type NumpadKey =
  | "Numpad0"
  | "Numpad1"
  | "Numpad2"
  | "Numpad3"
  | "Numpad4"
  | "Numpad5"
  | "Numpad6"
  | "Numpad7"
  | "Numpad8"
  | "Numpad9"
  | "NumpadDecimal"
  | "NumpadDivide"
  | "NumpadMultiply"
  | "NumpadEnter"
  | "NumpadAdd"
  | "NumpadSubtract";

export interface HookStatus {
  running: boolean;
  deck_mode_enabled: boolean;
  trigger_mode: DeckTriggerMode;
  numlock_on: boolean;
  is_deck_active: boolean;
}

export interface KeyInterceptEvent {
  key: NumpadKey;
  action: "trigger" | "next_page" | "prev_page";
}

export interface PageChangedEvent {
  index: number;
  name: string;
}

export interface ActionFeedbackEvent {
  key: NumpadKey;
  label: string;
  ok: boolean;
  message: string;
}

export type ActionConfig =
  | { type: "sound"; path: string; volume: number }
  | { type: "app"; target: string; args?: string | null }
  | { type: "script"; command: string; working_dir?: string | null }
  | { type: "hotkey"; keys: string };

export interface ButtonConfig {
  key: NumpadKey;
  label: string;
  icon: string;
  color: string;
  action: ActionConfig;
}

export interface DeckPage {
  id: string;
  name: string;
  buttons: Partial<Record<NumpadKey, ButtonConfig>>;
}

export interface AppSettings {
  trigger_mode: DeckTriggerMode;
  primary_audio_device: string | null;
  secondary_audio_device: string | null;
  autostart: boolean;
  notifications_enabled: boolean;
}

export interface AppConfig {
  version: number;
  active_page_index: number;
  settings: AppSettings;
  pages: DeckPage[];
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
}

export interface InstalledAppInfo {
  name: string;
  path: string;
  args?: string | null;
}
