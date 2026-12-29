//! Cliente SCP / SSH estilo WinSCP: perfis salvos, leitura do ~/.ssh/config,
//! navegação remota rápida com multiplexação SSH, autenticação por chave/agente
//! ou senha (via SSH_ASKPASS integrado) e transferência SCP em segundo plano.

use crate::fsutil::Entry;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static SESSION_SEQ: AtomicUsize = AtomicUsize::new(1);

fn run_cancelable(cmd: &mut Command, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if cancel.load(Ordering::Relaxed) {
        return Err("Operação cancelada".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| format!("Falha ao iniciar SSH/SCP: {e}"))?;
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    // Drenar os dois canais evita que o processo bloqueie com os buffers cheios.
    let status = std::thread::scope(|scope| {
        let output = scope.spawn(|| stdout.read_to_end(&mut out));
        let errors = scope.spawn(|| stderr.read_to_end(&mut err));
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                output.join().unwrap().map_err(|e| e.to_string())?;
                errors.join().unwrap().map_err(|e| e.to_string())?;
                return Ok(status);
            }
            if cancel.load(Ordering::Relaxed) {
                // O scp inicia seu próprio ssh. Encerra apenas a árvore desta operação.
                #[cfg(unix)]
                unsafe { libc::killpg(child.id() as libc::pid_t, libc::SIGKILL); }
                #[cfg(windows)]
                let _ = crate::fsutil::command("taskkill.exe")
                    .args(["/F", "/T", "/PID", &child.id().to_string()]).output();
                let _ = child.kill();
                child.wait().map_err(|e| e.to_string())?;
                return Err(String::from("Operação cancelada"));
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    })?;
    if !status.success() {
        let msg = String::from_utf8_lossy(if err.is_empty() { &out } else { &err });
        return Err(if msg.trim().is_empty() { format!("Falha SSH/SCP: {status}") } else { clean_ssh_error(msg.trim()) });
    }
    Ok(out)
}

/// No Windows prefere o OpenSSH do sistema: o `scp` do Git no PATH lê `C:\...` como host remoto.
fn bin(name: &str) -> String {
    if cfg!(windows) {
        if let Some(root) = std::env::var_os("SystemRoot") {
            let p = PathBuf::from(root).join("System32").join("OpenSSH").join(format!("{name}.exe"));
            if p.is_file() {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    name.to_string()
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct SshProfile {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub remote_path: String,
    pub key_path: String,
    pub accept_new_host: bool,
}

impl Default for SshProfile {
    fn default() -> Self {
        SshProfile {
            name: String::new(),
            host: String::new(),
            port: 22,
            user: String::new(),
            remote_path: "~".into(),
            key_path: String::new(),
            accept_new_host: true,
        }
    }
}

impl SshProfile {
    pub fn display_name(&self) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_string();
        }
        self.authority()
    }

    pub fn authority(&self) -> String {
        let h = self.host.trim();
        let u = self.user.trim();
        let base = if u.is_empty() { h.to_string() } else { format!("{u}@{h}") };
        if self.port != 22 && self.port != 0 {
            format!("{base}:{}", self.port)
        } else {
            base
        }
    }

    pub fn ssh_destination(&self) -> String {
        let h = self.host.trim();
        let u = self.user.trim();
        if u.is_empty() {
            h.to_string()
        } else {
            format!("{u}@{h}")
        }
    }
}

/// Sessão SSH/SCP ativa associada a um dos painéis.
#[derive(Debug)]
pub struct SshSession {
    pub profile: SshProfile,
    /// Senha mantida apenas em memória durante a sessão (nunca salva em disco).
    pub password: Option<String>,
    pub home_dir: String,
    /// Pasta privada (0700) da sessão: guarda o socket de multiplexação e o arquivo de senha.
    #[cfg(unix)]
    control_dir: Option<PathBuf>,
}

impl SshSession {
    pub fn new(profile: SshProfile, password: Option<String>) -> Self {
        #[cfg(unix)]
        let control_dir = create_private_dir();
        SshSession {
            profile,
            password: password.filter(|p| !p.is_empty()),
            home_dir: "/".into(),
            #[cfg(unix)]
            control_dir,
        }
    }

    pub fn label(&self) -> String {
        self.profile.authority()
    }

    pub fn header_path(&self, remote_path: &Path) -> String {
        format!("ssh://{}{}", self.profile.authority(), to_posix_str(remote_path))
    }

    fn common_ssh_args(&self, is_scp: bool) -> Vec<String> {
        let mut args = Vec::new();
        let port = if self.profile.port == 0 { 22 } else { self.profile.port };
        if is_scp {
            args.push("-P".into());
        } else {
            args.push("-p".into());
        }
        args.push(port.to_string());

        args.push("-o".into());
        args.push("ConnectTimeout=10".into());
        args.push("-o".into());
        args.push("ServerAliveInterval=30".into());

        if self.profile.accept_new_host {
            args.push("-o".into());
            args.push("StrictHostKeyChecking=accept-new".into());
        }

        if self.password.is_none() {
            args.push("-o".into());
            args.push("BatchMode=yes".into());
        } else {
            args.push("-o".into());
            args.push("NumberOfPasswordPrompts=1".into());
        }

        let kp = self.profile.key_path.trim();
        if !kp.is_empty() {
            let expanded = crate::app::expand_tilde(kp);
            args.push("-i".into());
            args.push(expanded.to_string_lossy().to_string());
        }

        #[cfg(unix)]
        if let Some(dir) = &self.control_dir {
            args.push("-o".into());
            args.push("ControlMaster=auto".into());
            args.push("-o".into());
            args.push("ControlPersist=10m".into());
            args.push("-o".into());
            args.push(format!("ControlPath={}", dir.join("s").display()));
        }

        args
    }

    fn with_auth_env<T>(&self, mut cmd: Command, run: impl FnOnce(&mut Command) -> Result<T, String>) -> Result<T, String> {
        let mut pw_guard: Option<PathBuf> = None;
        if let Some(pw) = &self.password {
            let exe = std::env::current_exe().map_err(|e| format!("Executável atual indisponível: {e}"))?;
            let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
            #[cfg(unix)]
            let base = self.control_dir.clone().unwrap_or_else(std::env::temp_dir);
            #[cfg(not(unix))]
            let base = std::env::temp_dir();
            let pw_path = base.join(format!("mrc-askpass-{}-{seq}.tmp", std::process::id()));
            write_private_file(&pw_path, pw.as_bytes())?;
            cmd.env("SSH_ASKPASS", exe);
            cmd.env("SSH_ASKPASS_REQUIRE", "force");
            cmd.env("DISPLAY", "mrc:0");
            cmd.env("MRC_SSH_ASKPASS", "1");
            cmd.env("MRC_SSH_PW_FILE", &pw_path);
            pw_guard = Some(pw_path);
        }
        let res = run(&mut cmd);
        if let Some(p) = pw_guard {
            let _ = std::fs::remove_file(p);
        }
        res
    }

    fn ssh_command(&self, remote_script: &str, tty: bool) -> Command {
        let mut cmd = crate::fsutil::command(&bin("ssh"));
        cmd.args(self.common_ssh_args(false));
        if tty {
            // Ao fechar o terminal, o servidor envia SIGHUP ao cp/mv/rm em primeiro plano.
            cmd.arg("-tt");
        }
        cmd.arg("--").arg(self.profile.ssh_destination()).arg(remote_script);
        cmd
    }

    pub fn exec_job(&self, script: &str, tty: bool, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
        self.with_auth_env(self.ssh_command(script, tty), |c| run_cancelable(c, cancel))
    }

    /// Executa um comando remoto via `ssh` (opcionalmente enviando bytes pela entrada padrão).
    pub fn exec_remote(&self, remote_script: &str, stdin_bytes: Option<&[u8]>) -> Result<Vec<u8>, String> {
        let mut cmd = self.ssh_command(remote_script, false);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        if stdin_bytes.is_some() {
            cmd.stdin(Stdio::piped());
        } else {
            cmd.stdin(Stdio::null());
        }

        self.with_auth_env(cmd, |c| {
            let mut child = c.spawn().map_err(|e| format!("Falha ao iniciar o cliente ssh do sistema: {e}"))?;
            if let Some(input) = stdin_bytes {
                if let Some(mut sin) = child.stdin.take() {
                    use std::io::Write;
                    sin.write_all(input).map_err(|e| format!("Erro enviando dados SSH: {e}"))?;
                }
            }
            let out = child.wait_with_output().map_err(|e| format!("Erro aguardando ssh: {e}"))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(if err.is_empty() {
                    format!("Falha SSH (código {:?})", out.status.code())
                } else {
                    clean_ssh_error(&err)
                });
            }
            Ok(out.stdout)
        })
    }

    /// Conecta ao servidor e retorna a sessão pronta + listagem inicial.
    pub fn connect(profile: SshProfile, password: Option<String>) -> Result<(SshSession, String, Vec<Entry>, Option<(u64, u64)>), String> {
        if profile.host.trim().is_empty() {
            return Err("Informe o endereço (Host ou IP) do servidor.".into());
        }
        let mut sess = SshSession::new(profile.clone(), password);
        if let Ok(home_raw) = sess.exec_remote("pwd", None) {
            let h = String::from_utf8_lossy(&home_raw).trim().to_string();
            if h.starts_with('/') {
                sess.home_dir = h;
            }
        }
        let init = profile.remote_path.trim();
        let target = if init.is_empty() || init == "~" {
            sess.home_dir.clone()
        } else if let Some(rest) = init.strip_prefix("~/") {
            format!("{}/{}", sess.home_dir.trim_end_matches('/'), rest)
        } else {
            init.to_string()
        };
        let (canon, entries, space) = sess.list_dir(&target)?;
        Ok((sess, canon, entries, space))
    }

    /// Lista uma pasta remota via SSH, retornando `(caminho_absoluto, entradas, espaço_disco)`.
    pub fn list_dir(&self, remote_dir: &str) -> Result<(String, Vec<Entry>, Option<(u64, u64)>), String> {
        let dir_expr = if remote_dir.trim().is_empty() || remote_dir.trim() == "~" {
            "$HOME".to_string()
        } else if let Some(rest) = remote_dir.trim().strip_prefix("~/") {
            format!("$HOME/{}", posix_quote(rest))
        } else {
            posix_quote(remote_dir)
        };

        // Script POSIX: usa python3 se disponível para metadados exatos; caso contrário cai para ls -la.
        let script = format!(
            "cd -- {dir_expr} || exit 1; \
             pwd; \
             df -Pk . 2>/dev/null | tail -n 1; \
             echo '__MRC_ENTRIES__'; \
             if command -v python3 >/dev/null 2>&1; then \
               python3 -c '
import os, stat
print(\"__FMT_PY__\")
for n in os.listdir(\".\"):
    if \"\\n\" in n or \"\\t\" in n:
        continue
    try:
        ls = os.lstat(n)
    except Exception:
        continue
    is_l = stat.S_ISLNK(ls.st_mode)
    st = ls
    lt = \"\"
    if is_l:
        try: lt = os.readlink(n)
        except Exception: lt = \"\"
        try: st = os.stat(n)
        except Exception: st = ls
    k = \"d\" if stat.S_ISDIR(st.st_mode) else \"f\"
    if is_l:
        k = \"L\" if k == \"d\" else \"l\"
    m = stat.S_IMODE(ls.st_mode)
    sz = 0 if k in (\"d\", \"L\") else int(st.st_size)
    mt = int(st.st_mtime)
    print(f\"{{k}}\\t{{m}}\\t{{sz}}\\t{{mt}}\\t{{n}}\\t{{lt}}\")
'; \
             else \
               echo '__FMT_LS__'; \
               LC_ALL=C ls -la 2>/dev/null; \
             fi"
        );

        let raw = self.exec_remote(&script, None)?;
        let text = String::from_utf8_lossy(&raw);
        let mut lines = text.lines();
        let canon = lines
            .next()
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with('/'))
            .ok_or_else(|| "Não foi possível obter o caminho da pasta remota.".to_string())?;

        let mut df_line = String::new();
        for l in lines.by_ref() {
            if l.trim() == "__MRC_ENTRIES__" {
                break;
            }
            df_line = l.to_string();
        }
        let space = parse_df_pk(&df_line);

        let fmt = lines.next().unwrap_or("").trim();
        let mut entries = Vec::new();
        if fmt == "__FMT_PY__" {
            for l in lines {
                let cols: Vec<&str> = l.splitn(6, '\t').collect();
                if cols.len() < 5 {
                    continue;
                }
                let kind = cols[0];
                let mode = cols[1].parse::<u32>().unwrap_or(0o644);
                let size = cols[2].parse::<u64>().unwrap_or(0);
                let mtime_secs = cols[3].parse::<u64>().ok();
                let name = cols[4].to_string();
                if name.is_empty() || name == "." || name == ".." {
                    continue;
                }
                let link_target = cols.get(5).map(|s| s.to_string()).filter(|s| !s.is_empty());
                let is_dir = matches!(kind, "d" | "L");
                let is_link = matches!(kind, "l" | "L");
                let is_exec = !is_dir && (mode & 0o111 != 0);
                let modified = mtime_secs.map(|s| UNIX_EPOCH + Duration::from_secs(s));
                let full_path = join_remote(&canon, &name);
                entries.push(Entry {
                    name,
                    path: PathBuf::from(full_path),
                    is_dir,
                    is_link,
                    link_target,
                    is_exec,
                    size,
                    modified,
                    mode,
                    is_parent: false,
                    hidden: false,
                    dir_size: None,
                });
            }
        } else {
            for l in lines {
                if let Some(e) = parse_ls_line(&canon, l) {
                    entries.push(e);
                }
            }
        }

        Ok((canon, entries, space))
    }

    pub fn mkdir(&self, remote_path: &str) -> Result<(), String> {
        let script = format!("mkdir -p -- {}", posix_quote(remote_path));
        self.exec_remote(&script, None).map(|_| ())
    }

    pub fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        let script = format!("mv -f -- {} {}", posix_quote(from), posix_quote(to));
        self.exec_remote(&script, None).map(|_| ())
    }

    pub fn delete_many(&self, paths: &[PathBuf], cancel: &AtomicBool) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        let args: Vec<String> = paths.iter().map(|p| posix_quote(&to_posix_str(p))).collect();
        let script = format!("rm -rf -- {}", args.join(" "));
        self.exec_job(&script, true, cancel).map(|_| ())
    }

    pub fn chmod_many(&self, paths: &[PathBuf], mode: u32) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        let args: Vec<String> = paths.iter().map(|p| posix_quote(&to_posix_str(p))).collect();
        let script = format!("chmod {:o} -- {}", mode & 0o7777, args.join(" "));
        self.exec_remote(&script, None).map(|_| ())
    }

    pub fn read_file(&self, remote_path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
        let rp = to_posix_str(remote_path);
        let script = format!("head -c {} -- {}", max_bytes, posix_quote(&rp));
        self.exec_remote(&script, None)
    }

    pub fn write_file(&self, remote_path: &Path, data: &[u8]) -> Result<(), String> {
        let rp = to_posix_str(remote_path);
        let tmp = format!("{rp}.mrc-tmp-{}", std::process::id());
        let script = format!("cat > {} && mv -f -- {} {}", posix_quote(&tmp), posix_quote(&tmp), posix_quote(&rp));
        self.exec_remote(&script, Some(data)).map(|_| ())
    }

    /// Uma consulta por lote. Sem Python, o SCP continua com progresso por item.
    pub fn transfer_sizes(&self, paths: &[PathBuf], allow_missing: bool, cancel: &AtomicBool) -> Option<Vec<u64>> {
        let args = paths.iter().map(|p| posix_quote(&to_posix_str(p))).collect::<Vec<_>>().join(" ");
        let missing = u8::from(allow_missing);
        let script = format!(r#"python3 -c '
import os, sys
for path in sys.argv[1:]:
    if {missing} and not os.path.exists(path):
        print(0)
    elif os.path.isdir(path):
        print(sum(os.lstat(os.path.join(root, f)).st_size
                  for root, _, files in os.walk(path) for f in files))
    else:
        print(os.stat(path).st_size)
' {args}"#);
        let out = self.exec_job(&script, false, cancel).ok()?;
        let sizes: Vec<u64> = std::str::from_utf8(&out).ok()?.lines()
            .map(str::parse).collect::<Result<_, _>>().ok()?;
        (sizes.len() == paths.len()).then_some(sizes)
    }

    /// Transfere um arquivo ou pasta local -> remoto (upload) via `scp`.
    pub fn scp_upload(&self, local_src: &Path, remote_dest: &str, cancel: &AtomicBool) -> Result<(), String> {
        let mut cmd = crate::fsutil::command(&bin("scp"));
        cmd.arg("-r").arg("-p");
        for a in self.common_ssh_args(true) {
            cmd.arg(a);
        }
        check_scp_remote_path(remote_dest)?;
        cmd.arg("--");
        cmd.arg(local_src);
        cmd.arg(format!("{}:{}", self.profile.ssh_destination(), remote_dest));
        self.with_auth_env(cmd, |c| run_cancelable(c, cancel)).map(|_| ())
    }

    /// Transfere um arquivo ou pasta remoto -> local (download) via `scp`.
    pub fn scp_download(&self, remote_src: &Path, local_dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
        let rp = to_posix_str(remote_src);
        let mut cmd = crate::fsutil::command(&bin("scp"));
        cmd.arg("-r").arg("-p");
        for a in self.common_ssh_args(true) {
            cmd.arg(a);
        }
        check_scp_remote_path(&rp)?;
        cmd.arg("--");
        cmd.arg(format!("{}:{}", self.profile.ssh_destination(), rp));
        cmd.arg(local_dest);
        self.with_auth_env(cmd, |c| run_cancelable(c, cancel)).map(|_| ())
    }
}

impl Drop for SshSession {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some(dir) = &self.control_dir {
            let socket = dir.join("s");
            if socket.exists() {
                let _ = Command::new("ssh")
                    .arg("-O")
                    .arg("exit")
                    .arg("-o")
                    .arg(format!("ControlPath={}", socket.display()))
                    .arg(self.profile.ssh_destination())
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

pub fn to_posix_str(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.is_empty() { "/".into() } else { s }
}

pub fn join_remote(dir: &str, name: &str) -> String {
    if name.starts_with('/') {
        return name.to_string();
    }
    let d = dir.trim_end_matches('/');
    if d.is_empty() {
        format!("/{name}")
    } else {
        format!("{d}/{name}")
    }
}

pub fn posix_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn clean_ssh_error(err: &str) -> String {
    let filtered: Vec<&str> = err
        .lines()
        .filter(|l| !l.starts_with("Warning: Permanently added"))
        .collect();
    if filtered.is_empty() {
        err.to_string()
    } else {
        filtered.join("\n")
    }
}

/// Cria uma pasta nova com permissão 0700 (falha se já existir, evitando pastas
/// plantadas por outro usuário). Prefere `XDG_RUNTIME_DIR`, que é privado por usuário.
#[cfg(unix)]
fn create_private_dir() -> Option<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(std::env::temp_dir);
    for _ in 0..8 {
        let id = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("mrc-{}-{id}", std::process::id()));
        if std::fs::DirBuilder::new().mode(0o700).create(&dir).is_ok() {
            return Some(dir);
        }
    }
    None
}

/// Recusa caminhos remotos com caracteres que o `scp` em modo legado entregaria ao
/// shell do servidor (injeção de comando).
pub fn check_scp_remote_path(path: &str) -> Result<(), String> {
    match path.chars().find(|c| matches!(c, '`' | '$' | ';' | '&' | '|' | '<' | '>' | '\n' | '\r')) {
        Some(c) => Err(format!("Caminho remoto com caractere não suportado em transferências SCP: {c:?}")),
        None => Ok(()),
    }
}

pub(crate) fn write_private_file(path: &Path, data: &[u8]) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| e.to_string())?;
        f.write_all(data).map_err(|e| e.to_string())
    }
    #[cfg(not(unix))]
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e| e.to_string())?;
        f.write_all(data).map_err(|e| e.to_string())
    }
}

