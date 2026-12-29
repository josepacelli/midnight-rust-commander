//! Testes das operações de arquivo (rodam numa pasta temporária).

use crate::fsutil;
use crate::jobs::{self, OpKind, Overwrite};
use crate::panel::{Panel, SortBy};
use eframe::egui;
use std::fs;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mcgui-test-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn wait(job: &jobs::Job) -> Vec<String> {
    for _ in 0..500 {
        if job.progress.lock().unwrap().finished {
            return job.progress.lock().unwrap().errors.clone();
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("job não terminou");
}

#[test]
fn glob_patterns() {
    assert!(fsutil::glob_match("*.txt", "a.txt", false));
    assert!(fsutil::glob_match("*.TXT", "a.txt", false));
    assert!(!fsutil::glob_match("*.TXT", "a.txt", true));
    assert!(fsutil::glob_match("*.jpg;*.png", "foto.png", false));
    assert!(fsutil::glob_match("a?c", "abc", false));
    assert!(!fsutil::glob_match("a?c", "abbc", false));
    assert!(fsutil::glob_match("*", "qualquer", false));
}

#[test]
#[cfg(unix)]
fn cancelar_scp_interrompe_item_e_preserva_origem() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    let base = tmp("scp-cancel");
    // Isola o PATH dos demais testes e simula o processo filho do scp.
    if std::env::var_os("MRC_TEST_SCP_CANCEL").is_none() {
        for (bin, script) in [("ssh", "echo 1"), ("scp", "touch \"$MRC_TEST_SCP_CANCEL/iniciado\"; sleep 5; touch \"$MRC_TEST_SCP_CANCEL/fim\"")] {
            let path = base.join(bin);
            fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::cancelar_scp_interrompe_item_e_preserva_origem"])
            .env("PATH", format!("{}:/usr/bin:/bin", base.display()))
            .env("MRC_TEST_SCP_CANCEL", &base).status().unwrap();
        fs::remove_dir_all(base).unwrap();
        assert!(status.success());
        return;
    }
    let marker = PathBuf::from(std::env::var_os("MRC_TEST_SCP_CANCEL").unwrap());
    let src = base.join("origem");
    fs::write(&src, b"dados").unwrap();
    let profile = crate::ssh::SshProfile { host: "teste.invalid".into(), ..Default::default() };
    let session = std::sync::Arc::new(crate::ssh::SshSession::new(profile, None));
    let job = jobs::start_scp_transfer(OpKind::Move, vec![src.clone()], None, "/destino".into(), Some(session), egui::Context::default());
    let start = Instant::now();
    while !marker.join("iniciado").exists() {
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(10));
    }
    let start = Instant::now();
    job.cancel.store(true, Ordering::Relaxed);
    assert!(wait(&job).is_empty());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(fs::read(src).unwrap(), b"dados");
    assert!(!marker.join("fim").exists());
    assert_eq!(job.progress.lock().unwrap().done_files, 0);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn scp_conta_conteudo_das_pastas() {
    let base = tmp("scp-size");
    fs::create_dir_all(base.join("sub/vazia")).unwrap();
    fs::write(base.join("a"), b"123").unwrap();
    fs::write(base.join("sub/b"), b"45678").unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    assert_eq!(jobs::scp_size(&base, &cancel), 8);
    assert_eq!(jobs::scp_size(&base.join("sub/vazia"), &cancel), 0);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn copy_move_delete() {
    let base = tmp("ops");
    let src = base.join("src");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), "olá").unwrap();
    fs::write(src.join("sub/b.txt"), vec![7u8; 3_000_000]).unwrap();
    let dst = base.join("dst");
    fs::create_dir_all(&dst).unwrap();
    let ctx = egui::Context::default();

    // copiar pasta inteira
    let job = jobs::start_copy_move(OpKind::Copy, vec![src.clone()], dst.clone(), Overwrite::All, ctx.clone());
    assert!(wait(&job).is_empty());
    assert_eq!(fs::read_to_string(dst.join("src/a.txt")).unwrap(), "olá");
    assert_eq!(fs::metadata(dst.join("src/sub/b.txt")).unwrap().len(), 3_000_000);
    assert!(src.join("a.txt").exists());

    // copiar com "pular" não sobrescreve
    fs::write(dst.join("src/a.txt"), "mudado").unwrap();
    let job = jobs::start_copy_move(OpKind::Copy, vec![src.join("a.txt")], dst.join("src"), Overwrite::Skip, ctx.clone());
    wait(&job);
    assert_eq!(fs::read_to_string(dst.join("src/a.txt")).unwrap(), "mudado");

    // renomear (mover para novo nome)
    let job = jobs::start_copy_move(OpKind::Move, vec![dst.join("src/a.txt")], dst.join("src/c.txt"), Overwrite::All, ctx.clone());
    assert!(wait(&job).is_empty());
    assert!(!dst.join("src/a.txt").exists());
    assert!(dst.join("src/c.txt").exists());

    // mover vários para outra pasta
    let other = base.join("other");
    fs::create_dir_all(&other).unwrap();
    let job = jobs::start_copy_move(OpKind::Move, vec![dst.join("src/c.txt"), dst.join("src/sub")], other.clone(), Overwrite::All, ctx.clone());
    assert!(wait(&job).is_empty());
    assert!(other.join("c.txt").exists() && other.join("sub/b.txt").exists());

    // não copia uma pasta para dentro dela mesma
    let job = jobs::start_copy_move(OpKind::Copy, vec![other.clone()], other.join("sub"), Overwrite::All, ctx.clone());
    assert!(!wait(&job).is_empty());

    // mover um arquivo sobre uma pasta de mesmo nome não apaga a pasta
    fs::create_dir_all(other.join("x")).unwrap();
    fs::write(other.join("x/dentro.txt"), "não apagar").unwrap();
    fs::write(base.join("x"), "arquivo").unwrap();
    let job = jobs::start_copy_move(OpKind::Move, vec![base.join("x")], other.clone(), Overwrite::All, ctx.clone());
    assert!(!wait(&job).is_empty());
    assert!(other.join("x/dentro.txt").exists());
    assert!(base.join("x").exists());

    // apagar permanentemente
    let job = jobs::start_delete(vec![other.clone()], false, ctx.clone());
    assert!(wait(&job).is_empty());
    assert!(!other.exists());

    let _ = fs::remove_dir_all(&base);
}


#[test]
fn panel_listing_and_marks() {
    let base = tmp("panel");
    fs::create_dir_all(base.join("pasta")).unwrap();
    fs::write(base.join("b.txt"), "12345").unwrap();
    fs::write(base.join("a.md"), "1").unwrap();
    fs::write(base.join(".oculto"), "").unwrap();
    let mut p = Panel::new(base.clone());
    let names: Vec<String> = p.entries.iter().map(|e| e.name.clone()).collect();
    assert_eq!(names, vec!["..", "pasta", "a.md", "b.txt"]);
    p.show_hidden = true;
    p.reload();
    assert!(p.entries.iter().any(|e| e.name == ".oculto"));
    p.mark_pattern("*.txt", true, false);
    assert!(p.marked.contains("b.txt") && p.marked.len() == 1);
    p.invert_marks();
    assert!(!p.marked.contains("b.txt") && p.marked.contains("a.md"));
    p.sort = SortBy::Size;
    p.resort();
    let files: Vec<String> = p.entries.iter().filter(|e| !e.is_dir).map(|e| e.name.clone()).collect();
    assert_eq!(files[0], "b.txt");
    p.quick_search = Some("pa".into());
    p.quick_search_find(false);
    assert_eq!(p.current().unwrap().name, "pasta");
    let _ = fs::remove_dir_all(&base);
}


#[test]
#[ignore]
fn trash_real() {
    let base = tmp("trash");
    let f = base.join(format!("mcgui-lixeira-teste-{}.txt", std::process::id()));
    fs::write(&f, "teste").unwrap();
    fsutil::move_to_trash(&f).unwrap();
    assert!(!f.exists());
    let _ = fs::remove_dir_all(&base);
}


#[test]
fn zip_roundtrip_and_selection() {
    let base = tmp("zip");
    let src = base.join("proj");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), "conteúdo A").unwrap();
    fs::write(src.join("sub/b.bin"), vec![1u8; 200_000]).unwrap();
    let ctx = egui::Context::default();
    let archive = base.join("proj.zip");
    let job = jobs::start_compress(vec![src.clone()], archive.clone(), jobs::ArchiveFormat::Zip, ctx.clone());
    assert!(wait(&job).is_empty());
    assert!(archive.exists());
    let out = base.join("out");
    let job = jobs::start_extract(archive.clone(), out.clone(), Overwrite::All, ctx.clone());
    assert!(wait(&job).is_empty());
    assert_eq!(fs::read_to_string(out.join("proj/a.txt")).unwrap(), "conteúdo A");
    assert_eq!(fs::metadata(out.join("proj/sub/b.bin")).unwrap().len(), 200_000);
    assert_eq!(jobs::archive_stem("x.tar.gz"), "x");
    assert!(jobs::archive_kind("a.TGZ").is_some() && jobs::archive_kind("a.txt").is_none());

    // seleção inclui pastas; intervalo e inverter
    let mut p = Panel::new(base.clone());
    let n = p.entries.len();
    p.mark_range(0, n - 1, true);
    assert_eq!(p.marked.len(), n - 1); // ".." nunca é marcado
    assert!(p.marked.contains("proj") && p.marked.contains("out"));
    p.invert_marks();
    assert!(p.marked.is_empty());
    p.mark_all();
    assert_eq!(p.marked.len(), n - 1);
    let _ = fs::remove_dir_all(&base);
}


