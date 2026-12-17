<div align="center">

<p>
  <strong>🇧🇷 Português</strong> &nbsp;|&nbsp; <a href="README.en.md">🇺🇸 English</a>
</p>

<br />

<img src="assets/app.png" alt="Dynamic Island Rust" width="112" height="112" />

# Dynamic Island for Windows — Rust Edition

**Uma pílula flutuante com efeito _Liquid Glass_ para o Windows, escrita em Rust nativo — controle rápido de mídia, letras sincronizadas, clima dinâmico, downloads/extrações, notificações e 56 temas.**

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
    <img src="docs/badges/download-cta.svg" alt="Baixar Instalador Rust" />
  </a>
</p>

<sub>Também disponível em <a href="https://github.com/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest/download/dynamic-island-rust.exe">versão portátil (.EXE sem instalação)</a> • Zero dependências de .NET ou Electron</sub>

<br /><br />

</div>

---

## ✨ Visual & Experiência

<div align="center">

### Modos Compactos no Topo (App & Área de Trabalho)
<table>
  <tr>
    <td align="center" width="50%">
      <strong>Modo Aplicativo + Letra Inline + Clima &amp; Hora</strong><br /><br />
      <img src="docs/screenshots/compact-lyrics.png" alt="Modo Aplicativo com Letra, Clima e Relógio" width="100%" />
    </td>
    <td align="center" width="50%">
      <strong>Modo Área de Trabalho</strong><br /><br />
      <img src="docs/screenshots/desktop-mode.png" alt="Modo Área de Trabalho" width="100%" />
    </td>
  </tr>
</table>

<br />

### Central de Controle Expandida &amp; Letras Sincronizadas
<img src="docs/screenshots/expanded-player.png" alt="Player Expandido com Letras Sincronizadas" width="520" />

<br /><br />

### Progresso de Downloads &amp; Extrações (Ícone Real do App)
<table>
  <tr>
    <td align="center" width="50%">
      <strong>Barra de Progresso com Ícone do App</strong><br /><br />
      <img src="docs/screenshots/transfer-bar.png" alt="Progresso de Download da Steam com Ícone" width="100%" />
    </td>
    <td align="center" width="50%">
      <strong>Estilo "Na pílula" (Inline)</strong><br /><br />
      <img src="docs/screenshots/transfer-inline.png" alt="Progresso Inline na Pílula Normal" width="100%" />
    </td>
  </tr>
</table>

<br />

### Notificações do Windows em Tempo Real
<img src="docs/screenshots/notification-popup.png" alt="Notificação do Windows no Dynamic Island" width="460" />

<br /><br />

### Configurações Arrastáveis &amp; 56 Temas em 5 Categorias
<table>
  <tr>
    <td align="center" width="50%">
      <strong>Aba Geral</strong><br /><br />
      <img src="docs/screenshots/settings-general.png" alt="Configurações - Aba Geral" width="95%" />
    </td>
    <td align="center" width="50%">
      <strong>Aba Temas (56 Temas)</strong><br /><br />
      <img src="docs/screenshots/settings-themes.png" alt="Configurações - Aba Temas" width="95%" />
    </td>
  </tr>
</table>

</div>

---

## 📦 Instalação

