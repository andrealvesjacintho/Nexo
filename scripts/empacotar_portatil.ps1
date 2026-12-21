# Gera o ZIP só com a lista permitida. Não lê a biblioteca nem a configuração pessoal.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$versao = (cargo metadata --locked --no-deps --format-version 1 --manifest-path (Join-Path $raiz 'codigo/Cargo.toml') | ConvertFrom-Json).packages[0].version
if ($LASTEXITCODE -or !$versao) {throw "Versão indisponível."}
$release = Join-Path $raiz 'codigo/target/release'
if ((Get-Content -LiteralPath (Join-Path $release 'versao.txt') -Raw).Trim() -ne $versao) {throw 'Execute compilar.ps1 primeiro.'}
$destino = Join-Path $raiz 'builds'
[IO.Directory]::CreateDirectory($destino) | Out-Null
$zip = Join-Path $destino "Nexo-portatil.zip"
$temporario = Join-Path $destino ([IO.Path]::GetRandomFileName())
# UTF-8 sem BOM, inclusive para o INI mínimo.
function Add-NexoTexto($arquivo,$nome,$texto) {
    $stream = $arquivo.CreateEntry($nome).Open()
    try { $stream.Write([Text.Encoding]::UTF8.GetBytes($texto)) } finally { $stream.Dispose() }
}
$arquivo = [IO.Compression.ZipFile]::Open($temporario,'Create')
try {
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo,(Join-Path $release 'nexo.exe'),'Nexo.exe') | Out-Null
    Add-NexoTexto $arquivo 'nexo_config.ini' ("pasta_quadros=quadros" + [Environment]::NewLine)
    $arquivo.CreateEntry('quadros/') | Out-Null
    Add-NexoTexto $arquivo 'LEIA-ME_PORTATIL.txt' @"
Nexo $versao para Windows x64
Extraia todo o ZIP em uma pasta gravável, mantenha nexo_config.ini junto de Nexo.exe e abra o executável.
Em um quadro, abra os três pontos da lateral e escolha Associar arquivos .nexo para habilitar o duplo clique neste usuário. Se necessário, use Abrir com > Nexo > Sempre. Refaça após mover a pasta. Use Remover associação antes de retirar o aplicativo. Por padrão o Registro permanece intacto. Arquivos externos são editados no local.
Seus quadros e preferências ficam na pasta quadros. Sem o INI, vale a configuração local do PC.
Para fazer backup, feche o Nexo e copie a pasta quadros inteira, inclusive os arquivos ocultos.
Para atualizar, feche o aplicativo, faça o backup e extraia a nova versão em outra pasta.
Copie a pasta quadros salva para a pasta nova e confira a biblioteca antes de descartar a versão antiga.
"@
} finally { $arquivo.Dispose() }
[IO.File]::Move($temporario,$zip,$true)
$zip