#[test]
fn pause_and_skip() {
    let base = tmp("pause");
    fs::write(base.join("grande.bin"), vec![3u8; 8_000_000]).unwrap();
    fs::write(base.join("pequeno.txt"), "x").unwrap();
    let dst = base.join("dst");
    fs::create_dir_all(&dst).unwrap();
    let ctx = egui::Context::default();
    let mut job = jobs::start_copy_move(OpKind::Copy, vec![base.join("grande.bin"), base.join("pequeno.txt")], dst.clone(), Overwrite::All, ctx);
    job.set_paused(true);
    std::thread::sleep(std::time::Duration::from_millis(150));
    assert!(!job.progress.lock().unwrap().finished);
    job.skip.store(true, std::sync::atomic::Ordering::Relaxed);
    job.set_paused(false);
    assert!(wait(&job).is_empty());
    assert!(dst.join("pequeno.txt").exists());
    let _ = fs::remove_dir_all(&base);
}


/// Simula o mouse arrastando um arquivo de um painel para o outro (nos dois sentidos,
/// nos três visuais) e confere que abre a cópia para a pasta do outro painel.
#[test]
fn drag_between_panels() {
    use crate::app::{App, Modal};
    use crate::theme::ThemeKind;
    let base = tmp("drag");
    let left = base.join("esquerda");
    let right = base.join("direita");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::write(left.join("da_esquerda.txt"), "L").unwrap();
    fs::write(right.join("da_direita.txt"), "R").unwrap();

    for theme in [ThemeKind::Native, ThemeKind::Modern, ThemeKind::ModernDark, ThemeKind::Classic] {
        let ctx = egui::Context::default();
        let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
        app.set_theme(&ctx, theme);
        app.panels[0].chdir(left.clone());
        app.panels[1].chdir(right.clone());
        let mut time = 0.0;
        let mut frame = |app: &mut App, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
            out.textures_delta.clear();
        };
        for (from, to, name, dest) in [(0usize, 1usize, "da_esquerda.txt", &right), (1, 0, "da_direita.txt", &left)] {
            app.modal = Modal::None;
            frame(&mut app, vec![]);
            frame(&mut app, vec![]);
            let i = app.panels[from].entries.iter().position(|e| e.name == name).unwrap();
            let start = app.row_rect(from, i).expect("linha visível").center();
            let end = app.geom[to].rect.center();
            let btn = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(&mut app, vec![egui::Event::PointerMoved(start)]);
            frame(&mut app, vec![btn(start, true)]);
            for k in 1..=10 {
                let p = start + (end - start) * (k as f32 / 10.0);
                frame(&mut app, vec![egui::Event::PointerMoved(p)]);
            }
            assert!(app.drag.is_some(), "{theme:?}: arrasto não começou");
            frame(&mut app, vec![btn(end, false)]);
            frame(&mut app, vec![]);
            match &app.modal {
                Modal::CopyMove { kind, items, dest: d, .. } => {
                    assert!(*kind == OpKind::Copy, "{theme:?}");
                    assert_eq!(items, &vec![app.panels[from].path.join(name)]);
                    assert_eq!(PathBuf::from(d), *dest, "{theme:?}");
                }
                _ => panic!("{theme:?}: soltar no outro painel não abriu a cópia ({from}->{to})"),
            }
            // Confirma com Enter e espera a cópia terminar de verdade.
            frame(&mut app, vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
            frame(&mut app, vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE }]);
            for _ in 0..200 {
                if dest.join(name).exists() && app.job.is_none() { break; }
                std::thread::sleep(std::time::Duration::from_millis(10));
                frame(&mut app, vec![]);
            }
            assert!(dest.join(name).exists(), "{theme:?}: arquivo não foi copiado para {dest:?}");
            assert!(app.panels[from].path.join(name).exists(), "cópia não deve apagar o original");
            let _ = fs::remove_file(dest.join(name));
        }
    }
    let _ = fs::remove_dir_all(&base);
}



