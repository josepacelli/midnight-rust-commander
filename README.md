# Midnight Rust Commander

[![Tests](https://github.com/josepacelli/midnight-rust-commander/actions/workflows/tests.yml/badge.svg)](https://github.com/josepacelli/midnight-rust-commander/actions/workflows/tests.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

[Baixar a versão mais recente](https://github.com/josepacelli/midnight-rust-commander/releases/latest) · [Site](https://mc-rust.jpmo.dev.br/) · [Como compilar](#como-compilar-e-executar)

Gerenciador de arquivos gráfico para **macOS, Linux e Windows**, inspirado no [Midnight Commander](https://github.com/josepacelli/mc) e escrito em Rust com `eframe` e `egui`. Abra a origem em um painel e o destino no outro para copiar, mover ou extrair arquivos pelo teclado ou com o mouse.

![Midnight Rust Commander com duas pastas abertas no tema Moderno Claro](web/public/screenshots/panels.png)

## Compactação nativa na versão 1.0.0

O aplicativo usa bibliotecas Rust para abrir, extrair e criar arquivos compactados. Essas operações dispensam a instalação de `7z`, `unrar`, `tar` ou `gzip`.

| Formato | Navegar e visualizar | Extrair | Criar |
|---|:---:|:---:|:---:|
| ZIP e 7Z | Sim | Sim | Sim |
| JAR e RAR | Sim | Sim | — |
| TAR, TAR.GZ, TAR.XZ e TAR.BZ2 | Sim | Sim | Sim |
| GZIP (`.gz` ou `.gzip`) | — | Sim | Um arquivo |

Também são reconhecidas as extensões `.tar.gzip`, `.tgz`, `.txz`, `.tbz` e `.tbz2`. Para reunir uma pasta ou vários arquivos com GZIP, escolha **TAR.GZ**.

### Como extrair só o que você precisa

1. Abra a pasta de destino em um painel. No outro, selecione o arquivo compactado local e pressione `Enter`.
2. Use `Ctrl+F` para buscar por nome e `F3` para visualizar um arquivo de até 16 MiB.
3. Marque os itens com `Espaço` e pressione `F5` para extrair a seleção. Confira o destino e confirme.

![Navegação dentro de um ZIP à esquerda e pasta de destino à direita](web/public/screenshots/archive.png)

Para **extrair tudo**, selecione o arquivo compactado e pressione `Ctrl+Shift+Z`. Para **criar um compactado**, marque os itens e pressione `Ctrl+Z`. Você pode pausar ou cancelar as duas operações.

**Limites:** a navegação é somente leitura. Arquivos com senha e RAR divididos em volumes não são suportados. A extração ignora links e caminhos inseguros. A leitura de TAR comprimido é sequencial, por isso abrir o índice ou chegar aos últimos itens pode demorar.

## Instalação (releases)

Binários prontos na [página de releases](https://github.com/josepacelli/midnight-rust-commander/releases/latest):

| Sistema | Arquivo |
|---|---|
| macOS (Apple Silicon / Intel) | `Midnight-Rust-Commander-<versão>-arm64.pkg` / `-intel.pkg` |
| Linux (amd64 / arm64) | `midnight-rust-commander_<versão>_amd64.deb` / `_arm64.deb` |
| Windows (x64 / arm64) | `midnight-rust-commander_windows-<arquitetura>-<versão>.msi` ou `.zip` portátil |

Como instalar:

- **macOS:** escolha `arm64` (Apple Silicon) ou `intel` (Mac Intel). Abra o `.pkg`, siga o instalador e abra **Midnight Rust Commander** na pasta **Aplicativos**.
- **Debian e Ubuntu:** na pasta do download, execute `sudo apt install ./midnight-rust-commander_1.0.0_amd64.deb`. Ajuste a versão e a arquitetura conforme o nome do arquivo baixado.
- **Windows:** execute o `.msi` da sua arquitetura para instalar em Arquivos de Programas e criar o atalho no menu Iniciar. Para uso portátil, extraia todo o `.zip` e execute `midnight-rust-commander.exe`. Os pacotes não têm assinatura digital.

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

## Gerar instaladores e publicar versões

Os scripts abaixo gravam os pacotes em `packaging/output/` e usam a versão de `Cargo.toml`. Para gerar os pacotes de Linux e Windows localmente, instale o Docker.

```bash
./packaging/macos/build-pkg-output.sh       # No macOS, para a arquitetura do Mac atual
./packaging/linux/build-deb.sh amd64        # Ou arm64
./packaging/windows/build-windows.sh all    # Ou x64 ou arm64
```

No GitHub Actions, **Build packages** testa e compila em três ambientes, um por sistema. Cada um gera pacotes para duas arquiteturas. No Windows, o fluxo também instala, executa e remove os dois MSI. A publicação exige os oito arquivos: dois `.pkg`, dois `.deb`, dois `.msi` e dois `.zip`.

Para publicar, acesse **Actions → Nova versão → Run workflow** e escolha `patch`, `minor` ou `major`. O fluxo atualiza `Cargo.toml` e `Cargo.lock`, cria o commit na `main` e a tag `v<versão>`, gera os pacotes e publica a versão. Enviar uma tag `v<versão>` diretamente também aciona a publicação. Uma execução manual de **Build packages** ou um build da `main` gera apenas artefatos.

### Instalador nativo para macOS (`.pkg`)

Para compilar o aplicativo otimizado, montar o pacote `Midnight Rust Commander.app` com ícone em alta resolução e gerar o instalador `Midnight Rust Commander.pkg` (que instala em `/Applications`):

```bash
./packaging/macos/build-pkg.sh
```
