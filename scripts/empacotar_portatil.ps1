# A distribuição pode reaproveitar o mesmo binário já verificado no instalador.
param([switch]$UsarExecutavelValidado)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
if ($UsarExecutavelValidado) {
    $binario = Join-Path $raiz 'Nexo.exe'
    $versao = (Select-String -Path "$raiz/codigo/Cargo.toml" -Pattern '^version = "([^"]+)"$' | Select-Object -First 1).Matches[0].Groups[1].Value
} else {
    & (Join-Path $PSScriptRoot 'compilar.ps1')
    $release = Join-Path $raiz 'codigo/target/release'
    $versao = (Get-Content -LiteralPath "$release/versao.txt" -Raw).Trim()
    $binario = Join-Path $release 'nexo.exe'
}
if ($versao -notmatch '^\d+\.\d+\.\d+(-[a-z]+\.\d+)?$') { throw 'Versão inválida.' }
$destino = Join-Path $raiz 'builds'
[IO.Directory]::CreateDirectory($destino) | Out-Null
$zip = Join-Path $destino "Nexo-$versao.zip"
$temporario = Join-Path $destino ([IO.Path]::GetRandomFileName())
# Os ícones e texturas são incorporados ao executável pelo Rust.
$arquivo = [IO.Compression.ZipFile]::Open($temporario,'Create')
try {
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo,$binario,'Nexo.exe') | Out-Null
    $arquivo.CreateEntry('quadros/') | Out-Null
    $stream = $arquivo.CreateEntry('nexo_config.ini').Open()
    try { $stream.Write([Text.Encoding]::UTF8.GetBytes("pasta_quadros=quadros")) } finally { $stream.Dispose() }
} finally { $arquivo.Dispose() }
# Confere o binário após a compressão antes de publicar o ZIP.
$leitura = [IO.Compression.ZipFile]::OpenRead($temporario)
try {
    $stream = $leitura.GetEntry('Nexo.exe').Open()
    try { $hash = (Get-FileHash -InputStream $stream).Hash } finally { $stream.Dispose() }
    if ($hash -ne (Get-FileHash $binario).Hash) { throw 'Executável divergente.' }
} finally { $leitura.Dispose() }
[IO.File]::Move($temporario,$zip,$true)
$zip
