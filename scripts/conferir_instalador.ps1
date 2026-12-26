# Executado no Windows descartável da validação, sem acesso a dados de usuários.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {throw 'Ambiente não isolado'}
$v=(Select-String -Path codigo/Cargo.toml -Pattern '^version = "([0-9.]+)"$' | Select-Object -First 1).Matches[0].Groups[1].Value
$dir=Join-Path $env:LOCALAPPDATA "Programs\Nexo\$v"
$chave="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nexo-$v"
$menu=Join-Path ([Environment]::GetFolderPath('Programs')) "Nexo\Nexo $v.lnk"
if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $chave)) {throw 'Instalação anterior'}
function Instalar-Nexo {
    $setup=Start-Process -FilePath "builds\Nexo-$v-Setup.exe" -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
    if($setup.ExitCode -ne 0) {throw 'Falha de instalação'}
    if(!(Test-Path $menu) -or !(Test-Path $chave) -or (Get-FileHash "$dir\Nexo.exe").Hash -ne (Get-FileHash Nexo.exe).Hash) {throw 'Instalação divergente'}
    if((Get-Content -LiteralPath "$dir\nexo_config.ini" -Raw).Trim() -ne 'pasta_quadros=quadros') {throw 'Biblioteca incorreta'}
}
Instalar-Nexo
if ((Get-ChildItem -LiteralPath "$dir\quadros" -Force)) {throw 'Biblioteca não está vazia'}
function Conferir-Janela {
    $p=Start-Process -FilePath "$dir\Nexo.exe" -WorkingDirectory $env:RUNNER_TEMP -PassThru -WindowStyle Hidden
    for($i=0;$i -lt 90;$i++){
        Start-Sleep -Milliseconds 200
        $p.Refresh()
        if($p.HasExited){throw "Processo encerrado $($p.ExitCode)"}
        if($p.MainWindowTitle -match 'Nexo' -and $p.Responding){break}
    }
    Start-Sleep -Seconds 1
    $p.Refresh()
    if($p.MainWindowTitle -notmatch 'Nexo' -or !$p.Responding -or !$p.CloseMainWindow() -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0){throw 'Falha de execução'}
}
Conferir-Janela
# Sentinelas de conteúdo conhecido verificam preservação, sem abrir arquivos como quadros reais.
$itens=@('amostra.nexo','amostra.bak.nexo','.preferencias.json')
foreach($nome in $itens){[IO.File]::WriteAllText("$dir\quadros\$nome",'{}')}
Instalar-Nexo
function Conferir-Dados {
    foreach($nome in $itens){if([IO.File]::ReadAllText("$dir\quadros\$nome") -ne '{}'){throw 'Dados alterados'}}
}
Conferir-Dados
$un=Start-Process -FilePath "$dir\Desinstalar.exe" -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
if($un.ExitCode -ne 0){throw 'Falha ao desinstalar'}
for($i=0;$i -lt 40 -and (Test-Path "$dir\Nexo.exe");$i++){Start-Sleep -Milliseconds 200}
if((Test-Path "$dir\Nexo.exe") -or (Test-Path $menu) -or (Test-Path $chave)){throw 'Remoção incompleta'}
Conferir-Dados
Write-Output 'Instalação, hash, execução, reinstalação e desinstalação com preservação de arquivos aprovadas.'