#[test]
fn plus_minus_and_insert_selection() {
    use crate::app::{App, Modal};
    use crate::theme::ThemeKind;
    use eframe::egui;

    let base = tmp("plus-minus-insert");
    let dir = base.join("painel");
    fs::create_dir_all(dir.join("pasta_a")).unwrap();
    fs::write(dir.join("foto.png"), b"png").unwrap();
    fs::write(dir.join("texto.txt"), b"txt").unwrap();

    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
    app.set_theme(&ctx, ThemeKind::Native);
    app.panels[0].chdir(dir.clone());
    app.active = 0;

    let mut time = 0.0;
    let mut frame = |app: &mut App, events: Vec<egui::Event>| {
        time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    };
    let key_ev = |key: egui::Key, shift: bool| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers { shift, ..egui::Modifiers::NONE },
    };

    frame(&mut app, vec![]);

    // 1. Mesmo com o cursor inicialmente em "..", Insert já marca o primeiro item real (pasta_a)
    assert_eq!(app.panels[0].cursor, 0);
    frame(&mut app, vec![key_ev(egui::Key::Insert, false)]);
    assert!(app.panels[0].marked.contains("pasta_a"), "Insert a partir de '..' já deve marcar a primeira pasta");
    let dir_idx = app.panels[0].entries.iter().position(|e| e.name == "pasta_a").unwrap();
    let file_idx = app.panels[0].cursor;
    let file_name = app.panels[0].entries[file_idx].name.clone();
    frame(&mut app, vec![key_ev(egui::Key::Help, false)]);
    assert!(app.panels[0].marked.contains(&file_name), "Help/Insert no Mac deve marcar arquivo");
    app.panels[0].cursor = dir_idx;
    frame(&mut app, vec![key_ev(egui::Key::Insert, false)]);
    assert!(!app.panels[0].marked.contains("pasta_a"), "Insert novamente deve desmarcar pasta");
    app.panels[0].marked.clear();

    // 2. '+' abre a tela de selecionar tipos; escolhendo *.png marca foto.png
    frame(&mut app, vec![key_ev(egui::Key::Equals, true), egui::Event::Text("+".into())]);
    match &mut app.modal {
        Modal::Pattern { select, pattern, .. } => {
            assert!(*select, "+ deve abrir tela de selecionar");
            *pattern = "*.png".into();
        }
        other => panic!("esperava Modal::Pattern ao pressionar +, obteve {}", !other.is_none()),
    }
    frame(&mut app, vec![key_ev(egui::Key::Enter, false)]);
    assert!(app.panels[0].marked.contains("foto.png"));
    assert!(!app.panels[0].marked.contains("texto.txt"));

    // 3. '-' (mesmo com Shift ainda pressionado ou tecla Minus simples) abre a tela de desmarcar
    frame(&mut app, vec![key_ev(egui::Key::Minus, true), egui::Event::Text("_".into())]);
    match &app.modal {
        Modal::Pattern { select, .. } => assert!(!*select, "- deve abrir tela de desmarcar"),
        _ => panic!("esperava Modal::Pattern de desmarcar ao pressionar -"),
    }
    frame(&mut app, vec![key_ev(egui::Key::Enter, false)]);
    assert!(app.panels[0].marked.is_empty(), "- confirmado deve desmarcar");

    let _ = fs::remove_dir_all(&base);
}


