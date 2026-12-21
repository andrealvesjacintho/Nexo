# Publica o resultado de compilar.ps1 sem sobrescrever a configuração local.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $versao = (Get-Content VERSAO.txt -Raw).Trim()
    if ((Get-Content codigo/target/release/versao.txt -Raw).Trim() -ne $versao) {throw 'Execute compilar.ps1 para esta versão.'}
    # Atualiza também o executável de entrada na raiz.
    Copy-Item -LiteralPath codigo/target/release/nexo.exe -Destination Nexo.exe
    New-Item -ItemType Directory -Force builds/atual | Out-Null
    Copy-Item -LiteralPath codigo/target/release/nexo.exe -Destination "builds/atual/Nexo.exe"
    if (-not (Test-Path builds/atual/configuracao.json)) {Copy-Item configuracao.json builds/atual/}
} finally {Pop-Location}
