<div align="center">

<br />

<img src="assets/app.png" alt="Dynamic Island Rust" width="112" height="112" />

# Dynamic Island for Windows — Rust Edition

**Uma pílula flutuante com efeito _Liquid Glass_ para o Windows, escrita em Rust nativo — controle rápido de mídia, letras sincronizadas, clima dinâmico, downloads/extrações e notificações.**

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
  <a href="https://github.com/RinaudHz/dynamic-island-rust/releases/latest/download/DynamicIslandRust-Setup.exe">
    <img src="docs/badges/download-cta.svg" alt="Baixar Dynamic Island Rust" />
  </a>
</p>

<br />

</div>

---

## ✨ Visual & Experiência

<div align="center">

### Modos Compactos no Topo
<table>
  <tr>
    <td align="center" width="44%">
      <strong>Modo Aplicativo (Compacto)</strong><br /><br />
      <img src="docs/screenshots/compact-pill.png" alt="Modo Compacto no Topo" width="240" />
    </td>
    <td align="center" width="56%">
      <strong>Modo Aplicativo + Letra Inline</strong><br /><br />
      <img src="docs/screenshots/compact-lyrics.png" alt="Modo Compacto com Letra Sincronizada" width="380" />
    </td>
  </tr>
</table>

<br />

### Modo Área de Trabalho
<img src="docs/screenshots/desktop-mode.png" alt="Modo Área de Trabalho" width="460" />

<br /><br />

<table>
  <tr>
    <td align="center" width="50%">
      <strong>Central de Controle &amp; Player Expandido</strong><br /><br />
      <img src="docs/screenshots/expanded-player.png" alt="Player Expandido" width="100%" />
    </td>
    <td align="center" width="50%">
      <strong>Letras Sincronizadas (LRCLIB)</strong><br /><br />
      <img src="docs/screenshots/synced-lyrics.png" alt="Letras Sincronizadas" width="100%" />
    </td>
  </tr>
</table>

<br />

### Reação Automática a Notificações do Windows
<img src="docs/screenshots/notification-popup.png" alt="Notificação no Dynamic Island" width="440" />

</div>

---

## 🚀 Tudo Integrado em Rust Nativo

| Recurso | Implementação em Rust |
| :--- | :--- |
| 🦀 **Binário Único Ultraleve** | Compilado em Rust (`LTO + opt-level="s"`), sem precisar de `.NET` nem Electron — usa apenas o WebView2 nativo do Windows. |
| 🪟 **Sobreposição & Click-Through Dinâmico** | Win32 `WS_EX_TOPMOST`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE` e `WS_EX_TRANSPARENT` automático fora da pílula + **Modo Sem Clique** controlável pela bandeja (`^`). |
| 🎵 **Player Universal (WinRT SMTC)** | Integração direta via crate `windows::Media::Control` com YouTube Music (Brave/Chrome/Edge/Firefox), Spotify, Apple Music e controle de volume nativo via **Core Audio COM**. |
| ♪ **Letras Sincronizadas (LRCLIB)** | Cliente HTTP nativo (`ureq`) com cache em memória, parser LRC e transições suaves em dupla camada. |
| 🔔 **Notificações em Tempo Real** | Leitura direta do `wpndatabase.db-wal` com exibição única (sem repetições), ícone do app e retorno automático em 4 segundos. |
| ⛅ **Clima Dinâmico & Relógio** | Geolocalização automática + previsão em tempo real via **Open-Meteo** ao lado do relógio, com opção de relógio também no Modo Aplicativo. |
| ⬇️ **Downloads & Extrações (3 estilos)** | Monitoramento nativo da **Steam** (`appmanifest_*.acf`), **WinRAR**, **7-Zip**, **Explorer**, **Epic Games** e **qBittorrent**, nos estilos **Padrão**, **Barra menor** ou **Na pílula**. |
| 🌐 **Configurações & Multi-idioma** | Ícone fixo na bandeja (`^`) com menu para abrir **Configurações** (translucidez em `%`, **Português (BR)**, **English**, **Español** e iniciar junto com o Windows). |

---

## 🏗️ Arquitetura Rust

```text
dynamic-rust/
├── assets/
│   ├── app.ico                  # Ícone Windows multi-resolução
│   └── app.png                  # Ícone da bandeja e documentação
├── src/
│   ├── main.rs                  # Loop de eventos tao + wry + tray-icon
│   └── services/
│       ├── media.rs             # WinRT SMTC (mídia e capa do álbum)
│       ├── audio.rs             # Core Audio COM (volume e mudo)
│       ├── overlay.rs           # Win32 Topmost, Click-Through e Modo Desktop/App
│       ├── lyrics.rs            # LRCLIB synced lyrics + parser LRC
│       ├── weather.rs           # Open-Meteo clima local dinâmico
│       ├── notifications.rs     # Monitor wpndatabase.db-wal (exibição única)
│       ├── transfers.rs         # Monitor Steam / WinRAR / 7-Zip / Explorer
│       └── settings.rs          # Persistência JSON + Registro Run do Windows
├── ui/
│   ├── island.html              # Interface Liquid Glass embutida (60-120 fps)
│   └── settings.html            # Janela centralizada de Configurações
├── build.rs                     # Embute assets/app.ico no executável
└── Cargo.toml
```

---

<div align="center">
  <sub>Dynamic Island for Windows • Rust Edition • Co-authored-by Antigravity</sub>
</div>
