# Test the Windows shell file-drop message against a disposable board.
param([switch]$SomenteTipo)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class NexoDrop {
 [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags,UIntPtr bytes);
 [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr handle);
 [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr handle);
 [DllImport("kernel32.dll")] static extern IntPtr GlobalFree(IntPtr handle);
 [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr w,IntPtr l);
 public static bool Drop(IntPtr hwnd,string file,int x,int y) {
   byte[] names=Encoding.Unicode.GetBytes(file+"\0\0");
   byte[] data=new byte[20+names.Length];
   Array.Copy(BitConverter.GetBytes(20),0,data,0,4);
   Array.Copy(BitConverter.GetBytes(x),0,data,4,4);
   Array.Copy(BitConverter.GetBytes(y),0,data,8,4);
   Array.Copy(BitConverter.GetBytes(1),0,data,16,4);
   Array.Copy(names,0,data,20,names.Length);
   IntPtr global=GlobalAlloc(0x42,(UIntPtr)data.Length);
   if(global==IntPtr.Zero)return false;
   IntPtr p=GlobalLock(global);
   Marshal.Copy(data,0,p,data.Length);
   GlobalUnlock(global);
   if(PostMessage(hwnd,0x233,global,IntPtr.Zero))return true;
   GlobalFree(global);
   return false;
 }
}
"@
# Reutiliza o emissor no ensaio sem abrir uma segunda janela.
if($SomenteTipo){return}
$root=(Get-Location).Path
$path=Join-Path $root ('codigo\target\mvp-smoke\drop-'+[guid]::NewGuid().ToString()+'.nexo')
$exe=Join-Path $root 'codigo\target\release\nexo.exe'
$p=Start-Process -FilePath $exe -ArgumentList ('"'+$path+'"') -PassThru
try {
 Start-Sleep -Milliseconds 900
 $p.Refresh()
 if ($p.MainWindowHandle -eq [IntPtr]::Zero) { throw 'Window missing' }
 $file=Join-Path $root 'recursos\nexo_pino.png'
 if (-not [NexoDrop]::Drop($p.MainWindowHandle,$file,300,280)){throw 'PostMessage failed'}
 Start-Sleep -Milliseconds 700
 $null=$p.CloseMainWindow()
 if (-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Close failed'}
 $result=(& (Join-Path $root 'codigo\target\debug\quadro_inspecao.exe') $path | ConvertFrom-Json)
 if ($result.assets -ne 1 -or $result.state.board.images.Count -ne 1) {throw 'The native file-drop message did not insert an image.'}
 Write-Output ('OK — native file drop, embedded asset, '+$result.integrity)
} finally {
 if (-not $p.HasExited){$null=$p.CloseMainWindow()}
}

