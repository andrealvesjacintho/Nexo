# Compila a versão travada a partir da raiz do script e preserva o diagnóstico em logs.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$flagsAnteriores = $env:CARGO_ENCODED_RUSTFLAGS
try {
    # Usa o diretório do script para localizar .cargo e a versão, mesmo com espaços.
    [IO.Directory]::CreateDirectory((Join-Path $PWD.Path "logs")) | Out-Null
    $versao = (Get-Content VERSAO.txt -Raw).Trim()
    $pacote = (cargo metadata --locked --no-deps --format-version 1 --manifest-path codigo/Cargo.toml | ConvertFrom-Json).packages[0]
    if ($LASTEXITCODE -or $pacote.version -ne $versao) {throw 'Versão divergente. Confira VERSAO.txt e Cargo.toml.'}
    # Mantém o runtime estático e omite diretórios locais, mesmo com espaços.
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static', '-C', 'strip=symbols',
        "--remap-path-prefix=$env:USERPROFILE=/perfil",
        "--remap-path-prefix=$($PWD.Path)=/nexo"
    ) -join [char]31
    cargo build --locked --release --bin nexo --manifest-path codigo/Cargo.toml --target-dir codigo/target *> logs/compilar.log
    if ($LASTEXITCODE) {throw 'Falha na compilação. Consulte logs/compilar.log'}
    Set-Content -LiteralPath codigo/target/release/versao.txt -Value $versao
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $flagsAnteriores
    Pop-Location
}