#[test]
fn ssh_panel_and_dialog() {
    use crate::app::{Action, App, Modal};
    use crate::fsutil::Entry;
    use crate::ssh::{SshProfile, SshSession, posix_quote};
    use crate::theme::ThemeKind;
    use eframe::egui;
    use std::sync::Arc;

    assert_eq!(posix_quote("/pasta com espaco/it's"), "'/pasta com espaco/it'\\''s'");

    let base = tmp("ssh-panel");
    fs::create_dir_all(base.join("local_dir")).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
    app.set_theme(&ctx, ThemeKind::Native);
    app.panels[1].chdir(base.join("local_dir"));

    // Abrir gerenciador WinSCP para o painel direito
    app.run_action(&ctx, Action::SshConnect(1));
    match &app.modal {
        Modal::SshConnect(dlg) => assert_eq!(dlg.side, 1),
        _ => panic!("Action::SshConnect deve abrir Modal::SshConnect"),
    }
    app.modal = Modal::None;

    // Simular ativação de sessão remota e retorno ao desconectar
    let prof = SshProfile {
        name: "Prod".into(),
        host: "10.0.0.5".into(),
        port: 2222,
        user: "deploy".into(),
        remote_path: "/var/www".into(),
        key_path: String::new(),
        accept_new_host: true,
    };
    assert_eq!(prof.authority(), "deploy@10.0.0.5:2222");
    let sess = Arc::new(SshSession::new(prof, None));
    let remote_entries = vec![Entry {
        name: "index.html".into(),
        path: PathBuf::from("/var/www/index.html"),
        is_dir: false,
        is_link: false,
        link_target: None,
        is_exec: false,
        size: 1024,
        modified: None,
        mode: 0o644,
        is_parent: false,
        hidden: false,
        dir_size: None,
    }];
    app.panels[1].activate_ssh(sess, "/var/www".into(), remote_entries, Some((10_000_000, 50_000_000)));
    assert!(app.panels[1].is_remote());
    assert_eq!(app.panels[1].display_path(), "ssh://deploy@10.0.0.5:2222/var/www");
    assert!(app.panels[1].entries.iter().any(|e| e.name == "index.html"));

    app.run_action(&ctx, Action::SshDisconnect(1));
    assert!(!app.panels[1].is_remote());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn scp_recusa_caminho_remoto_com_injecao() {
    use crate::ssh::check_scp_remote_path;
    assert!(check_scp_remote_path("/home/u/foo (1).txt").is_ok());
    for ruim in ["/x/$(touch y)", "/x/`id`", "/x; rm -rf /", "/x|y", "/x&y", "/x>y", "/x\ny"] {
        assert!(check_scp_remote_path(ruim).is_err(), "{ruim}");
    }
}

#[cfg(unix)]
#[test]
fn arquivo_de_senha_nao_segue_symlink_existente() {
    let dir = std::env::temp_dir().join(format!("mcgui-test-{}-pwlink", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let alvo = dir.join("alvo");
    fs::write(&alvo, "intacto").unwrap();
    let link = dir.join("pw.tmp");
    std::os::unix::fs::symlink(&alvo, &link).unwrap();
    assert!(crate::ssh::write_private_file(&link, b"segredo").is_err());
    assert_eq!(fs::read_to_string(&alvo).unwrap(), "intacto");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn compara_versoes() {
    use crate::updates::is_newer;
    assert!(is_newer("0.1.2", "v0.1.3"));
    assert!(is_newer("0.1.9", "0.2.0"));
    assert!(is_newer("0.9.9", "v1.0.0"));
    assert!(!is_newer("0.1.3", "v0.1.3"));
    assert!(!is_newer("0.2.0", "v0.1.9"));
    assert!(!is_newer("0.1.3", "lixo"));
}

#[test]
#[cfg(any(windows, target_os = "macos"))]
fn mesmo_arquivo_com_outra_caixa_nao_se_perde() {
    let base = tmp("caixa");
    fs::write(base.join("a.txt"), "conteúdo").unwrap();
    let ctx = egui::Context::default();

    let job = jobs::start_copy_move(OpKind::Copy, vec![base.join("a.txt")], base.join("A.txt"), Overwrite::All, ctx.clone());
    assert!(!wait(&job).is_empty());
    assert_eq!(fs::read_to_string(base.join("a.txt")).unwrap(), "conteúdo");

    let job = jobs::start_copy_move(OpKind::Move, vec![base.join("a.txt")], base.join("A.txt"), Overwrite::All, ctx);
    assert!(wait(&job).is_empty());
    let names: Vec<String> = fs::read_dir(&base).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["A.txt"]);
    assert_eq!(fs::read_to_string(base.join("A.txt")).unwrap(), "conteúdo");
    let _ = fs::remove_dir_all(&base);
}

#[test]
#[cfg(windows)]
fn comando_com_aspas_e_acentos() {
    let base = tmp("cmd");
    fs::write(base.join("a b ção.txt"), "olá, mundo").unwrap();
    let out = fsutil::shell_command("type \"a b ção.txt\" && echo ação").current_dir(&base).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains("olá, mundo") && s.contains("ação"), "{s}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn menus_de_locais_respeitam_o_painel_escolhido() {
    use crate::app::{Action, App};
    use crate::ui::MenuItem;
    let base = tmp("menu-locais");
    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("teste.png")));
    app.cfg.hotlist.clear();
    for (side, menu) in [(0, 0), (1, 4)] {
        let recent = base.join(format!("recente-{side}"));
        let favorite = base.join(format!("favorito-{side}"));
        fs::create_dir(&recent).unwrap();
        fs::create_dir(&favorite).unwrap();
        app.panels[side] = Panel::new(recent.clone());
        assert!(app.panels[side].chdir(favorite.clone()));
        app.active = 1 - side;
        let other = app.panels[app.active].path.clone();
        let add = app.menu_items(menu).into_iter().find_map(|item| match item {
            MenuItem::Item { action: a @ Action::AddHotlist(_), .. } => Some(a),
            _ => None,
        }).unwrap();
        app.run_action(&ctx, add);
        assert!(app.cfg.hotlist.contains(&favorite));
        let items = app.menu_items(menu);
        let open = |path: &PathBuf| items.iter().find_map(|item| match item {
            MenuItem::Item { action: a @ Action::OpenPlace(_, p), .. } if p == path => Some(a.clone()),
            _ => None,
        }).unwrap();
        app.run_action(&ctx, open(&recent));
        assert_eq!(app.active, side);
        assert_eq!(app.panels[side].path, recent);
        app.run_action(&ctx, open(&favorite));
        assert_eq!(app.panels[side].path, favorite);
        assert_eq!(app.panels[1 - side].path, other);
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn menu_longo_rola_ate_o_ultimo_local_pelo_teclado() {
    use crate::app::App;
    use crate::theme::ThemeKind;
    let base = tmp("menu-rolagem");
    for theme in [ThemeKind::Native, ThemeKind::ModernDark, ThemeKind::Classic] {
        let ctx = egui::Context::default();
        let mut app = App::with_ctx(&ctx, Some(base.join("teste.png")));
        app.set_theme(&ctx, theme);
        app.cfg.hotlist = (0..40).map(|i| base.join(format!("pasta-{i}"))).collect();
        app.panels[1] = Panel::new(base.clone());
        app.menu = Some((4, 0));
        let last = app.menu_items(4).len() - 1;
        for i in 0..18 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760., 480.))),
                time: Some(i as f64 / 30.), ..Default::default()
            };
            if i == 3 {
                input.events.push(egui::Event::Key { key: egui::Key::ArrowUp, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
            }
            ctx.run_ui(input, |ui| app.frame_ui(ui)).textures_delta.clear();
        }
        assert_eq!(app.menu, Some((4, last)));
        let r = ctx.read_response(egui::Id::new(("menuitem", 4usize, last))).unwrap().rect;
        assert!(r.bottom() <= 480. && r.top() >= 0., "{theme:?}: {r:?}");
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn menu_superior_e_ctrl_x() {
    use crate::app::App;
    use crate::theme::ThemeKind;
    let base = tmp("menu");
    let (left, right) = (base.join("esq"), base.join("dir"));
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::write(left.join("so_aqui.txt"), "x").unwrap();

    for theme in [ThemeKind::Native, ThemeKind::Modern, ThemeKind::ModernDark] {
        let ctx = egui::Context::default();
        let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
        app.set_theme(&ctx, theme);
        app.panels[0].chdir(left.clone());
        app.panels[1].chdir(right.clone());
        app.active = 0;
        let mut time = 0.0;
        let mut frame = |app: &mut App, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
            out.textures_delta.clear();
        };
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);

        // clicar em "Arquivo" abre o mesmo menu do F9, navegável pelas setas
        let pos = ctx.read_response(egui::Id::new(("menutitle_gui", 1))).expect("título").rect.center();
        let btn = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![egui::Event::PointerMoved(pos)]);
        frame(&mut app, vec![btn(true)]);
        frame(&mut app, vec![btn(false)]);
        assert_eq!(app.menu.map(|m| m.0), Some(1), "{theme:?}");
        frame(&mut app, vec![key(egui::Key::ArrowRight)]);
        assert_eq!(app.menu.map(|m| m.0), Some(2), "{theme:?}");
        frame(&mut app, vec![key(egui::Key::Escape)]);
        assert!(app.menu.is_none(), "{theme:?}");

        // Windows/Linux: Ctrl+X chega como Event::Cut; depois "D" compara as pastas
        if cfg!(not(target_os = "macos")) {
            let ctrl = egui::Modifiers { ctrl: true, command: true, ..egui::Modifiers::NONE };
            frame(&mut app, vec![egui::Event::ModifiersChanged(ctrl), egui::Event::Cut]);
            assert!(app.pending_ctrl_x, "{theme:?}");
            frame(&mut app, vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE), key(egui::Key::D)]);
        } else {
            app.run_action(&ctx, crate::app::Action::Compare);
        }
        assert!(app.panels[0].marked.contains("so_aqui.txt"), "{theme:?}");
        assert!(matches!(app.modal, crate::app::Modal::Message { .. }));
        frame(&mut app, vec![key(egui::Key::Enter)]);
        assert!(app.modal.is_none(), "{theme:?}");
        frame(&mut app, vec![]);

        // O botão do painel inativo deve abrir o diálogo para aquele lado.
        let mut click_header = |app: &mut App, id: &str, idx: usize| {
            let pos = ctx.read_response(egui::Id::new((id, idx))).unwrap().rect.center();
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(app, vec![egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                }]);
            }
        };
        click_header(&mut app, "quick_cd", 1);
        assert_eq!(app.active, 1, "{theme:?}");
        assert!(matches!(app.modal, crate::app::Modal::QuickCd { .. }), "{theme:?}");
        if theme == ThemeKind::Native {
            app.modal = crate::app::Modal::None;
            click_header(&mut app, "dir_history", 0);
            assert_eq!(app.active, 0);
            assert!(matches!(app.modal, crate::app::Modal::DirHistory { .. }));
            app.modal = crate::app::Modal::None;
            click_header(&mut app, "panel_ssh", 1);
            assert!(matches!(&app.modal, crate::app::Modal::SshConnect(dlg) if dlg.side == 1));
        }
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn moderno_paineis_e_teclas_clicaveis() {
    use crate::app::{App, Modal};
    use crate::panel::ListMode;
    use crate::theme::ThemeKind;
    use egui::{Event, Id, Pos2, Rect, vec2};

    let base = tmp("moderno");
    let left = base.join("origem");
    let right = base.join("destino");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    for i in 0..25 {
        fs::write(left.join(format!("item-{i:02}.txt")), "abc").unwrap();
    }
    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("teste.png")));
    app.set_theme(&ctx, ThemeKind::Modern);
    app.panels = [Panel::new(left.clone()), Panel::new(right.clone())];
    let mut time = 0.0;
    let mut frame = |app: &mut App, size, events| {
        time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    };
    for size in [vec2(760., 480.), vec2(1024., 640.), vec2(1280., 800.)] {
        for mode in [ListMode::Brief, ListMode::Long, ListMode::Full] {
            app.panels[0].mode = mode;
            frame(&mut app, size, vec![]);
            frame(&mut app, size, vec![]);
            let g = &app.geom[0];
            assert!(g.rect.right() < app.geom[1].rect.left());
            assert!(g.list.width() > 200. && g.rows >= 4);
            assert_eq!(g.cols, if mode == ListMode::Brief { 2 } else { 1 });
            let i = if mode == ListMode::Brief { g.rows } else { 1 };
            let row = app.row_rect(0, i).unwrap();
            assert!(g.list.contains_rect(row));
            assert_eq!(app.hit_row(0, row.center()), Some(i));
        }
    }
    let mut click = |app: &mut App, pos: Pos2| {
        let size = vec2(1280., 800.);
        frame(app, size, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let btn = Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(app, size, vec![btn]);
        }
    };
    let header = app.geom[0].list.left_top() + vec2(60., -15.);
    click(&mut app, header);
    assert!(app.panels[0].reverse);
    let mark = app.row_rect(0, 1).unwrap().left_center() + vec2(10., 0.);
    click(&mut app, mark);
    let name = app.panels[0].entries[1].name.clone();
    assert!(app.panels[0].marked.contains(&name));
    let row = app.row_rect(0, 2).unwrap().center();
    click(&mut app, row);
    assert_eq!(app.panels[0].cursor, 2);
    let key = |n: usize| ctx.read_response(Id::new(("modern_key", n))).unwrap().rect.center();
    click(&mut app, key(9));
    assert!(app.menu.is_some());
    app.menu = None;
    click(&mut app, key(5));
    let Modal::CopyMove { items, dest, kind: OpKind::Copy, .. } = &app.modal else { panic!("F5 não abriu o diálogo de cópia") };
    assert_eq!(items, &[left.join(name)]);
    assert_eq!(dest, &right.to_string_lossy());
    let _ = fs::remove_dir_all(base);
}

