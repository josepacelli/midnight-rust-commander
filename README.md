# Midnight Rust Commander

[![Tests](https://github.com/josepacelli/midnight-rust-commander/actions/workflows/tests.yml/badge.svg)](https://github.com/josepacelli/midnight-rust-commander/actions/workflows/tests.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

[Site](https://mc-rust.jpmo.dev.br/) · Reescrita em Rust do [Midnight Commander](https://github.com/josepacelli/mc), para macOS, Linux e Windows.

Gerenciador de arquivos gráfico de dois painéis escrito em **Rust** (`eframe` / `egui`), pensado para rodar em **macOS**, **Linux** e **Windows**.

## Instalação (releases)

Binários prontos na [página de releases](https://github.com/josepacelli/midnight-rust-commander/releases/latest):

| Sistema | Arquivo |
|---|---|
| macOS (Apple Silicon / Intel) | `Midnight-Rust-Commander-<versão>-arm64.pkg` / `-intel.pkg` |
| Linux (amd64 / arm64) | `midnight-rust-commander_<versão>_amd64.deb` / `_arm64.deb` |
| Windows (x64 / arm64) | `midnight-rust-commander_windows-x64-<versão>.zip` / `windows-arm64-<versão>.zip` |

Todos os artefatos gerados ficam em `packaging/output/`:

```bash
./packaging/macos/build-pkg-output.sh      # .pkg do macOS, da arquitetura do Mac que compila (só no macOS)
./packaging/linux/build-deb.sh [amd64|arm64]  # .deb (requer Docker)
./packaging/windows/build-windows.sh [x64|arm64|all]  # .zip com .exe (requer Docker)
```

Os pacotes do Linux e do Windows usam Docker; o nome dos arquivos leva a versão do `Cargo.toml`.

Nova versão: em **Actions → Nova versão → Run workflow**, escolha `patch`, `minor` ou `major`. O workflow incrementa o `Cargo.toml`/`Cargo.lock`, commita na `main`, cria a tag `v<versão>`, gera os pacotes e publica a release com os 5 arquivos. Pushes na `main` e execuções manuais de **Build packages** só geram artifacts.

Como instalar:

- **macOS:** escolha `arm64` (Apple Silicon) ou `intel` (Mac Intel). Abra o `.pkg`, siga o instalador e abra **Midnight Rust Commander** na pasta **Aplicativos**.
- **Linux:** `sudo apt install ./midnight-rust-commander_<versão>_amd64.deb`
- **Windows:** extraia o `.zip` e execute o `midnight-rust-commander.exe`. O `.exe` não é assinado: se o SmartScreen avisar, clique em **Mais informações → Executar assim mesmo**.

### Abrir pelo Terminal no macOS

A partir da versão `0.1.7`, o `.pkg` cria o link `/usr/local/bin/midnight-rust-commander` para o executável em `/Applications/Midnight Rust Commander.app`. Se já existir um arquivo ou link nesse caminho, o instalador o preserva.

```sh
midnight-rust-commander ~/Downloads ~/Documents
```

### Se o macOS bloquear a abertura

O Gatekeeper pode bloquear o instalador ou o app por falta de assinatura. Só prossiga se você confirmou a origem do arquivo nas [releases oficiais](https://github.com/josepacelli/midnight-rust-commander/releases) ou gerou o pacote localmente. Se o macOS indicar malware ou arquivo danificado, interrompa a instalação.

Após tentar abrir o arquivo, vá a **Ajustes do Sistema → Privacidade e Segurança**. Localize o aviso sobre o Midnight Rust Commander e clique em **Abrir mesmo assim**.

Como alternativa para o `.pkg`, abra o **Terminal**. O exemplo usa a versão `0.1.7` para Apple Silicon em `~/Downloads`. Ajuste o nome conforme o arquivo baixado (em Macs Intel, troque `arm64` por `intel`).

1. Remova o atributo de quarentena apenas desse instalador:
   ```sh
   xattr -d com.apple.quarantine ~/Downloads/Midnight-Rust-Commander-0.1.7-arm64.pkg
   ```
2. Liste os atributos e confirme que `com.apple.quarantine` não aparece:
   ```sh
   xattr -l ~/Downloads/Midnight-Rust-Commander-0.1.7-arm64.pkg
   ```
3. Abra o instalador:
   ```sh
   open ~/Downloads/Midnight-Rust-Commander-0.1.7-arm64.pkg
   ```

**Comando único** para remover a quarentena e abrir o instalador se a remoção funcionar:

```sh
xattr -d com.apple.quarantine ~/Downloads/Midnight-Rust-Commander-0.1.7-arm64.pkg && \
open ~/Downloads/Midnight-Rust-Commander-0.1.7-arm64.pkg
```

## Funcionalidades principais

- **Dois painéis lado a lado** com navegação rápida por teclado e mouse, ordenação, filtros, visualização rápida e painel de informações.
- **Três estilos visuais integrados**:
  - **Moderno** (padrão, com barra lateral de locais e dois painéis de arquivos)
  - **Nativo escuro** (formato clássico do Midnight Commander com visual gráfico moderno)
  - **Clássico** (painéis azuis no estilo tradicional)
- **Barra completa F1–F10**: Ajuda (`F1`), Menu do usuário (`F2`), Visualizar texto/hexadecimal (`F3`), Editor interno (`F4`), Copiar (`F5`), Renomear/Mover (`F6`), Nova pasta (`F7`), Excluir (`F8`), Menu superior (`F9`) e Sair (`F10`).
- **Seleção avançada de arquivos e pastas**:
  - `+` para marcar por padrão/tipo de arquivo e `-` para desmarcar
  - `*` para inverter a seleção (incluindo pastas)
  - `Insert` (incluindo teclados externos no Mac, `Fn+Enter` e caixa de seleção com o mouse), `Espaço`, `Shift+Clique` e `Cmd/Ctrl+Clique`
- **Cópia e movimentação com diálogo detalhado**: barras de progresso do arquivo atual e do total, velocidade, tempo estimado, pausar/continuar, pular arquivo e enviar para segundo plano.
- **Arrastar e soltar (Drag & Drop)** entre o painel da esquerda e o da direita (nos dois sentidos) e recebendo itens externos; segure `Shift` ao soltar para mover.
- **Menu de contexto com botão direito** em todas as linhas dos painéis.
- **Compactação e extração** de arquivos `ZIP` e `TAR.GZ` (`Ctrl+Z` / `Ctrl+Shift+Z`).
- **Conexão remota SCP / SSH** estilo WinSCP (`Cmd/Ctrl+K` ou botão `SSH` no painel): leitura automática do `~/.ssh/config`, perfis salvos, autenticação por chave ou senha, navegação remota, edição e transferência entre máquina local e servidor.
- **Ferramentas extras**: busca de arquivos, pastas favoritas, comparação de pastas, alteração de permissões (`chmod`), links simbólicos e linha de comando integrada com histórico.

## Como compilar e executar

Requisitos: [Rust](https://rustup.rs/) instalado.

```bash
# Executar em modo de desenvolvimento
cargo run

# Compilar versão otimizada (release)
cargo build --release

# Executar os testes automatizados
cargo test
```

No **Linux** e no **Windows**, o mesmo comando `cargo build --release` gera o executável nativo em `target/release/midnight-rust-commander` (ou `.exe` no Windows).

### Argumentos de linha de comando

```bash
midnight-rust-commander [pasta_esquerda] [pasta_direita]
```

## Instalador nativo para macOS (`.pkg`)

Para compilar o aplicativo otimizado, montar o pacote `Midnight Rust Commander.app` com ícone em alta resolução e gerar o instalador `Midnight Rust Commander.pkg` (que instala em `/Applications`):

```bash
./packaging/macos/build-pkg.sh
```
