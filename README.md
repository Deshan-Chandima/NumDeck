# NumDeck

**NumDeck** is a lightweight, zero-lag Virtual Stream Deck, Dual-Output Soundboard, and Silent Script/App Launcher for Windows 11 built with **Rust + Tauri v2 + React + Tailwind CSS**.

## Key Features
- **Zero-Lag Global Numpad Hook (`WH_KEYBOARD_LL`):** Dedicated Win32 message-pump thread with lock-free atomic state. Supports both `NumLock ON` and `NumLock OFF` trigger modes (distinguishing physical Numpad keys via `LLKHF_EXTENDED`), swallows keystrokes in Deck Mode, and uses `Numpad +` / `Numpad -` to cycle pages.
- **4 Action Types:**
  - **Sound:** Play local `.mp3`, `.wav`, or `.ogg` files with 0–100% per-button volume and a global **Stop All Sounds** trigger.
  - **App / URL:** Launch `.exe`, `.lnk` shortcuts, or URLs in the default browser.
  - **Silent Script:** Execute `.ps1`, `.bat`, `.cmd`, `.py`, or inline CLI commands silently using Windows `CREATE_NO_WINDOW`.
  - **Global Hotkey:** Simulate key combinations (e.g., `Ctrl+Shift+M`, `MediaPlayPause`, `VolumeMute`) via Win32 `SendInput` without re-triggering the hook.
- **Dual-Output Soundboard Routing (`rodio` / `cpal`):** Play sounds simultaneously to your headset (**Primary**) and a virtual cable like `CABLE Input (VB-Audio Virtual Cable)` (**Secondary**) using synchronized playback threads.
- **Ultra-Low RAM Background Architecture (<15 MB target):** Closing the Settings UI **destroys** the WebView2 window to free RAM while keeping the Rust hook, audio engine, and System Tray alive. Launching at Windows startup (`--minimized`) boots straight to the tray.
- **Zero-Admin `%APPDATA%` Persistence:** Profiles, pages, and settings are atomically saved in `%APPDATA%\com.numdeck.app\config.json`.

## Prerequisites (Windows Build)
1. **Node.js** (v20+)
2. **Rust** (`rustup` stable MSVC toolchain):
   ```powershell
   winget install --id Rustlang.Rustup -e
   ```
3. **Visual Studio C++ Build Tools** (Desktop development with C++)

## Development
```powershell
npm install
npm run tauri dev
```

## Building Windows Installers (`.exe` NSIS & `.msi`)
Run the following command from the project root:
```powershell
npm run tauri build
```

Generated installers will be located at:
- **NSIS Installer (`.exe`, per-user, no admin required):**
  `src-tauri/target/release/bundle/nsis/NumDeck_1.0.0_x64-setup.exe`
- **MSI Installer (`.msi`):**
  `src-tauri/target/release/bundle/msi/NumDeck_1.0.0_x64_en-US.msi`
