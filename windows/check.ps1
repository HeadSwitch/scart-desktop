# Installiert Scart auf einem echten Windows, startet es, sucht einen Film, spielt ihn ab und beendet es wieder. Laeuft im Release-Ablauf.
# Bilder davon stehen als Text im Protokoll, zwischen BILD und ENDE.
param([string]$Setup, [string]$Tests, [string]$Mesa)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name Api -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r); public struct RECT { public int L, T, R, B; }'
[void][Win.Api]::SetProcessDPIAware()
try { Set-DisplayResolution -Width 1600 -Height 1000 -Force } catch { "Aufloesung bleibt: $_" }

function Picture($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $all = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($all); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $small = New-Object System.Drawing.Bitmap $all, 1200, ([int](1200 * $b.Height / $b.Width))
  $jpeg = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
  $how = New-Object System.Drawing.Imaging.EncoderParameters 1; $how.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 62L
  $m = New-Object System.IO.MemoryStream; $small.Save($m, $jpeg, $how)
  "BILD $name"; [Convert]::ToBase64String($m.ToArray()) -split '(.{3000})' | Where-Object { $_ }; 'ENDE'
}
function Must($ok, $what) { if (-not $ok) { throw "Durchgefallen: $what" }; "ok  $what" }

if ($Tests) {
  $p = Start-Process $Tests -PassThru -Wait -RedirectStandardOutput tests.txt; Get-Content tests.txt
  Must ($p.ExitCode -eq 0) 'alle Tests unter Windows'
}

$p = Start-Process $Setup -PassThru; Start-Sleep 4; Picture 'installation'; Stop-Process $p -Force; Start-Sleep 1
$p = Start-Process $Setup '/S' -PassThru -Wait
$dir = "$env:LOCALAPPDATA\Programs\Scart"
Must ((Test-Path "$dir\scart.exe") -and (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Scart.lnk")) 'installiert, samt Startmenue'
$s = Start-Process "$dir\scart.exe" -PassThru; Start-Sleep 6; $s.Refresh()
Must (-not $s.HasExited -and $s.MainWindowTitle -eq 'Scart') 'ohne Grafiktreiber kommt ein Hinweis'; Picture 'ohne-treiber'; Stop-Process $s -Force; Start-Sleep 1
# Diese Rechner haben keine Grafikkarte, deshalb OpenGL aus Mesa daneben. In der Installation liegt es nicht.
$env:GALLIUM_DRIVER = 'llvmpipe'
Copy-Item "$Mesa\opengl32.dll", "$Mesa\libgallium_wgl.dll" $dir
"Vulkan auf diesem Rechner: $(Test-Path "$env:WINDIR\System32\vulkan-1.dll")"

$s = Start-Process "$dir\scart.exe" -PassThru -RedirectStandardError fehler.txt
[void]$s.Handle # sonst fehlt spaeter der Endcode
foreach ($i in 1..60) { Start-Sleep -Milliseconds 500; $s.Refresh(); if ($s.MainWindowTitle -eq 'Scart' -or $s.HasExited) { break } }
if ($s.HasExited -or $s.MainWindowTitle -ne 'Scart') {
  "Beendet: $($s.HasExited), Endcode: $(if ($s.HasExited) { '0x{0:X}' -f $s.ExitCode }), Titel: '$($s.MainWindowTitle)'"
  Get-Content fehler.txt; Picture 'fehler'
  Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Application Error' } -MaxEvents 2 -ErrorAction SilentlyContinue | ForEach-Object Message
}
Must (-not $s.HasExited -and $s.MainWindowTitle -eq 'Scart') "Fenster offen nach $($i / 2) s"
Start-Sleep 5; [void][Win.Api]::SetForegroundWindow($s.MainWindowHandle)
$r = New-Object Win.Api+RECT; [void][Win.Api]::GetWindowRect($s.MainWindowHandle, [ref]$r); "Fenster $($r.L),$($r.T) bis $($r.R),$($r.B)"
$w = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; "Frei neben der Taskleiste: $($w.Left),$($w.Top) bis $($w.Right),$($w.Bottom)"
Must ($r.L -ge $w.Left -and $r.T -ge $w.Top -and $r.R -le $w.Right -and $r.B -le $w.Bottom) 'Fenster liegt nicht unter der Taskleiste'
Picture 'start'
[System.Windows.Forms.SendKeys]::SendWait('nosf'); Start-Sleep 2; Picture 'suche'
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 7
[System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point (($r.L + $r.R) / 2), (($r.T + $r.B) / 2 + 40); Start-Sleep -Milliseconds 600
Picture 'film'
$s.Refresh(); Must (-not $s.HasExited) 'laeuft noch nach dem Abspielen'
# WinRT kennt nur die alte PowerShell.
powershell.exe -NoProfile -Command {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $wait = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
  function Await($what, $type) { $t = $wait.MakeGenericMethod($type).Invoke($null, @($what)); [void]$t.Wait(8000); $t.Result }
  $m = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
  foreach ($x in (Await $m::RequestAsync() $m).GetSessions()) {
    $t = Await $x.TryGetMediaPropertiesAsync() ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties, Windows.Media.Control, ContentType = WindowsRuntime])
    "Mediensteuerung von Windows: $($x.SourceAppUserModelId), $($t.Title), $($x.GetPlaybackInfo().PlaybackStatus)"
  }
}
"powercfg:"; powercfg /requests | Select-String -Pattern 'scart' -Context 1, 1
"Speicher: $([int]($s.WorkingSet64 / 1MB)) MB"
$again = Start-Process $Setup '/S' -PassThru -Wait
Must ($again.ExitCode -ne 0) 'Update wartet, solange Scart laeuft'
[System.Windows.Forms.SendKeys]::SendWait('^q'); [void]$s.WaitForExit(8000)
Must $s.HasExited 'beendet sich mit Strg+Q'
$store = Get-Content "$env:APPDATA\Scart\stand.json" -Raw | ConvertFrom-Json
Must ($store.progress.m2.position -gt 0) 'Stelle im Film gemerkt'
Remove-Item "$dir\opengl32.dll", "$dir\libgallium_wgl.dll"
Start-Process "$dir\uninstall.exe" '/S' -Wait; Start-Sleep 4
Must (-not (Test-Path $dir)) 'restlos deinstalliert'
Must (Test-Path "$env:APPDATA\Scart\stand.json") 'Verlauf bleibt'
