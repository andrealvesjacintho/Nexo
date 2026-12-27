# Executado no Windows descartável da validação, sem acesso a dados de usuários.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {throw 'Ambiente não isolado'}
$v=(Select-String -Path codigo/Cargo.toml -Pattern '^version = "([0-9.]+)"$' | Select-Object -First 1).Matches[0].Groups[1].Value
# Exercita a seleção real de destino e cliques apenas nas janelas deste ensaio descartável.
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class JanelaNexo {
    public delegate bool Visitar(IntPtr h,IntPtr x);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visitar cb,IntPtr x);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr pai,Visitar cb,IntPtr x);
    [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr win,out int pid);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr win);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder s,int n);
    static string Classe(IntPtr h){var s=new StringBuilder(128); GetClassName(h,s,s.Capacity);return s.ToString();}
    public static IntPtr Assistente(int pid) {
        IntPtr alvo=IntPtr.Zero;
        EnumWindows((h,x)=>{int p;GetWindowThreadProcessId(h,out p);
            if(p==pid&&Classe(h)=="#32770"&&GetDlgItem(h,1)!=IntPtr.Zero){alvo=h;return false;}
            return true;},IntPtr.Zero);return alvo;
    }
    public static IntPtr Pasta(IntPtr pai) {
        IntPtr campo=IntPtr.Zero;
        EnumChildWindows(pai,(h,x)=>{if(Classe(h)=="Edit" && GetDlgCtrlID(h)==1019){campo=h;return false;}return true;},IntPtr.Zero);return campo;
    }
    [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] static extern IntPtr TextoWin(IntPtr h,int msg,IntPtr n,StringBuilder b);
    public static string Texto(IntPtr h){
        var b=new StringBuilder(512);TextoWin(h,13,(IntPtr)b.Capacity,b);return b.ToString();
    }
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
    public static string Diagnostico(int pid){
        var s=new StringBuilder();
        EnumWindows((h,x)=>{ int p;GetWindowThreadProcessId(h,out p);
          if(p==pid&&Classe(h)=="#32770"){
            s.AppendLine(Texto(h));
            EnumChildWindows(h,(c,y)=>{
              var tipo=Classe(c);
              if(tipo=="Button"||tipo=="Edit"||tipo=="Static")
                s.AppendLine(GetDlgCtrlID(c)+" "+tipo+" "+IsWindowEnabled(c)+" "+Texto(c));
              return true;},IntPtr.Zero);
          }return true;},IntPtr.Zero);return s.ToString();
    }
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr win, int id);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr win,IntPtr after,string classe,string nome);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr win,int msg,IntPtr w,string texto);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr win,int msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr win,[Out] int[] r);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr win);
}
'@
function Iniciar-InstalacaoVisual {
    $p=Start-Process -FilePath "builds\Nexo-$v-Setup.exe" -WindowStyle Hidden -PassThru
    for($n=0;$n -lt 80;$n++){
        Start-Sleep -Milliseconds 200
        $p.Refresh()
        if($p.HasExited){throw 'O assistente saiu na primeira página'}
        $h=[JanelaNexo]::Assistente($p.Id)
        if($h -ne [intptr]::Zero -and [JanelaNexo]::GetDlgItem($h,1) -ne [intptr]::Zero){break}
    }
    if($h -eq [intptr]::Zero){throw 'Assistente sem janela'}
    Start-Sleep -Milliseconds 650
    [void][JanelaNexo]::PostMessage($h,0x0111,1,[JanelaNexo]::GetDlgItem($h,1))
    for($n=0;$n -lt 40;$n++){
        Start-Sleep -Milliseconds 200
        $entrada=[JanelaNexo]::Pasta($h)
        if([intptr]$entrada -ne [intptr]::Zero){break}
    }
    if([intptr]$entrada -eq [intptr]::Zero){[JanelaNexo]::Diagnostico($p.Id);throw 'Página de escolha do diretório não apareceu'}
    if([JanelaNexo]::SendMessage($entrada,12,0,$dir) -eq [intptr]::Zero){throw 'Não foi possível preencher o destino'}
    Start-Sleep -Milliseconds 650
    if([JanelaNexo]::Texto($entrada) -ne $dir -or ![JanelaNexo]::IsWindowEnabled([JanelaNexo]::GetDlgItem($h,1))){[JanelaNexo]::Diagnostico($p.Id);throw 'Destino não aceito pelo assistente'}
    [void][JanelaNexo]::PostMessage($h,0x0111,1,[JanelaNexo]::GetDlgItem($h,1))
    for($n=0;$n -lt 150;$n++){
        Start-Sleep -Milliseconds 250
        if(Test-Path -LiteralPath $chave){break}
        if($p.HasExited){throw "O assistente saiu, código $($p.ExitCode)"}
    }
    if(!(Test-Path -LiteralPath $chave)){[JanelaNexo]::Diagnostico($p.Id);throw 'O assistente não instalou no destino informado'}
    Start-Sleep -Seconds 1
    [void][JanelaNexo]::PostMessage($h,0x0111,1,[JanelaNexo]::GetDlgItem($h,1))
    if(!$p.WaitForExit(18000) -or $p.ExitCode -ne 0){throw 'O assistente não concluiu'}
    if((Get-ItemProperty -LiteralPath $chave).InstallLocation -ne $dir){throw 'Destino divergente'}
}
function Criar-QuadroNexo($p,$pasta) {
    $r=New-Object int[] 4
    $h=$p.MainWindowHandle
    [void][JanelaNexo]::GetClientRect($h,$r)
    $z=[JanelaNexo]::GetDpiForWindow($h)/96.0
    $pos=[int]($r[2]-140*$z)+[int](56*$z)*65536
    [void][JanelaNexo]::PostMessage($h,0x0200,0,$pos)
    [void][JanelaNexo]::PostMessage($h,0x0201,1,$pos)
    [void][JanelaNexo]::PostMessage($h,0x0202,0,$pos)
    Start-Sleep -Milliseconds 600
    [void][JanelaNexo]::PostMessage($h,0x0102,13,0)
    for($i=0;$i -lt 40;$i++){
        Start-Sleep -Milliseconds 250
        if(Test-Path -LiteralPath "$pasta\quadros\Quadro.nexo"){break}
    }
    if(!(Test-Path -LiteralPath "$pasta\quadros\Quadro.nexo")){throw "Quadro sintético fora do destino. Área $r, escala $z"}
}
$padrao=Join-Path $env:LOCALAPPDATA "Programs\Nexo\$v"
$dir=Join-Path $env:RUNNER_TEMP "Biblioteca individual çã\Nexo $v"
$inicio=Join-Path $env:RUNNER_TEMP "Abrir de outra pasta"
[void](New-Item -ItemType Directory -Path $inicio)
$documentos=Join-Path ([Environment]::GetFolderPath('MyDocuments')) "Nexo"
$vestigios=@($documentos,$padrao,"$env:APPDATA\Nexo","$env:LOCALAPPDATA\Nexo","$inicio\quadros","$inicio\nexo_config.ini")
function Conferir-Isolamento {
    foreach($path in $vestigios){if(Test-Path -LiteralPath $path){throw "Estado fora da biblioteca em $path"}}
}
Conferir-Isolamento
$chave="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nexo-$v"
$menu=Join-Path ([Environment]::GetFolderPath('Programs')) "Nexo $v.lnk"
if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $chave)) {throw 'Instalação anterior'}
function Instalar-Nexo {
    $setup=Start-Process -FilePath "builds\Nexo-$v-Setup.exe" -ArgumentList "/S /D=$dir" -WindowStyle Hidden -Wait -PassThru
    if($setup.ExitCode -ne 0) {throw 'Falha de instalação'}
    if(!(Test-Path $menu) -or !(Test-Path $chave) -or (Get-FileHash "$dir\Nexo.exe").Hash -ne (Get-FileHash Nexo.exe).Hash) {throw 'Instalação divergente'}
    if((Get-Content -LiteralPath "$dir\nexo_config.ini" -Raw).Trim() -ne 'pasta_quadros=quadros') {throw 'Biblioteca incorreta'}
}
# Um diretório ocupado precisa ser recusado antes de gravar qualquer arquivo ou chave.
$ocupada=Join-Path $env:RUNNER_TEMP "Pasta com conteúdo"
[void](New-Item -ItemType Directory -Path $ocupada)
[IO.File]::WriteAllText("$ocupada\Quadro.nexo","preservar")
$teste=Start-Process -FilePath "builds\Nexo-$v-Setup.exe" -ArgumentList "/S /D=$ocupada" -WindowStyle Hidden -PassThru -Wait
if($teste.ExitCode -eq 0 -or (Test-Path $chave) -or @(Get-ChildItem -Force -LiteralPath $ocupada).Count -ne 1 -or [IO.File]::ReadAllText("$ocupada\Quadro.nexo") -ne "preservar"){throw 'A pasta ocupada deveria ser recusada'}
Write-Output "Pasta ocupada preservada."
Iniciar-InstalacaoVisual
Write-Output "Pasta personalizada confirmada no assistente."
Instalar-Nexo
if ((Get-ChildItem -LiteralPath "$dir\quadros" -Force)) {throw 'Biblioteca não está vazia'}
function Conferir-Janela($base,$criar) {
    $p=Start-Process -FilePath "$base\Nexo.exe" -WorkingDirectory $inicio -PassThru -WindowStyle Hidden
    for($i=0;$i -lt 90;$i++){
        Start-Sleep -Milliseconds 200
        $p.Refresh()
        if($p.HasExited){throw "Processo encerrado $($p.ExitCode)"}
        if($p.MainWindowTitle -match 'Nexo' -and $p.Responding){break}
    }
    Start-Sleep -Seconds 1
    $p.Refresh()
    if($criar){Criar-QuadroNexo $p $base; Start-Sleep -Milliseconds 800}
    if($p.MainWindowTitle -notmatch 'Nexo' -or !$p.Responding -or !$p.CloseMainWindow() -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0){throw 'Falha de execução'}
}
Conferir-Janela $dir $true
Conferir-Isolamento
$hashInicial=(Get-FileHash "$dir\quadros\Quadro.nexo").Hash
$solto=Join-Path $env:RUNNER_TEMP 'Cópia sem configuração'
[void](New-Item -ItemType Directory -Path $solto)
Copy-Item -LiteralPath "$dir\Nexo.exe" -Destination $solto
Conferir-Janela $solto $true
Conferir-Isolamento
if((Get-FileHash "$dir\quadros\Quadro.nexo").Hash -ne $hashInicial){throw 'Biblioteca compartilhada'}
Write-Output 'O instalador respeitou a pasta escolhida e as duas cópias criaram quadros independentes.'
# Sentinelas de conteúdo conhecido verificam preservação, sem abrir arquivos como quadros reais.
$itens=@('amostra.nexo','amostra.bak.nexo','.preferencias.json')
foreach($nome in $itens){[IO.File]::WriteAllText("$dir\quadros\$nome",'{}')}
Instalar-Nexo
function Conferir-Dados {
    Conferir-Isolamento
    if((Get-FileHash "$dir\quadros\Quadro.nexo").Hash -ne $hashInicial){throw 'O quadro não foi preservado'}
    foreach($nome in $itens){if([IO.File]::ReadAllText("$dir\quadros\$nome") -ne '{}'){throw 'Dados alterados'}}
}
Conferir-Dados
$un=Start-Process -FilePath "$dir\Desinstalar.exe" -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
if($un.ExitCode -ne 0){throw 'Falha ao desinstalar'}
for($i=0;$i -lt 40 -and (Test-Path "$dir\Nexo.exe");$i++){Start-Sleep -Milliseconds 200}
if((Test-Path "$dir\Nexo.exe") -or (Test-Path $menu) -or (Test-Path $chave)){throw 'Remoção incompleta'}
Conferir-Dados
Write-Output 'Instalação, hash, execução, reinstalação e desinstalação com preservação de arquivos aprovadas.'
