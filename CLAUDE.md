# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Projeto

Midnight Rust Commander: reescrita em Rust do Midnight Commander (fork C em `/Users/pacelli/git/pacelli/mc`, remoto `josepacelli/mc`) como app gráfico de dois painéis (`eframe`/`egui` 0.38, edition 2024). Não é port linha a linha: replica a experiência (painéis, F1–F10, seleção, visualizador/editor, VFS remoto) com UI gráfica própria. Alvos de release: **macOS, Linux e Windows** — código novo deve compilar nos três (`#[cfg(...)]` para o que for específico de SO, como `mac_keys.rs`; `ssh.rs` depende dos binários `ssh`/`scp` e de `/tmp`, revisar ao portar para Windows). Repositório: `josepacelli/midnight-rust-commander`; site em `web/` (React + Vite + Tailwind v4, i18n pt/en, efeito de vidro iOS em `src/index.css`; `cd web && npm run build` gera `web/dist`, publicado no GitHub Pages por `.github/workflows/pages.yml`). Screenshots do site: gerar com `--screenshot` sobre uma pasta demo neutra, nunca sobre pastas pessoais. Crate única, binário `midnight-rust-commander`. README e UI em português; mantenha strings de UI, comentários e docs em português (com acentos).

## Comandos

```bash
cargo run                       # dev (opt-level 1; deps em 2)
cargo run -- [esq] [dir]        # pastas iniciais dos painéis
cargo build --release
cargo test                      # todos os testes (src/tests.rs)
cargo test copy_move_delete     # um teste só (filtro por nome)
./packaging/macos/build-pkg.sh  # gera .app + .pkg (instala em /Applications); só macOS
```

Flags internas do binário: `--screenshot arquivo.png` (renderiza ~120 quadros, salva PNG e sai; não grava config — usado para verificação visual, saídas em `shots/`) e `--export-icon <png>`. Sem linter/rustfmt configurado.

## Arquitetura

UI imediata em egui: um único `App` (`src/app.rs`) guarda todo o estado; `frame_ui` (em `main.rs`) roda a cada quadro: `poll_jobs` → roteia teclado conforme `screen`/`modal`/`menu` → `draw_main` → `draw_drag_and_drop` → `draw_modals`.

- **Estado/fluxo**: `Screen` (Panels/Output/Viewer/Editor) e `Modal` (diálogos) em `app.rs`; `Action` é o enum de comandos disparados por teclas, menus e botões F1–F10. Entrada bloqueada enquanto há modal ou job que bloqueia.
- **Três visuais** escolhidos por `cfg.theme` (`ThemeKind` em `theme.rs`, que também define as cores; há ainda variantes `Dark`/`Light` só de paleta): `native.rs` (padrão, escuro estilo macOS), `modern.rs` (cabeçalho + barra lateral + cartões), `ui.rs` (clássico azul; também contém `Metrics`/`MenuItem` compartilhados). Mudança de comportamento de painel deve valer nos três; `interact.rs` concentra o mouse comum (clique, seleção, DnD, botão direito).
- **Painéis**: `panel.rs` (`Panel`: listagem, ordenação, marcação, busca rápida) sobre `fsutil.rs` (`Entry`, glob, helpers de FS). Um painel pode ser **remoto** (`is_remote()`).
- **Jobs em segundo plano** (`jobs.rs`): copiar/mover/apagar/compactar (zip, tar.gz), busca (`FindJob`) e comando de shell (`CmdJob`) rodam em threads e reportam via `Progress` compartilhado (`Arc<Mutex>`); conflitos de sobrescrita são respondidos pela UI (`Conflict`/`ConflictAnswer`). Cálculo de tamanho de pasta: `DirSizeJob` (cancela no `Drop`).
- **SSH/SCP** (`ssh.rs`): sem biblioteca SSH — invoca os binários `ssh`/`scp` do sistema (`SshSession`, perfis `SshProfile`, lê `~/.ssh/config`). Senha via `SSH_ASKPASS`: o próprio executável reentra em `main()` quando `MRC_SSH_ASKPASS` está definido e imprime a senha de `MRC_SSH_PW_FILE`. O socket de multiplexação e o arquivo temporário de senha ficam numa pasta 0700 por sessão (`$XDG_RUNTIME_DIR` ou o temp do sistema, `mrc-<pid>-<id>`); caminhos remotos com `` ` $ ; & | < > `` e quebra de linha são recusados no scp.
- **macOS**: `mac_keys.rs` (`#[cfg(target_os = "macos")]`) captura a tecla Insert via `NSEvent` (objc2) com estado atômico; `frame_ui` informa `set_panels_state` a cada quadro e consome `take_pending_inserts`. Ao mexer em roteamento de teclado, mantenha essas chamadas em todos os ramos.
- **Config** (`config.rs`): serde/JSON, salva ao sair se `save_on_exit` (e nunca no modo `--screenshot`).
- Outros: `dialogs.rs` (todos os modais), `screens.rs` (telas cheias: visualizador, editor, saída de comandos), `viewer.rs` (texto/hex), `icon.rs` (ícone gerado em código).

## Testes

`src/tests.rs` testa operações de arquivo reais (jobs, glob, `Panel`) em pastas temporárias (`mcgui-test-<pid>-<nome>`); jobs são aguardados via `Progress.finished`. Não há testes de UI — use `--screenshot` para checar visual.

## Git

- Nunca adicionar `Co-Authored-By` (nem outra linha de coautoria/atribuição ao Claude) em mensagens de commit ou descrições de PR.
- Commits neste ambiente falham na assinatura GPG (`Bad CA certificate`); o usuário autorizou `git commit --no-gpg-sign`.
