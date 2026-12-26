# Compila a revisão atual e monta um pacote independente da biblioteca pessoal.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
& (Join-Path $PSScriptRoot 'compilar.ps1')
$release = Join-Path $raiz 'codigo/target/release'
$versao = (Get-Content -LiteralPath "$release/versao.txt" -Raw).Trim()
if ($versao -notmatch '^\d+\.\d+\.\d+(-[a-z]+\.\d+)?$') { throw 'Versão inválida.' }
$destino = Join-Path $raiz 'builds'
[IO.Directory]::CreateDirectory($destino) | Out-Null
$zip = Join-Path $destino "Nexo-$versao.zip"
$temporario = Join-Path $destino ([IO.Path]::GetRandomFileName())
# Os ícones e texturas são incorporados ao executável pelo Rust.
$arquivo = [IO.Compression.ZipFile]::Open($temporario,'Create')
try {
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo,"$release/nexo.exe",'Nexo.exe') | Out-Null
    $arquivo.CreateEntry('quadros/') | Out-Null
    $stream = $arquivo.CreateEntry('nexo_config.ini').Open()
    try { $stream.Write([Text.Encoding]::UTF8.GetBytes("pasta_quadros=quadros")) } finally { $stream.Dispose() }
} finally { $arquivo.Dispose() }
# Confere o binário após a compressão antes de publicar o ZIP.
$leitura = [IO.Compression.ZipFile]::OpenRead($temporario)
try {
    $stream = $leitura.GetEntry('Nexo.exe').Open()
    try { $hash = (Get-FileHash -InputStream $stream).Hash } finally { $stream.Dispose() }
    if ($hash -ne (Get-FileHash "$release/nexo.exe").Hash) { throw 'Executável divergente.' }
} finally { $leitura.Dispose() }
[IO.File]::Move($temporario,$zip,$true)
$zip