fn parse_df_pk(line: &str) -> Option<(u64, u64)> {
    // Formato POSIX df -Pk: Filesystem 1024-blocks Used Available Capacity Mounted
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 4 {
        return None;
    }
    let total_kb = cols[1].parse::<u64>().ok()?;
    let avail_kb = cols[3].parse::<u64>().ok()?;
    Some((avail_kb.saturating_mul(1024), total_kb.saturating_mul(1024)))
}

fn parse_ls_line(dir: &str, line: &str) -> Option<Entry> {
    let line = line.trim_end();
    if line.is_empty() || line.starts_with("total ") {
        return None;
    }
    let mut parts = line.split_whitespace();
    let perms = parts.next()?;
    if perms.len() < 10 {
        return None;
    }
    let _links = parts.next()?;
    let _owner = parts.next()?;
    let _group = parts.next()?;
    let size = parts.next()?.parse::<u64>().unwrap_or(0);
    let _mon = parts.next()?;
    let _day = parts.next()?;
    let _time_or_year = parts.next()?;

    // Recupera o restante exato da linha para preservar espaços no nome
    let mut idx = 0usize;
    let bytes = line.as_bytes();
    for _ in 0..8 {
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
    }
    while idx < bytes.len() && bytes[idx] == b' ' {
        idx += 1;
    }
    let rest = &line[idx..];
    let first_ch = perms.chars().next()?;
    let is_link = first_ch == 'l';
    let (name, link_target) = if is_link {
        if let Some((n, t)) = rest.split_once(" -> ") {
            (n.to_string(), Some(t.to_string()))
        } else {
            (rest.to_string(), None)
        }
    } else {
        (rest.to_string(), None)
    };
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    let mode = perm_str_to_mode(perms);
    let is_dir = first_ch == 'd';
    let is_exec = !is_dir && (mode & 0o111 != 0);
    Some(Entry {
        path: PathBuf::from(join_remote(dir, &name)),
        name,
        is_dir,
        is_link,
        link_target,
        is_exec,
        size: if is_dir { 0 } else { size },
        modified: Some(SystemTime::now()),
        mode,
        is_parent: false,
        hidden: false,
        dir_size: None,
    })
}

