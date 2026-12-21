param([string]$Board,[string]$Out,[string]$Actions="",[string]$exe="codigo\target\release\nexo.exe",[switch]$Title,[int]$Left=10,[int]$Width=1200,[int]$Height=800,[Drawing.Graphics]$Painel,[int]$Faixa=0,[switch]$SomenteEventos,[Drawing.Graphics]$Resumo)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class Shot {
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [StructLayout(LayoutKind.Sequential)] public struct POINT {public int X,Y;}
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref POINT p);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
 [StructLayout(LayoutKind.Sequential)] public struct RECT {public int L,T,R,B;}
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int cx,int cy,uint flags);
}
"@
function Send-BoardEvent([int]$kind,[int]$x,[int]$y,[int]$key=0) {
 [Shot]::SendMessage($h,$kind,[IntPtr]$key,[IntPtr](($y -shl 16) -bor ($x -band 65535))) | Out-Null
}
# Sem argumento, a versão portátil precisa descobrir o INI sozinha.
$inicio=@{FilePath=(Resolve-Path $exe).Path;PassThru=$true}
if($Board){$inicio.ArgumentList='"'+$Board+'"'}
if($Actions.Contains('imagem,') -and !('NexoDrop' -as [type])){& (Join-Path $PSScriptRoot 'teste_arrastar_soltar.ps1') -SomenteTipo}
$p=Start-Process @inicio
$restore=$null
$oldDpi=[Shot]::SetThreadDpiAwarenessContext([IntPtr](-4))
try {
 # A versão de depuração pode demorar para criar a janela nativa.
 for ($tentativa=0;$tentativa -lt 100;$tentativa++){
  Start-Sleep -Milliseconds 100
  $p.Refresh()
  $h=$p.MainWindowHandle
  if ($h.ToInt64() -or $p.HasExited){break}
 }
 Start-Sleep -Milliseconds 650
 if (!$h.ToInt64()){throw "Janela indisponível"}
 # A 0.4.2 abre na tela inteira. Restaura a janela para medir o cliente.
 if($Resumo){
   $area=New-Object Shot+RECT
   [Shot]::GetClientRect($h,[ref]$area)|Out-Null
   Write-Output "Cliente inicial $($area.R) x $($area.B)"
   Send-BoardEvent 256 0 0 122
   Start-Sleep -Milliseconds 400
 }
 $dpiBefore=[Shot]::GetDpiForWindow($h)
 [Shot]::SetWindowPos($h,[IntPtr]::Zero,$Left,10,$Width,$Height,20) | Out-Null
 Start-Sleep -Milliseconds 350
 $dpiAfter=[Shot]::GetDpiForWindow($h)
 Write-Output "DPI da janela $dpiBefore -> $dpiAfter"
 if ($dpiBefore -ne $dpiAfter) {
   [Shot]::SetWindowPos($h,[IntPtr]::Zero,$Left,10,$Width,$Height,20) | Out-Null
   Start-Sleep -Milliseconds 200
 }
 $botao=0
 foreach($item in $Actions.Split(';')){
  if(!$item){continue}
  $a=$item.Split(',')
  # Monta uma imagem única com recortes do cliente, sem salvar intermediários.
  if($Resumo -and $a[0] -eq 'parte'){
   $r=New-Object Shot+RECT
   [Shot]::GetClientRect($h,[ref]$r)|Out-Null
   $bmp=[Drawing.Bitmap]::new($r.R,$r.B)
   $g=[Drawing.Graphics]::FromImage($bmp)
   $dc=$g.GetHdc()
   try {if(![Shot]::PrintWindow($h,$dc,3)){throw 'Falha na captura'}} finally {$g.ReleaseHdc($dc);$g.Dispose()}
   $dest=[Drawing.Rectangle]::new($a[5],$a[6],$a[3],$a[4])
   $Resumo.DrawImage($bmp,$dest,[int]$a[1],[int]$a[2],[int]$a[3],[int]$a[4],[Drawing.GraphicsUnit]::Pixel)
   $bmp.Dispose()
   continue
  }
  if($a[0] -eq 'p'){
   $restore=New-Object Shot+POINT
   $pt=New-Object Shot+POINT
   $pt.X=[int]$a[1];$pt.Y=[int]$a[2];$aPosX=$pt.X;$aPosY=$pt.Y
   [Shot]::GetCursorPos([ref]$restore)|Out-Null
   [Shot]::ClientToScreen($h,[ref]$pt)|Out-Null
   [Shot]::SetCursorPos($pt.X,$pt.Y)|Out-Null
   Send-BoardEvent 512 $a[1] $a[2]
   continue
  }
  if($a[0] -in @('dup','grupo','trava')){
   Add-Type -AssemblyName System.Windows.Forms
   [Shot]::SetForegroundWindow($h) | Out-Null
   if ([Shot]::GetForegroundWindow() -ne $h) {throw 'Janela do Nexo sem foco.'}
   # Atalhos só na janela sintética que recebeu o foco.
   $teclas=@{dup='^d';grupo='^g';trava='^l'}
   [System.Windows.Forms.SendKeys]::SendWait($teclas[$a[0]])
   Start-Sleep -Milliseconds 200
   continue
  }
  # Imagem de ensaio via arrastar e soltar, sem clipboard.
  if($a[0] -eq 'imagem'){if(![NexoDrop]::Drop($h,(Resolve-Path 'recursos/nexo_pino.png').Path,[int]$a[1],[int]$a[2])){throw 'Falha ao soltar'};continue}
  if($a[0] -eq 'u'){$botao=0;Send-BoardEvent 514 $a[1] $a[2];continue}
  if($a[0] -eq 'm'){Send-BoardEvent 512 $a[1] $a[2] $botao;continue}
  if($a[0] -eq 'd'){$botao=1;Send-BoardEvent 513 $a[1] $a[2] 1;continue}
  if($a[0] -eq 'dbl'){Send-BoardEvent 515 $a[1] $a[2] 1;Send-BoardEvent 514 $a[1] $a[2];continue}
  if($a[0] -eq 'char'){Send-BoardEvent 0x102 0 0 $a[1];continue}
  if($a[0] -eq 'k'){Send-BoardEvent 0x100 0 0 $a[1];continue}
  if($a[0] -eq 't'){foreach($letter in $a[1].ToCharArray()){Send-BoardEvent 0x102 0 0 ([int]$letter)};continue}
  if($a[0] -eq 'w'){Start-Sleep -Milliseconds $a[1];continue}
  Send-BoardEvent 513 $a[0] $a[1] 1
  if ($a.Count -gt 2) {Send-BoardEvent 512 $a[2] $a[3] 1;Send-BoardEvent 514 $a[2] $a[3]}
  else {Send-BoardEvent 514 $a[0] $a[1]}
  Start-Sleep -Milliseconds 90
 }
 Start-Sleep -Milliseconds 350
 if ($SomenteEventos) {return}
 # Painel único da Etapa 6, sem arquivos intermediários. Mantém pixels nativos.
 foreach($estado in 0..([int]($null -ne $Painel))){
 $r=New-Object Shot+RECT
 $flags=3
 if ($Title) {
    $flags=2
    [Shot]::GetWindowRect($h,[ref]$r) | Out-Null
 } else { [Shot]::GetClientRect($h,[ref]$r) | Out-Null }
 $bmp=New-Object Drawing.Bitmap ($r.R-$r.L),($r.B-$r.T)
 $g=[Drawing.Graphics]::FromImage($bmp)
 $dc=$g.GetHdc()
 try {
    if (![Shot]::PrintWindow($h,$dc,$flags)) {throw 'Captura da janela indisponível'}
 } finally { $g.ReleaseHdc($dc) }
 # PrintWindow omite o ponteiro. Registra a posição real somente no ensaio de foco.
 if ($null -ne $restore) {
  Add-Type -AssemblyName System.Windows.Forms
  $pos=New-Object Shot+POINT
  [Shot]::GetCursorPos([ref]$pos)|Out-Null
  if ($pos.X -eq $pt.X -and $pos.Y -eq $pt.Y) {
   $cursor=[System.Windows.Forms.Cursors]::Arrow
   $cursor.Draw($g,[Drawing.Rectangle]::new([int]$aPosX,[int]$aPosY,$cursor.Size.Width,$cursor.Size.Height))
  }
 }
 $g.Dispose()
 if($Painel){
   $Painel.DrawImageUnscaled($bmp,$estado*1190,$Faixa+34)
   if(!$estado){
    $escala=[double]$env:NEXO_TEST_DPI/96
    Send-BoardEvent 513 (40*$escala) (38*$escala) 1
    Send-BoardEvent 514 (40*$escala) (38*$escala)
    Start-Sleep -Milliseconds 1600
    $x=$bmp.Width-128*$escala
    Send-BoardEvent 513 $x (34*$escala) 1
    Send-BoardEvent 514 $x (34*$escala)
    Send-BoardEvent 512 4 4
    Start-Sleep -Milliseconds 550
   }
 } else {$bmp.Save($Out,[Drawing.Imaging.ImageFormat]::Png)}
 $bmp.Dispose()
 }
}finally{
 if($null -ne $restore){
  $now=New-Object Shot+POINT
  [Shot]::GetCursorPos([ref]$now)|Out-Null
  if($now.X -eq $pt.X -and $now.Y -eq $pt.Y){[Shot]::SetCursorPos($restore.X,$restore.Y)|Out-Null}
 }
 [Shot]::SetThreadDpiAwarenessContext($oldDpi)|Out-Null
 if(!$p.HasExited){$null=$p.CloseMainWindow();if(!$p.WaitForExit(6000)){throw "Falha ao fechar"}}
 if($p.ExitCode -ne 0){throw "Saída com erro $($p.ExitCode)"}
}