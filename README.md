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
| Windows (x64 / arm64) | `midnight-rust-commander_windows-<arquitetura>-<versão>.msi` ou `.zip` portátil |

Todos os artefatos gerados ficam em `packaging/output/`:

```bash
./packaging/macos/build-pkg-output.sh      # .pkg do macOS, da arquitetura do Mac que compila (só no macOS)
./packaging/linux/build-deb.sh [amd64|arm64]  # .deb (requer Docker)
./packaging/windows/build-windows.sh [x64|arm64|all]  # .msi e .zip portátil (requer Docker)
```

Os pacotes do Linux e do Windows usam Docker; o nome dos arquivos leva a versão do `Cargo.toml`.

No GitHub Actions, **Build packages** testa e compila em três runners, um por sistema. Cada runner gera as duas arquiteturas em sequência: macOS Intel e Apple Silicon, Linux amd64 e arm64, Windows ARM64 e x64. O Windows testa a instalação e a remoção dos dois MSI. A publicação só começa depois que os três builds terminam e exige os oito arquivos.

Nova versão: em **Actions → Nova versão → Run workflow**, escolha `patch`, `minor` ou `major`. O workflow incrementa o `Cargo.toml`/`Cargo.lock`, commita na `main`, cria a tag `v<versão>`, gera os pacotes e publica a release. Pushes na `main` e execuções manuais de **Build packages** só geram artifacts.

Como instalar:

- **macOS:** escolha `arm64` (Apple Silicon) ou `intel` (Mac Intel). Abra o `.pkg`, siga o instalador e abra **Midnight Rust Commander** na pasta **Aplicativos**.
- **Linux:** `sudo apt install ./midnight-rust-commander_<versão>_amd64.deb`
- **Windows:** execute o `.msi` da sua arquitetura para instalar em Arquivos de Programas e criar o atalho no menu Iniciar. Para uso portátil, extraia todo o `.zip` e execute `midnight-rust-commander.exe`. Os pacotes não têm assinatura digital.

A partir da versão 1.0.0, a leitura e a compactação usam bibliotecas Rust. Não é preciso instalar `tar`, `gzip`, `7z` ou `unrar` para essas operações.

### Abrir pelo Terminal no macOS

A partir da versão `0.1.7`, o `.pkg` cria o link `/usr/local/bin/midnight-rust-commander` para o executável em `/Applications/Midnight Rust Commander.app`. Se já existir um arquivo ou link nesse caminho, o instalador o preserva.

```sh
midnight-rust-commander ~/Downloads ~/Documents
```

### Se o macOS bloquear a abertura

O Gatekeeper pode bloquear o instalador ou o app por falta de assinatura. Só prossiga se você confirmou a origem do arquivo nas [releases oficiais](https://github.com/josepacelli/midnight-rust-commander/releases) ou gerou o pacote localmente. Se o macOS indicar malware ou arquivo danificado, interrompa a instalação.

Após tentar abrir o arquivo, vá a **Ajustes do Sistema → Privacidade e Segurança**. Localize o aviso sobre o Midnight Rust Commander e clique em **Abrir mesmo assim**.

Como alternativa para o `.pkg`, abra o **Terminal**. O exemplo usa a versão `1.0.0` para Apple Silicon em `~/Downloads`. Ajuste o nome conforme o arquivo baixado (em Macs Intel, troque `arm64` por `intel`).

1. Remova o atributo de quarentena apenas desse instalador:
   ```sh
   xattr -d com.apple.quarantine ~/Downloads/Midnight-Rust-Commander-1.0.0-arm64.pkg
   ```
2. Liste os atributos e confirme que `com.apple.quarantine` não aparece:
   ```sh
   xattr -l ~/Downloads/Midnight-Rust-Commander-1.0.0-arm64.pkg
   ```
3. Abra o instalador:
   ```sh
   open ~/Downloads/Midnight-Rust-Commander-1.0.0-arm64.pkg
   ```

**Comando único** para remover a quarentena e abrir o instalador se a remoção funcionar:

```sh
xattr -d com.apple.quarantine ~/Downloads/Midnight-Rust-Commander-1.0.0-arm64.pkg && \
open ~/Downloads/Midnight-Rust-Commander-1.0.0-arm64.pkg
```

## Funcionalidades principais

- **Dois painéis lado a lado** com navegação rápida por teclado e mouse, ordenação, filtros, visualização rápida e painel de informações.
- **Esquerda e Direita**: abra favoritos, volumes e pastas recentes diretamente no painel escolhido. Cada painel tem histórico próprio. Em SSH, o menu mostra apenas os locais recentes da sessão.
- **Três estilos visuais integrados**:
  - **Moderno Claro** (padrão, com barra lateral e dois painéis). Para usar a versão escura, selecione **Opções → Moderno Escuro**.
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
- **Compactação (`Ctrl+Z`)** em ZIP, 7Z, TAR, TAR.GZ, TAR.XZ e TAR.BZ2. GZIP avulso comprime um único arquivo. Use `Ctrl+Shift+Z` para extrair.
- **Navegação em compactados locais**: ZIP, JAR, RAR, 7Z, TAR e suas variantes acima, inclusive `.tar.gzip`, `.tgz`, `.txz`, `.tbz` e `.tbz2`. `Enter` entra, `F3` visualiza até 16 MiB, `F5` extrai a seleção e `Ctrl+F` busca por nome. A navegação é somente leitura. Arquivos com senha e RAR divididos em volumes não são suportados.
- **Arquivos grandes**: a leitura de TAR comprimido é sequencial, então abrir o índice ou alcançar um item no fim pode demorar. A compactação e a extração permitem pausar ou cancelar. Links e caminhos inseguros não são extraídos.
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
