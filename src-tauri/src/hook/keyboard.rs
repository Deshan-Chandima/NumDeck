use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{mpsc, OnceLock};
use std::thread;

#[cfg(windows)]
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows::Win32::System::Threading::GetCurrentThreadId;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_ADD, VK_CLEAR, VK_DECIMAL, VK_DELETE, VK_DIVIDE, VK_DOWN, VK_END, VK_HOME,
    VK_INSERT, VK_LEFT, VK_MULTIPLY, VK_NEXT, VK_NUMLOCK, VK_NUMPAD0, VK_NUMPAD1, VK_NUMPAD2,
    VK_NUMPAD3, VK_NUMPAD4, VK_NUMPAD5, VK_NUMPAD6, VK_NUMPAD7, VK_NUMPAD8, VK_NUMPAD9, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SUBTRACT, VK_UP,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckTriggerMode {
    NumlockOn,
    NumlockOff,
}

impl DeckTriggerMode {
    fn to_u8(self) -> u8 {
        match self {
            DeckTriggerMode::NumlockOn => 0,
            DeckTriggerMode::NumlockOff => 1,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => DeckTriggerMode::NumlockOff,
            _ => DeckTriggerMode::NumlockOn,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NumpadKey {
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadDecimal,
    NumpadDivide,
    NumpadMultiply,
    NumpadEnter,
    NumpadAdd,
    NumpadSubtract,
}

impl NumpadKey {
    #[inline]
    pub fn bit_mask(self) -> u32 {
        1u32 << (self as u32)
    }

    #[inline]
    pub fn intercept_action(self) -> KeyInterceptAction {
        match self {
            NumpadKey::NumpadAdd => KeyInterceptAction::NextPage,
            NumpadKey::NumpadSubtract => KeyInterceptAction::PrevPage,
            _ => KeyInterceptAction::Trigger,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyInterceptAction {
    Trigger,
    NextPage,
    PrevPage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyInterceptEvent {
    pub key: NumpadKey,
    pub action: KeyInterceptAction,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HookStatus {
    pub running: bool,
    pub deck_mode_enabled: bool,
    pub trigger_mode: DeckTriggerMode,
    pub numlock_on: bool,
    pub is_deck_active: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum HookEvent {
    KeyPressed(KeyInterceptEvent),
    NumLockToggled,
}

/// Lock-free shared state read directly inside the WH_KEYBOARD_LL callback.
struct HookRuntimeState {
    running: AtomicBool,
    deck_mode_enabled: AtomicBool,
    numlock_on: AtomicBool,
    numlock_key_down: AtomicBool,
    trigger_mode: AtomicU8,
    swallowed_keys_mask: AtomicU32,
    hook_thread_id: AtomicU32,
}

impl HookRuntimeState {
    const fn new() -> Self {
        Self {
            running: AtomicBool::new(false),
            deck_mode_enabled: AtomicBool::new(true),
            numlock_on: AtomicBool::new(false),
            numlock_key_down: AtomicBool::new(false),
            trigger_mode: AtomicU8::new(0), // NumlockOn default
            swallowed_keys_mask: AtomicU32::new(0),
            hook_thread_id: AtomicU32::new(0),
        }
    }

    #[inline]
    fn trigger_mode(&self) -> DeckTriggerMode {
        DeckTriggerMode::from_u8(self.trigger_mode.load(Ordering::Relaxed))
    }

    #[inline]
    fn is_deck_active(&self) -> bool {
        if !self.deck_mode_enabled.load(Ordering::Relaxed) {
            return false;
        }
        let numlock_on = self.numlock_on.load(Ordering::Relaxed);
        match self.trigger_mode() {
            DeckTriggerMode::NumlockOn => numlock_on,
            DeckTriggerMode::NumlockOff => !numlock_on,
        }
    }
}

static RUNTIME: HookRuntimeState = HookRuntimeState::new();
static EVENT_TX: OnceLock<mpsc::Sender<HookEvent>> = OnceLock::new();

/// Queries the live Windows kernel NumLock toggle state using a fresh one-shot
/// thread so it is never affected by stale Win32 thread-local key-state tables.
#[cfg(windows)]
pub fn query_live_os_numlock_on() -> bool {
    thread::spawn(|| unsafe { (GetKeyState(VK_NUMLOCK.0 as i32) & 0x0001) != 0 })
        .join()
        .unwrap_or_else(|_| unsafe { (GetKeyState(VK_NUMLOCK.0 as i32) & 0x0001) != 0 })
}

#[cfg(not(windows))]
pub fn query_live_os_numlock_on() -> bool {
    false
}

#[inline]
pub fn is_numlock_on() -> bool {
    RUNTIME.numlock_on.load(Ordering::Relaxed)
}

/// Maps a Windows virtual-key code + hardware scan code + extended flag to a
/// physical Numpad key.
///
/// Correctly distinguishes physical Numpad keys from the dedicated navigation
/// cluster when NumLock is OFF, distinguishes Numpad Enter from main Enter
/// using `LLKHF_EXTENDED`, and falls back to PC/AT scan codes for external USB
/// keyboards.
#[cfg(windows)]
#[inline]
fn map_numpad_key(vk_code: u32, scan_code: u32, is_extended: bool) -> Option<NumpadKey> {
    let vk = vk_code as u16;
    match vk {
        x if x == VK_NUMPAD0.0 => Some(NumpadKey::Numpad0),
        x if x == VK_NUMPAD1.0 => Some(NumpadKey::Numpad1),
        x if x == VK_NUMPAD2.0 => Some(NumpadKey::Numpad2),
        x if x == VK_NUMPAD3.0 => Some(NumpadKey::Numpad3),
        x if x == VK_NUMPAD4.0 => Some(NumpadKey::Numpad4),
        x if x == VK_NUMPAD5.0 => Some(NumpadKey::Numpad5),
        x if x == VK_NUMPAD6.0 => Some(NumpadKey::Numpad6),
        x if x == VK_NUMPAD7.0 => Some(NumpadKey::Numpad7),
        x if x == VK_NUMPAD8.0 => Some(NumpadKey::Numpad8),
        x if x == VK_NUMPAD9.0 => Some(NumpadKey::Numpad9),
        x if x == VK_DECIMAL.0 => Some(NumpadKey::NumpadDecimal),
        x if x == VK_DIVIDE.0 => Some(NumpadKey::NumpadDivide),
        x if x == VK_MULTIPLY.0 => Some(NumpadKey::NumpadMultiply),
        x if x == VK_ADD.0 => Some(NumpadKey::NumpadAdd),
        x if x == VK_SUBTRACT.0 => Some(NumpadKey::NumpadSubtract),
        // Numpad Enter has LLKHF_EXTENDED set; main Enter does not.
        x if x == VK_RETURN.0 && is_extended => Some(NumpadKey::NumpadEnter),
        // When NumLock is OFF, physical Numpad 0-9 and '.' emit navigation VKs
        // WITHOUT LLKHF_EXTENDED (dedicated nav cluster keys set LLKHF_EXTENDED).
        x if !is_extended && x == VK_INSERT.0 => Some(NumpadKey::Numpad0),
        x if !is_extended && x == VK_END.0 => Some(NumpadKey::Numpad1),
        x if !is_extended && x == VK_DOWN.0 => Some(NumpadKey::Numpad2),
        x if !is_extended && x == VK_NEXT.0 => Some(NumpadKey::Numpad3),
        x if !is_extended && x == VK_LEFT.0 => Some(NumpadKey::Numpad4),
        x if !is_extended && x == VK_CLEAR.0 => Some(NumpadKey::Numpad5),
        x if !is_extended && x == VK_RIGHT.0 => Some(NumpadKey::Numpad6),
        x if !is_extended && x == VK_HOME.0 => Some(NumpadKey::Numpad7),
        x if !is_extended && x == VK_UP.0 => Some(NumpadKey::Numpad8),
        x if !is_extended && x == VK_PRIOR.0 => Some(NumpadKey::Numpad9),
        x if !is_extended && x == VK_DELETE.0 => Some(NumpadKey::NumpadDecimal),
        // Hardware scan-code fallbacks for non-standard external USB keyboards.
        _ => match (scan_code, is_extended) {
            (0x4E, false) => Some(NumpadKey::NumpadAdd),
            (0x4A, false) => Some(NumpadKey::NumpadSubtract),
            (0x37, false) => Some(NumpadKey::NumpadMultiply),
            (0x35, true) => Some(NumpadKey::NumpadDivide),
            (0x1C, true) => Some(NumpadKey::NumpadEnter),
            _ => None,
        },
    }
}

#[cfg(windows)]
unsafe extern "system" fn keyboard_hook_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code == HC_ACTION as i32 {
        let kbd = &*(l_param.0 as *const KBDLLHOOKSTRUCT);
        let msg = w_param.0 as u32;
        let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        // Track NumLock toggles even if emitted by laptop EC/Fn drivers (LLKHF_INJECTED).
        if kbd.vkCode == VK_NUMLOCK.0 as u32 {
            if is_key_down {
                if !RUNTIME.numlock_key_down.swap(true, Ordering::SeqCst) {
                    RUNTIME.numlock_on.fetch_xor(true, Ordering::SeqCst);
                    if let Some(tx) = EVENT_TX.get() {
                        let _ = tx.send(HookEvent::NumLockToggled);
                    }
                }
            } else if is_key_up {
                RUNTIME.numlock_key_down.store(false, Ordering::SeqCst);
                if let Some(tx) = EVENT_TX.get() {
                    let _ = tx.send(HookEvent::NumLockToggled);
                }
            }
            return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
        }

        // Ignore synthetic keystrokes injected by SendInput (e.g. our own hotkey actions).
        let is_injected = (kbd.flags.0 & LLKHF_INJECTED.0) != 0;
        if !is_injected {
            let is_extended = (kbd.flags.0 & LLKHF_EXTENDED.0) != 0;

            // Self-heal NumLock state whenever a physical Numpad digit/nav VK
            // directly proves the hardware toggle state.
            let vk = kbd.vkCode as u16;
            let inferred_numlock = if (vk >= VK_NUMPAD0.0 && vk <= VK_NUMPAD9.0)
                || vk == VK_DECIMAL.0
            {
                Some(true)
            } else if !is_extended
                && (vk == VK_INSERT.0
                    || vk == VK_END.0
                    || vk == VK_DOWN.0
                    || vk == VK_NEXT.0
                    || vk == VK_LEFT.0
                    || vk == VK_CLEAR.0
                    || vk == VK_RIGHT.0
                    || vk == VK_HOME.0
                    || vk == VK_UP.0
                    || vk == VK_PRIOR.0
                    || vk == VK_DELETE.0)
            {
                Some(false)
            } else {
                None
            };
            if let Some(actual) = inferred_numlock {
                let prev = RUNTIME.numlock_on.swap(actual, Ordering::SeqCst);
                if prev != actual {
                    if let Some(tx) = EVENT_TX.get() {
                        let _ = tx.send(HookEvent::NumLockToggled);
                    }
                }
            }

            if let Some(numpad_key) = map_numpad_key(kbd.vkCode, kbd.scanCode, is_extended) {
                let bit = numpad_key.bit_mask();

                if is_key_down && RUNTIME.is_deck_active() {
                    // Only fire once per physical press (suppress OS auto-repeat spam).
                    let prev_mask = RUNTIME.swallowed_keys_mask.fetch_or(bit, Ordering::Relaxed);
                    if (prev_mask & bit) == 0 {
                        if let Some(tx) = EVENT_TX.get() {
                            let _ = tx.send(HookEvent::KeyPressed(KeyInterceptEvent {
                                key: numpad_key,
                                action: numpad_key.intercept_action(),
                            }));
                        }
                    }
                    // Swallow keystroke so active apps/games never receive it.
                    return LRESULT(1);
                }

                if is_key_up {
                    let prev_mask = RUNTIME
                        .swallowed_keys_mask
                        .fetch_and(!bit, Ordering::Relaxed);
                    // Swallow key-up if we swallowed the matching key-down or Deck Mode is active.
                    if (prev_mask & bit) != 0 || RUNTIME.is_deck_active() {
                        return LRESULT(1);
                    }
                }
            }
        }
    }

    CallNextHookEx(HHOOK::default(), n_code, w_param, l_param)
}

pub struct HookManager;

impl HookManager {
    pub fn start<F>(on_event: F) -> Result<Self, String>
    where
        F: Fn(HookEvent) + Send + 'static,
    {
        if RUNTIME.running.swap(true, Ordering::SeqCst) {
            return Ok(Self);
        }

        // Synchronously read true kernel NumLock state before returning so the
        // initial UI status never races ahead of hook thread initialization.
        RUNTIME
            .numlock_on
            .store(query_live_os_numlock_on(), Ordering::SeqCst);

        let (tx, rx) = mpsc::channel::<HookEvent>();
        let _ = EVENT_TX.set(tx);

        // Dedicated non-blocking dispatcher thread: keeps hook callback sub-microsecond.
        thread::Builder::new()
            .name("numdeck-event-dispatcher".into())
            .spawn(move || {
                while let Ok(event) = rx.recv() {
                    on_event(event);
                }
            })
            .map_err(|e| format!("Failed to spawn event dispatcher thread: {e}"))?;

        #[cfg(windows)]
        {
            thread::Builder::new()
                .name("numdeck-kb-hook".into())
                .spawn(move || unsafe {
                    let tid = GetCurrentThreadId();
                    RUNTIME.hook_thread_id.store(tid, Ordering::SeqCst);

                    let hmod = GetModuleHandleW(None).unwrap_or_default();
                    let hook = match SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(keyboard_hook_proc),
                        hmod,
                        0,
                    ) {
                        Ok(h) => h,
                        Err(err) => {
                            eprintln!("NumDeck: SetWindowsHookExW failed: {err}");
                            RUNTIME.running.store(false, Ordering::SeqCst);
                            return;
                        }
                    };

                    // Standard Win32 message pump required for WH_KEYBOARD_LL callbacks.
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    let _ = UnhookWindowsHookEx(hook);
                    RUNTIME.hook_thread_id.store(0, Ordering::SeqCst);
                    RUNTIME.running.store(false, Ordering::SeqCst);
                })
                .map_err(|e| format!("Failed to spawn keyboard hook thread: {e}"))?;
        }

        Ok(Self)
    }

    pub fn stop(&self) {
        #[cfg(windows)]
        {
            let tid = RUNTIME.hook_thread_id.load(Ordering::SeqCst);
            if tid != 0 {
                unsafe {
                    let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
                }
            }
        }
        RUNTIME.running.store(false, Ordering::SeqCst);
    }

    pub fn set_trigger_mode(&self, mode: DeckTriggerMode) -> HookStatus {
        RUNTIME.trigger_mode.store(mode.to_u8(), Ordering::Relaxed);
        self.status()
    }

    pub fn set_deck_mode_enabled(&self, enabled: bool) -> HookStatus {
        RUNTIME.deck_mode_enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            RUNTIME.swallowed_keys_mask.store(0, Ordering::Relaxed);
        }
        self.status()
    }

    pub fn toggle_deck_mode(&self) -> HookStatus {
        let prev = RUNTIME.deck_mode_enabled.load(Ordering::Relaxed);
        self.set_deck_mode_enabled(!prev)
    }

    pub fn sync_numlock(&self) -> HookStatus {
        let live = query_live_os_numlock_on();
        RUNTIME.numlock_on.store(live, Ordering::SeqCst);
        self.status()
    }

    pub fn status(&self) -> HookStatus {
        HookStatus {
            running: RUNTIME.running.load(Ordering::Relaxed),
            deck_mode_enabled: RUNTIME.deck_mode_enabled.load(Ordering::Relaxed),
            trigger_mode: RUNTIME.trigger_mode(),
            numlock_on: is_numlock_on(),
            is_deck_active: RUNTIME.is_deck_active(),
        }
    }
}

impl Drop for HookManager {
    fn drop(&mut self) {
        self.stop();
    }
}