#[test]
fn copia_pelo_teclado_com_conflito_e_cancelamento() {
    use crate::app::{Action, App};
    use egui::{Event, Key, Modifiers};
    let base = tmp("teclado");
    let (left, right) = (base.join("esq"), base.join("dir"));
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::write(left.join("a.txt"), "novo").unwrap();
    fs::write(right.join("a.txt"), "atual").unwrap();
    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
    app.panels = [Panel::new(left.clone()), Panel::new(right.clone())];
    app.panels[0].cursor = 1;
    let mut time = 0.0;
    let mut frame = |app: &mut App, events: Vec<Event>| {
        time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 640.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    };
    let key = |key, modifiers, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    let mut press = |app: &mut App, k, m| {
        frame(app, vec![key(k, m, true)]);
        frame(app, vec![key(k, m, false)]);
    };
    let wait_conflict = |app: &App| {
        for _ in 0..300 {
            if app.job.as_ref().unwrap().progress.lock().unwrap().conflict.is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("sem conflito");
    };

    app.run_action(&ctx, Action::Copy);
    press(&mut app, Key::Num0, Modifiers::NONE);
    press(&mut app, Key::B, Modifiers::ALT);
    press(&mut app, Key::Enter, Modifiers::NONE);
    assert!(app.job_bg, "Alt+B deve iniciar em segundo plano");
    wait_conflict(&app);
    // Esc pede confirmação; Esc de novo volta ao conflito sem cancelar
    press(&mut app, Key::Escape, Modifiers::NONE);
    assert!(app.confirm_cancel);
    press(&mut app, Key::Escape, Modifiers::NONE);
    assert!(!app.confirm_cancel);
    press(&mut app, Key::Num0, Modifiers::NONE);
    // o foco padrão é "Pular"
    press(&mut app, Key::Enter, Modifiers::NONE);
    for _ in 0..300 {
        if app.job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        press(&mut app, Key::Num0, Modifiers::NONE);
    }
    assert!(app.job.is_none());
    assert_eq!(fs::read_to_string(right.join("a.txt")).unwrap(), "atual");
    assert!(app.flash.as_ref().is_some_and(|f| f.0.contains("concluída")));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn compactar_seleciona_nome_sem_extensao() {
    use crate::app::{Action, App, Modal};
    let base = tmp("nome-zip");
    fs::write(base.join("notas.txt"), "x").unwrap();
    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
    app.panels = [Panel::new(base.clone()), Panel::new(base.clone())];
    app.panels[0].cursor = 1;
    app.run_action(&ctx, Action::Compress);
    for events in [vec![], vec![], vec![egui::Event::Text("novo".into())]] {
        let input = egui::RawInput { events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    }
    let Modal::Compress { name, .. } = &app.modal else { panic!("sem diálogo") };
    assert_eq!(name, "novo.zip");
    let _ = fs::remove_dir_all(&base);
}

fn write_zip(path: &std::path::Path, files: &[(&str, &[u8])]) {
    use std::io::Write;
    let mut zw = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, data) in files {
        zw.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(data).unwrap();
    }
    zw.add_symlink("atalho", "/etc", zip::write::SimpleFileOptions::default()).unwrap();
    zw.finish().unwrap();
}

#[test]
fn nomes_de_membros_inseguros_sao_recusados() {
    use crate::archive::safe_name;
    assert_eq!(safe_name("./a//b/"), Some("a/b".into()));
    for bad in ["../x", "a/../../x", "/etc/passwd", "a\\..\\x", "", "a\0b"] {
        assert_eq!(safe_name(bad), None, "{bad:?}");
    }
}

#[test]
fn zip_navega_como_pasta_e_volta_para_o_arquivo() {
    let base = tmp("zip-nav");
    let zip = base.join("pacote.zip");
    write_zip(&zip, &[("docs/sub/a.txt", b"ola"), ("b.txt", b"b"), ("../fora.txt", b"x")]);
    let mut p = Panel::new(base.clone());
    assert!(p.chdir(zip.clone()));
    let names = |p: &Panel| p.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&p), ["..", "docs", "atalho", "b.txt"]);
    assert_eq!(p.real_dir(), base);
    p.select_name("docs");
    let docs = p.current().unwrap().path.clone();
    assert!(p.chdir(docs));
    assert!(p.chdir("sub".into()));
    assert_eq!(p.path, zip.join("docs/sub"));
    assert_eq!(names(&p), ["..", "a.txt"]);
    p.go_parent();
    assert_eq!(p.current().unwrap().name, "sub");
    p.go_parent();
    p.go_parent();
    assert!(p.archive.is_none());
    assert_eq!(p.path, base);
    assert_eq!(p.current().unwrap().name, "pacote.zip");
    // apagado por fora: o painel volta para a pasta real
    assert!(p.chdir(zip.join("docs")));
    fs::remove_file(&zip).unwrap();
    p.reload();
    assert!(p.archive.is_none() && p.error.is_some());
    assert_eq!(p.path, base);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn zip_extrai_so_o_selecionado_sem_sair_do_destino() {
    use std::sync::Arc;
    let base = tmp("zip-copia");
    let zip = base.join("p.zip");
    write_zip(&zip, &[("docs/sub/a.txt", b"ola"), ("outro.txt", b"nao")]);
    let arc = Arc::new(crate::archive::Archive::open(&zip).unwrap());
    let out = base.join("out");
    fs::create_dir(&out).unwrap();
    let ctx = egui::Context::default();
    let copy = |item: &str, mode| {
        let job = jobs::start_archive_copy(arc.clone(), vec![zip.join(item)], out.clone(), mode, ctx.clone());
        wait(&job)
    };
    assert!(copy("docs", Overwrite::Ask).is_empty());
    assert_eq!(fs::read(out.join("docs/sub/a.txt")).unwrap(), b"ola");
    assert!(!out.join("outro.txt").exists());

    fs::write(out.join("docs/sub/a.txt"), "meu").unwrap();
    assert!(copy("docs", Overwrite::Skip).is_empty());
    assert_eq!(fs::read(out.join("docs/sub/a.txt")).unwrap(), b"meu");
    assert!(copy("docs", Overwrite::All).is_empty());
    assert_eq!(fs::read(out.join("docs/sub/a.txt")).unwrap(), b"ola");

    // links: os do arquivo não são criados e os do destino não são seguidos
    assert_eq!(copy("atalho", Overwrite::All).len(), 1);
    assert!(fs::symlink_metadata(out.join("atalho")).is_err());
    #[cfg(unix)]
    {
        let fora = base.join("fora");
        fs::create_dir(&fora).unwrap();
        fs::remove_dir_all(out.join("docs")).unwrap();
        std::os::unix::fs::symlink(&fora, out.join("docs")).unwrap();
        assert!(!copy("docs", Overwrite::All).is_empty());
        assert_eq!(fs::read_dir(&fora).unwrap().count(), 0);
    }
    assert!(fs::read_dir(&out).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn zip_aberto_e_somente_leitura_no_app() {
    use crate::app::{Action, App, Modal, Screen};
    let base = tmp("zip-app");
    let zip = base.join("p.zip");
    write_zip(&zip, &[("a.txt", b"conteudo")]);
    let ctx = egui::Context::default();
    let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
    app.panels = [Panel::new(base.clone()), Panel::new(base.clone())];
    app.panels[0].select_name("p.zip");
    app.enter_current();
    assert_eq!(app.panels[0].path, zip);
    app.panels[0].select_name("a.txt");
    app.enter_current();
    let Screen::Viewer(v) = &app.screen else { panic!("Enter deve visualizar") };
    assert_eq!(v.data, b"conteudo");
    app.screen = Screen::Panels;
    for a in [Action::Delete, Action::Move, Action::Edit, Action::Mkdir, Action::RenameHere] {
        app.modal = Modal::None;
        app.run_action(&ctx, a.clone());
        assert!(matches!(app.modal, Modal::Message { error: true, .. }), "{a:?}");
    }
    // destino dentro do próprio arquivo é recusado
    app.modal = Modal::None;
    let item = vec![zip.join("a.txt")];
    app.start_copy_move(&ctx, OpKind::Copy, item, zip.join("x").to_string_lossy().into(), Overwrite::All);
    assert!(app.job.is_none() && matches!(app.modal, Modal::Message { .. }));
    // com o ZIP no outro painel, nada local é copiado para "dentro" dele
    app.modal = Modal::None;
    app.active = 1;
    app.panels[1].select_name("p.zip");
    app.run_action(&ctx, Action::Copy);
    assert!(matches!(app.modal, Modal::Message { .. }));
    app.store_panel_config();
    assert_eq!(app.cfg.left.path.as_deref(), Some(base.as_path()));
    let results = app.panels[0].archive.as_ref().unwrap().find(&zip, "*.txt", false, false);
    assert_eq!(results.state.lock().unwrap().results, [zip.join("a.txt")]);
    fs::remove_dir_all(base).unwrap();
}

/// RAR5 mínimo, sem compressão (não há compactador RAR livre para gerar o teste).
fn rar5(name: &str, data: &[u8]) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        !data.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| (c >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(c & 1))))
    }
    fn block(body: &[u8]) -> Vec<u8> {
        let mut h = vec![body.len() as u8];
        h.extend(body);
        [crc32(&h).to_le_bytes().to_vec(), h].concat()
    }
    let mut file = vec![2, 2, data.len() as u8, 4, data.len() as u8, 0];
    file.extend(crc32(data).to_le_bytes());
    file.extend([0, 1, name.len() as u8]);
    file.extend(name.as_bytes());
    [b"Rar!\x1a\x07\x01\x00".to_vec(), block(&[1, 0, 0]), block(&file), data.to_vec(), block(&[5, 0, 0])].concat()
}

