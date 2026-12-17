<div align="center">

<p>
  <a href="README.md">🇧🇷 Português</a> &nbsp;|&nbsp; <strong>🇺🇸 English</strong>
</p>

<br />

<img src="assets/app.png" alt="Dynamic Island Rust" width="112" height="112" />

# Dynamic Island for Windows — Rust Edition

**A floating _Liquid Glass_ quick-control pill for Windows, written in native Rust — live media controls, synced lyrics, dynamic local weather, download/extraction progress, notifications, and 56 themes.**

<p>
  <img src="docs/badges/rust.svg" alt="100% Rust" />
  &nbsp;
  <img src="docs/badges/windows.svg" alt="Windows 10/11" />
  &nbsp;
  <img src="docs/badges/liquid-glass.svg" alt="Liquid Glass" />
  &nbsp;
  <img src="docs/badges/fps.svg" alt="60-120 FPS" />
</p>

<br />

<p>
  <a href="https://github.com/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest/download/DynamicIslandRust-Setup.exe">
    <img src="docs/badges/download-cta-en.svg" alt="Download Rust Installer" />
  </a>
</p>

<sub>Also available as a <a href="https://github.com/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest/download/dynamic-island-rust.exe">portable executable (.EXE, no install required)</a> • Zero .NET or Electron dependencies</sub>

<br /><br />

</div>

---

## ✨ Visuals &amp; Experience

<div align="center">

### Compact Top-Bar Modes (App &amp; Desktop)
<table>
  <tr>
    <td align="center" width="50%">
      <strong>App Mode + Inline Lyrics + Weather &amp; Clock</strong><br /><br />
      <img src="docs/screenshots/compact-lyrics.png" alt="App Mode with Lyrics, Weather & Clock" width="100%" />
    </td>
    <td align="center" width="50%">
      <strong>Desktop Mode</strong><br /><br />
      <img src="docs/screenshots/desktop-mode.png" alt="Desktop Mode" width="100%" />
    </td>
  </tr>
</table>

<br />

### Expanded Control Center &amp; Synced Lyrics
<img src="docs/screenshots/expanded-player.png" alt="Expanded Player with Synced Lyrics" width="520" />

<br /><br />

### Download &amp; Extraction Progress (Real App Icon)
<table>
  <tr>
    <td align="center" width="50%">
      <strong>Progress Bar with Official App Icon</strong><br /><br />
      <img src="docs/screenshots/transfer-bar.png" alt="Steam Download Progress Bar with Icon" width="100%" />
    </td>
    <td align="center" width="50%">
      <strong>"In Pill" Inline Style</strong><br /><br />
      <img src="docs/screenshots/transfer-inline.png" alt="Inline Transfer Progress inside Normal Pill" width="100%" />
    </td>
  </tr>
</table>

<br />

### Live Windows Notifications
<img src="docs/screenshots/notification-popup.png" alt="Windows Notification in Dynamic Island" width="460" />

<br /><br />

### Draggable Settings &amp; 56 Themes Across 5 Categories
<table>
  <tr>
    <td align="center" width="50%">
      <strong>General Tab</strong><br /><br />
      <img src="docs/screenshots/settings-general.png" alt="Settings - General Tab" width="95%" />
    </td>
    <td align="center" width="50%">
      <strong>Themes Tab (56 Themes)</strong><br /><br />
      <img src="docs/screenshots/settings-themes.png" alt="Settings - Themes Tab" width="95%" />
    </td>
  </tr>
</table>

</div>

---

## 📦 Installation

