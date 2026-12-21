# Apenas consulta ferramentas instaladas. Não chama cargo nem instala componentes.
$ErrorActionPreference = 'Stop'
$pendencias = @()
foreach ($nome in 'git','rustup') {
    if (-not (Get-Command $nome -ErrorAction SilentlyContinue)) { $pendencias += $nome }
}
if ('rustup' -notin $pendencias) {
    $versao = (Get-Content (Join-Path $PSScriptRoot '../rust-toolchain.toml') -Raw).Split('"')[1]
    if (-not (rustup toolchain list | Select-String -SimpleMatch "$versao-x86_64-pc-windows-msvc")) {
        $pendencias += "Rust $versao para x64 MSVC"
    }
}
$pf = [Environment]::GetFolderPath('ProgramFilesX86')
$vswhere = Join-Path $pf 'Microsoft Visual Studio/Installer/vswhere.exe'
if (!(Test-Path -LiteralPath $vswhere) -or !(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)) {
    $pendencias += 'Ferramentas de C++ x64 do Visual Studio'
}
$sdk = Join-Path $pf 'Windows Kits/10'
if (!(Test-Path "$sdk/bin/*/x64/rc.exe") -or !(Test-Path "$sdk/Lib/*/um/x64/kernel32.lib") -or !(Test-Path "$sdk/Include/*/um/Windows.h")) {
    $pendencias += 'Windows SDK com bibliotecas, cabeçalhos e compilador de recursos'
}
if ($pendencias.Count) {throw ('Faltam componentes. ' + ($pendencias -join ', '))}
'Git, Rust MSVC, C++ e Windows SDK encontrados.'
