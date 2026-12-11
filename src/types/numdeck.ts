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