Choose whichever format you prefer from the [Releases](https://github.com/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest) page:

1. **Native Installer (`DynamicIslandRust-Setup.exe`) — Recommended**
   - Choose your **language** (*English*, *Português (BR)*, or *Español*) directly inside the installer.
   - Toggle **Start with Windows**, **Desktop Shortcut**, **Add to Start Menu**, and **Launch when finished** before installing.
   - Automatically detects existing installations for one-click **Update** or clean **Uninstall**.
2. **Portable Executable (`dynamic-island-rust.exe`)**
   - Single standalone binary (~4.3 MB). Run it directly with no installation required.

---

## 📖 User Manual &amp; Feature Guide

### 1. Pill Modes (Smart Always-on-Top Overlay)
Dynamic Island floats smoothly at the top center of your display with **60–120 FPS** spring physics, staying above other apps without stealing window focus:
- **App Mode (Compact):** activates automatically whenever an app or browser is in the foreground, keeping a sleek minimal footprint.
- **Desktop Mode:** automatically expands slightly when viewing the Desktop (or clicking `🖥`), showing larger album art, artist, clock, weather, and a quick Play/Pause button.
- **Expanded Control Center:** **hover or click** the pill to expand the full media player, volume slider, synced lyrics, and quick action buttons.
- **Manual Mode Override:** click **`Auto • App / Desk`** in the expanded header to cycle between **Auto**, **Desktop**, and **App Mode**. Click **📌 (Pin)** to lock the expanded view open.

### 2. Universal Media Player &amp; Master Volume
- Powered natively by **Windows SMTC** — automatically integrates with **YouTube Music** (Brave, Chrome, Edge, Firefox), **Spotify**, **Apple Music**, **VLC**, and other Windows media apps.
- Includes **Previous / Play-Pause / Next**, live synced timeline bar, and **master volume slider + mute toggle** connected directly to Windows Core Audio.

### 3. Synced Lyrics (No Browser Extension Needed)
- Click **`♪ Lyrics`** in the expanded view to enable real-time synced lyrics via **LRCLIB** — **no browser extension required**.
- Features **smooth dual-layer transitions** (vertical glide + gentle blur cross-fade) on the active line, upcoming line (expanded view), compact App Mode, and Desktop Mode.

### 4. Windows Notifications
- Reacts to live Windows notifications, expanding smoothly to show the **app icon and name**, title, and message body before returning to normal.
- Each notification is shown **once only** (no duplicate replays).
- Click the notification or `✕` to dismiss immediately.
- Customize how long notifications stay visible (`2s` to `15s`, default `4s`) under **Settings → General → Notification display duration**.

### 5. Download &amp; Extraction Progress
Automatically detects active transfers from **Steam**, **WinRAR**, **7-Zip**, **Windows Explorer**, **Epic Games**, **qBittorrent**, **IDM**, and **FDM**, displaying the **official app icon** and live percentage:
- **3 Display Styles** (*Settings → General*):
  - **Standard:** full progress card with app icon, item name, action (*Downloading / Extracting / Installing*), and progress bar.
  - **Smaller bar:** slim, compact progress bar with icon and percentage.
  - **In pill:** keeps the regular pill slightly wider with a clean inline `App 45%` indicator.
- **Display Frequency** (available for *Standard* and *Smaller bar*):
  - **Always:** keeps progress visible continuously while active.
  - **At intervals:** pops up the progress bar periodically and smoothly returns to the normal pill — configure both the **interval (`10s`–`120s`)** and **visible duration (`3s`–`20s`)**.

### 6. Dynamic Local Weather &amp; Clock
- **Local Weather:** toggle on in *Settings → General* to display live local weather icon and temperature next to the clock (automatic geolocation + Open-Meteo, no API key needed).
- **Clock in App Mode:** optional toggle to show the current time in the compact App Mode pill as well.

### 7. Click-Through (Intangible) Mode &amp; System Tray (`^`)
- Gaming or working near the top of the screen? Click **`↖` (Click-Through Mode)** in the expanded header — the pill stays visible, while all mouse clicks pass straight through to the app behind it.
- The Dynamic Island icon is **always available in the Windows system tray (`^`)**. Click it anytime to:
  - **Toggle Click-Through Mode**
  - **Open Settings** (draggable customization window)
  - **Exit**

### 8. Customization &amp; 56 Themes
Drag the **Settings** window anywhere by its top header and customize live:
- **Adjustable Glass Opacity** from **10% (Crystal)** to **95% (Frosted)**.
- **Multi-language UI:** *English*, *Português (BR)*, and *Español*.
- **Themes Tab — 56 curated themes across 5 categories:**
  - **Translucent (9):** *Liquid Glass*, *Cristal Gelo*, *Prisma Névoa*, *Vidro Rosé*, *Vidro Âmbar*, *Titanium*, *Vidro Jade*, *Velvet Violet*, *Arctic Frost*
  - **Gradients (12):** *Aurora*, *Sunset*, *Oceanic*, *Cyberpunk*, *Sakura*, *Gold Noir*, *Nebula*, *Forest Mist*, *Lava Ember*, *Vaporwave*, *Cyber Void*, *Northern Mint*
  - **Solid Colors (6):** *Obsidian*, *Midnight*, *Slate*, *Crimson*, *Emerald*, *Royal Indigo*
  - **Matte Colors (11):** *Carvão*, *Grafite*, *Marinho*, *Oliva*, *Terracota*, *Ameixa*, *Areia*, *Cacau*, *Índigo*, *Bordô*, *Porcelana* (velvety flat low-gloss finish with zero glare)
  - **Color Schemes (18):** *Dracula*, *Catppuccin*, *Tokyo Night*, *Nord*, *Gruvbox*, *Synthwave*, *Monokai Pro*, *Rosé Pine*, *One Dark*, *Matcha*, *Solarized*, *Cyber Lime*, *Kanagawa*, *Everforest*, *Poimandres*, *Vesper*, *Oxocarbon*, *Ayu Mirage* (full-palette themes styling background, rim, lyrics, progress bar, and equalizer)

---

<div align="center">
  <sub>Dynamic Island for Windows • Rust Edition • Co-authored-by Antigravity</sub>
</div>