fn perm_str_to_mode(s: &str) -> u32 {
    let ch: Vec<char> = s.chars().collect();
    if ch.len() < 10 {
        return 0o644;
    }
    let mut m = 0u32;
    let flags = [
        (1, 'r', 0o400),
        (2, 'w', 0o200),
        (3, 'x', 0o100),
        (3, 's', 0o4100),
        (4, 'r', 0o040),
        (5, 'w', 0o020),
        (6, 'x', 0o010),
        (6, 's', 0o2010),
        (7, 'r', 0o004),
        (8, 'w', 0o002),
        (9, 'x', 0o001),
        (9, 't', 0o1001),
    ];
    for (idx, c, bit) in flags {
        if ch[idx] == c {
            m |= bit;
        }
    }
    m
}

/// Lê servidores já configurados em `~/.ssh/config` para facilitar a conexão estilo WinSCP.
pub fn discover_ssh_config_hosts() -> Vec<SshProfile> {
    let Some(home) = crate::fsutil::home_dir() else {
        return vec![];
    };
    let Ok(text) = std::fs::read_to_string(home.join(".ssh/config")) else {
        return vec![];
    };
    let mut out = Vec::new();
    let mut current_aliases: Vec<String> = Vec::new();
    let mut hostname = String::new();
    let mut user = String::new();
    let mut port = 22u16;
    let mut identity = String::new();

    let flush = |out: &mut Vec<SshProfile>,
                 aliases: &[String],
                 hostname: &str,
                 user: &str,
                 port: u16,
                 identity: &str| {
        for alias in aliases {
            if alias.contains('*') || alias.contains('?') || alias.is_empty() {
                continue;
            }
            out.push(SshProfile {
                name: format!("{} (ssh/config)", alias),
                host: if hostname.is_empty() { alias.clone() } else { hostname.to_string() },
                port,
                user: user.to_string(),
                remote_path: "~".into(),
                key_path: identity.to_string(),
                accept_new_host: true,
            });
        }
    };

    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_ascii_whitespace() || c == '=');
        let key = parts.next().unwrap_or("").trim().to_lowercase();
        let val = parts.next().unwrap_or("").trim().trim_matches('"');
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "host" => {
                flush(&mut out, &current_aliases, &hostname, &user, port, &identity);
                current_aliases = val.split_whitespace().map(|s| s.to_string()).collect();
                hostname.clear();
                user.clear();
                port = 22;
                identity.clear();
            }
            "hostname" => hostname = val.to_string(),
            "user" => user = val.to_string(),
            "port" => port = val.parse().unwrap_or(22),
            "identityfile" if identity.is_empty() => identity = val.to_string(),
            _ => {}
        }
    }
    flush(&mut out, &current_aliases, &hostname, &user, port, &identity);
    out
}