Você pode usar o Dynamic Island de duas formas (ambas disponíveis na aba [Releases](https://github.com/RinaudHz/Dynamic-island-in-rust-for-Windows/releases/latest)):

1. **Instalador Nativo (`DynamicIslandRust-Setup.exe`) — Recomendado**
   - Permite escolher o **idioma** (*Português (BR)*, *English* ou *Español*) já durante a instalação.
   - Permite marcar se deseja **Iniciar junto com o Windows**, criar **Atalho na Área de Trabalho**, **Adicionar ao Menu Iniciar** e **Abrir ao concluir**.
   - Detecta automaticamente versões anteriores para **Atualizar** ou **Desinstalar** completamente.
2. **Versão Portátil (`dynamic-island-rust.exe`)**
   - Executável único (~4,3 MB). Basta abrir e usar sem instalar nada.

---

## 📖 Manual de Uso &amp; Explicação dos Recursos

### 1. Modos da Pílula (Sobreposição Inteligente)
O Dynamic Island fica sempre visível no topo central da tela, sobrepondo janelas e aplicativos com física de mola em **60–120 FPS**, sem roubar o foco do que você está fazendo:
- **Modo Aplicativo (Compacto):** ativa automaticamente quando você está usando qualquer programa ou navegador — ocupa o mínimo de espaço no topo.
- **Modo Área de Trabalho:** ao ir para o Desktop (ou clicar em `🖥`), a pílula se expande suavemente exibindo capa maior, artista, relógio, clima e botão rápido de Play/Pause.
- **Central Expandida:** basta **passar o mouse ou clicar** na pílula para abrir o player completo, controles de volume, letras e atalhos rápidos.
- **Alternância manual:** no topo do modo expandido, clique no botão **`Auto • App / Desk`** para alternar entre **Automático**, **Sempre Área de Trabalho** ou **Sempre Modo App**. Use o botão **📌 (Fixar)** para manter o painel expandido travado aberto.

### 2. Player Universal &amp; Volume do Sistema
- Integração nativa com o **Windows SMTC** — funciona automaticamente com **YouTube Music** (Brave, Chrome, Edge, Firefox), **Spotify**, **Apple Music**, **VLC** e qualquer mídia do Windows.
- Controles de **Anterior / Play-Pause / Próxima**, barra de progresso sincronizada e **slider de volume + mudo** integrados diretamente ao áudio principal do Windows.

### 3. Letras Sincronizadas (Sem Extensão)
- Clique em **`♪ Letra`** no modo expandido para ativar as letras sincronizadas em tempo real via **LRCLIB** — **não precisa instalar nenhuma extensão no navegador**.
- As letras aparecem com **transições suaves em dupla camada** (deslize vertical + desfoque suave) na linha atual, na próxima linha (modo expandido), no Modo Aplicativo e no Modo Área de Trabalho.

### 4. Notificações do Windows
- Detecta notificações do sistema em tempo real, expande suavemente exibindo o **ícone e nome do aplicativo**, título e mensagem, e volta ao normal automaticamente após o tempo configurado.
- Cada notificação é exibida **apenas uma vez** (sem repetições).
- Clique na notificação ou no botão `✕` para dispensar imediatamente.
- Em **Configurações → Geral → Tempo da notificação na tela**, escolha entre **`2s` e `15s`** (padrão `4s`).

### 5. Progresso de Downloads &amp; Extrações
Monitora automaticamente **Steam**, **WinRAR**, **7-Zip**, **Windows Explorer**, **Epic Games**, **qBittorrent**, **IDM** e **FDM**, exibindo o **ícone oficial do aplicativo** e a porcentagem em tempo real:
- **3 estilos visuais** em *Configurações → Geral*:
  - **Padrão:** cartão completo com ícone do app, nome do jogo/arquivo, ação (*Baixando / Extraindo / Instalando*) e barra de progresso.
  - **Barra menor:** versão compacta e discreta com ícone, nome e barra.
  - **Na pílula:** mantém a pílula normal um pouco mais comprida mostrando apenas `App 45%` inline.
- **Frequência de exibição** (disponível em *Padrão* e *Barra menor*):
  - **Sempre:** exibe o progresso 100% do tempo enquanto ativo.
  - **Em intervalos:** faz o progresso aparecer periodicamente e retornar suavemente à pílula normal — você escolhe tanto o **intervalo entre avisos (`10s`–`120s`)** quanto o **tempo visível na tela (`3s`–`20s`)**.

### 6. Clima Dinâmico &amp; Relógio
- **Clima local:** ative em *Configurações → Geral* para exibir o ícone do clima e a temperatura da sua região em tempo real ao lado do horário (via geolocalização + Open-Meteo, sem precisar de chave de API).
- **Relógio no Modo App:** opção dedicada para exibir a hora atual também na pílula compacta.

### 7. Modo Sem Clique (Intangível) &amp; Bandeja do Sistema (`^`)
- Para jogar ou trabalhar sem risco de clicar sem querer na pílula, clique no botão **`↖` (Modo Sem Clique)** no painel expandido — a pílula continua visível no topo, mas todos os cliques atravessam direto para o app atrás dela.
- O ícone do Dynamic Island fica **sempre presente na bandeja do sistema (`^`)** ao lado do relógio do Windows. Clique nele a qualquer momento para:
  - **Ativar / Desativar Modo Sem Clique**
  - **Configurações** (abre a janela personalizável e arrastável)
  - **Sair**

### 8. Personalização &amp; 56 Temas
A janela de **Configurações** pode ser arrastada livremente pela barra superior e oferece:
- **Transparência ajustável** de **10% (Cristalino)** a **95% (Fosco)** em tempo real.
- **Multi-idioma:** *Português (BR)*, *English* e *Español*.
- **Aba Temas com 56 temas organizados em 5 categorias:**
  - **Translúcidos (9):** *Liquid Glass*, *Cristal Gelo*, *Prisma Névoa*, *Vidro Rosé*, *Vidro Âmbar*, *Titanium*, *Vidro Jade*, *Velvet Violet* e *Arctic Frost*
  - **Gradientes (12):** *Aurora*, *Sunset*, *Oceanic*, *Cyberpunk*, *Sakura*, *Gold Noir*, *Nebula*, *Forest Mist*, *Lava Ember*, *Vaporwave*, *Cyber Void* e *Northern Mint*
  - **Cores Sólidas (6):** *Obsidian*, *Midnight*, *Slate*, *Crimson*, *Emerald* e *Royal Indigo*
  - **Cores Foscas (11):** *Carvão*, *Grafite*, *Marinho*, *Oliva*, *Terracota*, *Ameixa*, *Areia*, *Cacau*, *Índigo*, *Bordô* e *Porcelana* (acabamento fosco aveludado sem brilho especular)
  - **Esquemas de Cores (18):** *Dracula*, *Catppuccin*, *Tokyo Night*, *Nord*, *Gruvbox*, *Synthwave*, *Monokai Pro*, *Rosé Pine*, *One Dark*, *Matcha*, *Solarized*, *Cyber Lime*, *Kanagawa*, *Everforest*, *Poimandres*, *Vesper*, *Oxocarbon* e *Ayu Mirage* (aplicam a paleta completa no fundo, borda, letras, progresso e equalizador)

---

<div align="center">
  <sub>Dynamic Island for Windows • Rust Edition • Co-authored-by Antigravity</sub>
</div>
