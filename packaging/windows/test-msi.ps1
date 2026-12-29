param([Parameter(Mandatory)][ValidateSet('x64', 'arm64')][string]$Arch)
$ErrorActionPreference = 'Stop'
$msi = (Resolve-Path "dist/midnight-rust-commander_windows-$Arch-*.msi").Path
$app = Join-Path $env:ProgramFiles 'Midnight Rust Commander'
$shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Midnight Rust Commander.lnk'
$icon = Join-Path $env:RUNNER_TEMP "mrc-test-$Arch.png"

function Invoke-Installer($action) {
    $process = Start-Process msiexec.exe -ArgumentList "$action `"$msi`" /qn /norestart" -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "msiexec $action falhou: $($process.ExitCode)" }
}

Invoke-Installer '/i'
try {
    if (!(Test-Path $shortcut)) { throw 'Atalho ausente no menu Iniciar' }
    $exe = Join-Path $app 'midnight-rust-commander.exe'
    $process = Start-Process $exe -ArgumentList "--export-icon `"$icon`"" -PassThru -Wait
    if ($process.ExitCode -ne 0 -or !(Test-Path $icon)) { throw 'Falha ao executar o aplicativo instalado' }
    $formats = & (Join-Path $app '7z.exe') i
    if ($LASTEXITCODE -ne 0 -or !($formats -match 'Rar5')) { throw '7-Zip sem suporte a RAR5' }
} finally {
    Invoke-Installer '/x'
}
if ((Test-Path $app) -or (Test-Path $shortcut)) { throw 'Desinstalação incompleta' }
