# Saves a PNG of the overlay window only (for development).
param([string]$Out = "$PSScriptRoot\..\snap.png", [string]$Name = "")
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
[StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Ri,B; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }
"@
[W]::SetProcessDPIAware() | Out-Null
$h = (Get-Process $(if ($Name) { $Name } else { @('claude-overlay', 'Claude overlay') }) -ErrorAction SilentlyContinue | Select-Object -First 1).MainWindowHandle; if ($null -eq $h) { $h = [IntPtr]::Zero }
if ($h -eq [IntPtr]::Zero) { Write-Error "overlay window not found"; exit 1 }
$r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null
$pad = 6; $r.L -= $pad; $r.T -= $pad; $r.Ri += $pad; $r.B += $pad
$w = $r.Ri - $r.L; $hh = $r.B - $r.T
$bmp = New-Object System.Drawing.Bitmap $w, $hh
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
"$($r.L),$($r.T) ${w}x${hh}"
