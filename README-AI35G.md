# ZapFast para Microwear ULTRA Ai 3 5G (AsteroidOS)

Adaptação do [ZapFast](https://github.com/crmne/zapfast) (branch `ai35g-watch`) para rodar nativamente no smartwatch Microwear ULTRA Ai 3 5G (UNISOC SL8541E 4× Cortex-A53, Mali-T820 Panfrost GLES, tela AMOLED 412×502, 1.78 GiB de RAM, AsteroidOS Linux 7.4).

## O que mudou em relação ao upstream

- **Feature `watch` sem dependências de desktop (`Cargo.toml`, `vendor/fastframe-audio`)**: compila sem `libpipewire` (o relógio usa PulseAudio 17 + ALSA direto), sem X11 e sem decorações CSD do GNOME. O binário ARM64 final linka apenas 6 bibliotecas presentes no sistema (`libasound`, `libstdc++`, `libgcc_s`, `libm`, `libc`, `ld-linux-aarch64`).
- **Keyring local `0600` (`src/archive/encryption.rs`)**: o AsteroidOS não roda `org.freedesktop.secrets`. No modo relógio (ou quando o Secret Service não está disponível), a chave SQLCipher de 32 bytes do `archive.db` fica protegida em `$XDG_STATE_HOME/zapfast/keyring/` com permissão `0700`/`0600`.
- **Teclado virtual nativo + respostas rápidas (`src/ui/watch_keyboard.rs`, `src/watch.rs`)**: o compositor Lipstick do AsteroidOS não expõe `zwp_text_input_v3` para clientes Wayland fora do Qt. Qualquer campo de texto focado abre um teclado egui escuro integrado:
  - teclado numérico grande automático ao parear por número de telefone;
  - layout QWERTY compacto com camada de acentos em português (`áç`) e símbolos (`123`);
  - barra de respostas rápidas localizada (`Ok!`, `Sim`, `Não`, `Já vou`, `👍`, `❤️`) no compositor do chat;
  - botão para recolher o teclado e ler a conversa em tela cheia (o compositor não rouba foco ao abrir um chat).
- **Layout ajustado para 412×502 (`src/ui/login.rs`, `src/ui/dialogs.rs`, `src/ui/conversation.rs`, `src/ui/settings.rs`)**:
  - tela de QR e código de pareamento sem cortes verticais nem horizontais;
  - modais ancorados no topo acima do teclado e com largura limitada à tela;
  - bolhas de mensagem mais largas (84% da largura, margem lateral de 10 px) e remoção da barra de atalhos de teclado;
  - barra de navegação inferior no modo relógio (`src/ui/rail.rs`), substituindo a barra lateral de 52 px que colidia com o gesto de borda esquerda do Lipstick e com os cantos arredondados da tela;
  - margens de segurança ajustadas para o vidro arredondado do ULTRA Ai 3 5G e traduções PT-BR revisadas para telas principais (`assets/i18n/pt-BR.po`);
  - ocultação de opções exclusivas de desktop em Configurações (tray, barra de título customizada, autostart em bandeja, auto-update de builds desktop).
- **Memória e bateria (`src/image_cache.rs`, `src/app.rs`, `src/settings.rs`)**:
  - limite do cache de imagens decodificadas reduzido para 16 MiB (contra 48 MiB no desktop);
  - tema escuro por padrão para economizar energia no painel AMOLED;
  - CPU em repouso medido em **0.0%** na tela de conversa aberta;
  - entrada do launcher AsteroidOS em [`packaging/asteroidos/`](packaging/asteroidos/).

## Controles no relógio

- **Toque e arrasto**: rolagem nativa na lista de conversas, mensagens e configurações.
- **Coroa giratória (`ai35g-crownd`)**: rola mensagens e listas via `REL_WHEEL`.
- **Botão lateral (`ESC`)**: volta da conversa/configurações/diálogos para a tela anterior.
- **Microfone**: gravação e reprodução de áudio nativas pelo PulseAudio do relógio (`mic` / `speaker`).

## Como compilar (cross-compile ARM64)

Requisitos no host (Debian/Ubuntu ou container Debian Trixie com multiarch `arm64`):

```bash
dpkg --add-architecture arm64
apt-get install -y gcc-aarch64-linux-gnu g++-aarch64-linux-gnu binutils-aarch64-linux-gnu \
                   libasound2-dev:arm64 pkg-config cmake perl make
rustup target add aarch64-unknown-linux-gnu
```

Build de produção para o relógio:

```bash
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++
export AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_PATH=/usr/lib/aarch64-linux-gnu/pkgconfig

cargo build --release --target aarch64-unknown-linux-gnu \
  --no-default-features --features watch
```

Para build de desktop Linux tradicional (com PipeWire, X11 e CSD Adwaita), basta rodar `cargo build --release` normalmente — a feature padrão `desktop` preserva o comportamento original do upstream.

## Instalação no relógio via ADB

```bash
adb push target/aarch64-unknown-linux-gnu/release/zapfast /usr/bin/zapfast
adb push packaging/asteroidos/zapfast-watch /usr/bin/zapfast-watch
adb push packaging/asteroidos/zapfast.desktop /usr/share/applications/zapfast.desktop
adb push packaging/asteroidos/zapfast.svg /usr/share/icons/asteroid/zapfast.svg
adb shell "chmod 755 /usr/bin/zapfast /usr/bin/zapfast-watch"
```

---

# English Summary

`ai35g-watch` adapts [ZapFast](https://github.com/crmne/zapfast) for the **Microwear ULTRA Ai 3 5G** smartwatch running AsteroidOS (412×502 AMOLED, Mali-T820 Panfrost GLES, 1.78 GiB RAM, PulseAudio + ALSA, Wayland/Lipstick).

- **`watch` Cargo feature**: drops desktop-only `libpipewire`, `x11`, and `wayland-csd-adwaita` dependencies (links only 6 standard ARM64 shared libraries).
- **`0600` local file keystore fallback**: enables encrypted SQLCipher archives without `org.freedesktop.secrets`.
- **Built-in touch keyboard + numeric dialpad + localized quick replies**: works across every text field on Lipstick without `zwp_text_input_v3`.
- **412×502 responsive layout & power tuning**: unclipped QR/pairing flows, top-anchored modals, 16 MiB image cache cap, AMOLED dark default, 0.0% idle CPU in chat view, and native AsteroidOS launcher entry under `packaging/asteroidos/`.
