# Executa o cenário em janela temporária, sem ler nem gravar a área de transferência.
$ErrorActionPreference='Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    New-Item -ItemType Directory -Force logs | Out-Null
    cargo test --locked --manifest-path codigo/Cargo.toml --bin nexo texto_e_cores_na_janela -- --ignored --test-threads=1 *> logs/teste_texto.log
    if ($LASTEXITCODE) {throw 'Falha no teste. Verifique logs/teste_texto.log'}
} finally {Pop-Location}