#[test]
fn rar_lista_le_e_extrai_sem_ferramenta_externa() {
    let base = tmp("rar");
    let rar = base.join("p.rar");
    fs::write(&rar, rar5("pasta/ação.txt", b"conteudo rar")).unwrap();
    let arc = std::sync::Arc::new(crate::archive::Archive::open(&rar).unwrap());
    assert!(arc.is_dir("pasta"));
    assert_eq!(arc.read_head("pasta/ação.txt", 100).unwrap(), b"conteudo rar");
    assert_eq!(arc.read_head("pasta/ação.txt", 4).unwrap(), b"cont");
    let job = jobs::start_archive_copy(arc, vec![rar.join("pasta")], base.join("copia"), Overwrite::All, egui::Context::default());
    assert!(wait(&job).is_empty());
    assert_eq!(fs::read(base.join("copia/ação.txt")).unwrap(), b"conteudo rar");
    let all = jobs::start_extract(base.join("p.rar"), base.join("tudo"), Overwrite::All, egui::Context::default());
    assert!(wait(&all).is_empty());
    assert_eq!(fs::read(base.join("tudo/pasta/ação.txt")).unwrap(), b"conteudo rar");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn jar_extrai_arquivos_validos_e_recusa_caminhos_inseguros() {
    let base = tmp("jar");
    let file = base.join("app.JAR");
    write_zip(&file, &[("META-INF/MANIFEST.MF", b"versao"), ("../fora.txt", b"nao")]);
    assert!(crate::archive::is_archive_name(&file));
    let mut p = Panel::new(base.clone());
    assert!(p.chdir(file.join("META-INF")));
    let job = jobs::start_extract(file, base.join("saida"), Overwrite::All, egui::Context::default());
    let errors = wait(&job);
    assert!(errors.iter().any(|s| s.contains("caminho inválido")));
    assert_eq!(fs::read(base.join("saida/META-INF/MANIFEST.MF")).unwrap(), b"versao");
    assert!(!base.join("fora.txt").exists());
    assert!(!base.join("saida/atalho").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn compactados_nativos_navegam_e_extraem() {
    use jobs::ArchiveFormat;
    let base = tmp("arquivos-nativos");
    let src = base.join("docs");
    fs::create_dir_all(src.join("vazia")).unwrap();
    fs::write(src.join("ação.txt"), "exemplo").unwrap();
    fs::write(src.join("zero"), []).unwrap();
    fs::write(src.join("b.bin"), vec![5; 100_000]).unwrap();
    let ctx = egui::Context::default();
    for format in ArchiveFormat::WRITABLE {
        let single = format == ArchiveFormat::Gzip;
        let input = if single { src.join("ação.txt") } else { src.clone() };
        let path = base.join(format!("dados{}", format.ext()));
        let pack = jobs::start_compress(vec![input], path.clone(), format, ctx.clone());
        assert_eq!(wait(&pack), Vec::<String>::new(), "{format:?}");
        let p = pack.progress.lock().unwrap();
        assert_eq!(p.done_bytes, p.total_bytes, "{format:?}");
        let dir = base.join(format!("saida-{format:?}"));
        if !single {
            let mut panel = Panel::new(base.clone());
            assert!(panel.chdir(path.join("docs")), "{format:?}: {:?}", panel.error);
            let arc = panel.archive.clone().unwrap();
            assert_eq!(arc.read_head("docs/ação.txt", 3).unwrap(), b"exe");
            assert!(arc.is_dir("docs/vazia"));
            let copy = jobs::start_archive_copy(arc, vec![path.join("docs/ação.txt")], dir.clone(), Overwrite::All, ctx.clone());
            assert_eq!(wait(&copy), Vec::<String>::new(), "{format:?}");
            assert_eq!(fs::read(&dir).unwrap(), b"exemplo");
            fs::remove_file(&dir).unwrap();
        }
        let unpack = jobs::start_extract(path, dir.clone(), Overwrite::All, ctx.clone());
        assert_eq!(wait(&unpack), Vec::<String>::new(), "{format:?}");
        let file = if single { "dados" } else { "docs/ação.txt" };
        assert_eq!(fs::read(dir.join(file)).unwrap(), b"exemplo");
        if !single {
            assert_eq!(fs::read(dir.join("docs/b.bin")).unwrap(), vec![5; 100_000]);
            assert!(dir.join("docs/vazia").is_dir());
            assert_eq!(fs::metadata(dir.join("docs/zero")).unwrap().len(), 0);
        }
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn tar_gzip_corrompido_nao_substitui_arquivo_e_cancelamento_remove_parcial() {
    use std::sync::atomic::Ordering;
    let root = tmp("tar-crc");
    let src = root.join("texto.txt");
    let archive = root.join("p.tar.gzip");
    let ctx = egui::Context::default();
    fs::write(&src, vec![4u8; 2_000_000]).unwrap();
    let pack = || jobs::start_compress(vec![src.clone()], archive.clone(), jobs::ArchiveFormat::TarGz, ctx.clone());
    let mut cancelled = pack();
    cancelled.set_paused(true);
    cancelled.cancel.store(true, Ordering::Relaxed);
    assert!(wait(&cancelled).is_empty());
    assert!(!archive.exists());
    assert!(wait(&pack()).is_empty());
    let mut data = fs::read(&archive).unwrap();
    let crc = data.len() - 8;
    data[crc] ^= 1;
    fs::write(&archive, data).unwrap();
    fs::write(&src, "original").unwrap();
    let job = jobs::start_extract(archive, root.clone(), Overwrite::All, ctx);
    assert!(!wait(&job).is_empty());
    assert_eq!(fs::read(src).unwrap(), b"original");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn tar_abre_e_visualiza_em_segundo_plano() {
    use crate::app::{App, Modal, Screen};
    let base = tmp("tar-app");
    let input = base.join("dado.txt");
    fs::write(&input, b"exemplo").unwrap();
    let ctx = egui::Context::default();
    let job = jobs::start_compress(vec![input], base.join("p.tgz"), jobs::ArchiveFormat::TarGz, ctx.clone());
    assert!(wait(&job).is_empty());
    let mut app = App::with_ctx(&ctx, Some(base.join("x.png")));
    app.panels[0] = Panel::new(base.clone());
    for name in ["p.tgz", "dado.txt"] {
        app.panels[0].select_name(name);
        app.enter_current();
        assert!(matches!(app.modal, Modal::ArchiveLoad { .. }));
        for _ in 0..100 {
            ctx.run_ui(Default::default(), |ui| app.frame_ui(ui)).textures_delta.clear();
            if app.modal.is_none() { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.modal.is_none());
    }
    let Screen::Viewer(v) = app.screen else { panic!("F3/Enter não abriu o visualizador") };
    assert_eq!(v.data, b"exemplo");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn compactacao_recusa_gzip_de_pasta_e_preserva_destino() {
    use jobs::ArchiveFormat::*;
    let base = tmp("compactar-invalido");
    let ctx = egui::Context::default();
    let out = base.join("exemplo.gz");
    assert!(!wait(&jobs::start_compress(vec![base.clone()], out.clone(), Gzip, ctx.clone())).is_empty());
    assert!(!out.exists());
    fs::write(&out, "original").unwrap();
    assert!(!wait(&jobs::start_compress(vec![base.clone()], out.clone(), TarGz, ctx)).is_empty());
    assert_eq!(fs::read(out).unwrap(), b"original");
    for name in ["Pasta.TAR.GZIP", "Pasta.tgz", "Pasta.tar.gz"] {
        assert_eq!(jobs::archive_kind(name), Some(TarGz));
        assert_eq!(jobs::archive_stem(name), "Pasta");
    }
    fs::remove_dir_all(base).unwrap();
}
