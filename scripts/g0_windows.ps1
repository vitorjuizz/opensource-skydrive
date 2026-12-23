# Suites AV-UIA-05, AV-PRI-01, AV-PRI-04 and AV-PRI-05 on a real Windows desktop.
# Needs administrator only to read the network audit of the system. Run it on a
# disposable machine: it turns that audit on. The product runs as a common process.
param([string]$Report = 'g0-report.json', [int]$Rounds = 4)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$exe = 'target/release/examples/g0_session.exe'
$work = Join-Path ([IO.Path]::GetTempPath()) "ossk-g0-$PID"
[void](New-Item -ItemType Directory $work)
$bait = "rotuloisca$([guid]::NewGuid().ToString('N'))"
$value = "valorisca$([guid]::NewGuid().ToString('N'))"
$env:OSSK_BAITS = "$bait,$value"
$env:OSSK_MARKER = Join-Path $work 'marker.txt'
$titles = 'OSSK G0 WinForms', 'OSSK G0 WPF', 'OSSK G0 Navegador'
$failures = New-Object Collections.Generic.List[string]
$fixtures = @()

function Network-Events([int]$Process, [datetime]$Since) {
  # 5154 listen, 5156 allowed, 5157 blocked, 5158 bind.
  $audit = @(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 5154, 5156, 5157, 5158; StartTime = $Since } -ErrorAction SilentlyContinue | Where-Object { [int64]$_.Properties[0].Value -eq $Process })
  $dns = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-DNS-Client/Operational'; StartTime = $Since } -ErrorAction SilentlyContinue | Where-Object { $_.ProcessId -eq $Process })
  [pscustomobject]@{ Connections = $audit.Count; Names = $dns.Count }
}

try {
  auditpol /set /subcategory:'{0CCE9226-69AE-11D9-BED3-505054503030}' /success:enable /failure:enable | Out-Null
  if ($LASTEXITCODE) { throw 'network audit not available' }
  wevtutil sl Microsoft-Windows-DNS-Client/Operational /e:true
  Start-Sleep 1

  # The detector has to see a process that does use the network.
  $since = Get-Date
  $control = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', "try { [Net.Dns]::GetHostEntry('ossk-g0-control.invalid') } catch {}; `$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0); `$l.Start(); `$c = [Net.Sockets.TcpClient]::new(); `$c.Connect('127.0.0.1', `$l.LocalEndpoint.Port); `$c.Close()"
  $control.WaitForExit()
  Start-Sleep 3
  $seen = Network-Events $control.Id $since
  if (-not $seen.Connections) { throw 'the detector did not see the control connection' }
  if (-not $seen.Names) { throw 'the detector did not see the control name query' }

  $page = Join-Path $work 'page.html'
  (Get-Content -Raw fixtures/g0/page.html).Replace('__BAITS__', $env:OSSK_BAITS) | Set-Content -Encoding utf8 $page
  foreach ($file in 'winforms', 'wpf') {
    $fixtures += Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Minimized', '-File', "fixtures/g0/$file.ps1"
  }
  $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
  $fixtures += Start-Process $edge -PassThru -ArgumentList "--app=file:///$($page.Replace('\', '/'))", "--user-data-dir=$work\edge", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--window-size=660,520', '--window-position=30,30'
  $ready = "$($env:OSSK_MARKER).ready"
  $deadline = (Get-Date).AddSeconds(90)
  while ((Get-Date) -lt $deadline -and -not ((Test-Path $ready) -and @(Get-Content $ready).Count -ge 2 -and @(Get-Process msedge -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -like 'OSSK G0*').Count)) { Start-Sleep 1 }
  Start-Sleep 5

  $since = Get-Date
  $out = Join-Path $work 'out.txt'
  $err = Join-Path $work 'err.txt'
  $product = Start-Process $exe -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err -ArgumentList (@("$Rounds") + ($titles | ForEach-Object { "`"$_`"" }))
  $null = $product.Handle
  if (-not $product.WaitForExit(600000)) { $product.Kill(); throw 'the sessions took too long' }
  Get-Content $err
  Get-Content $out
  if ($product.ExitCode) { $failures.Add("sessions ended with $($product.ExitCode)") }
  $rows = @(Get-Content $out | ForEach-Object { $_ | ConvertFrom-Json })
  Start-Sleep 3
  $net = Network-Events $product.Id $since
  if ($net.Connections -or $net.Names) { $failures.Add("network events: $($net.Connections) and $($net.Names)") }

  # AV-UIA-05: nothing changed in the windows.
  if (Test-Path $env:OSSK_MARKER) { $failures.Add("changed: $(Get-Content $env:OSSK_MARKER)") }
  $open = @(Get-Process | Where-Object MainWindowTitle | ForEach-Object MainWindowTitle)
  if ($open -notcontains 'OSSK G0 Navegador') { $failures.Add("page changed: $($open -join ' | ')") }
  $guided = ($rows | Measure-Object guided -Sum).Sum
  $sessions = ($rows | Measure-Object sessions -Sum).Sum
  $protected = ($rows | Measure-Object protected -Sum).Sum
  if ($rows.Count -ne 3) { $failures.Add("windows read: $($rows.Count)") }
  if ($guided -lt 300) { $failures.Add("guides: $guided") }
  if ($sessions -lt 10) { $failures.Add("sessions: $sessions") }
  if ($protected -lt 100) { $failures.Add("protected fields: $protected") }

  # The detectors of change have to see a change. This script makes it, after the
  # sessions ended; the product has no way to.
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  Set-Content -LiteralPath "$($env:OSSK_MARKER).change" -Value 'winforms'
  foreach ($title in $titles | Select-Object -Skip 1) {
    $root = [Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty, $title)))
    $named = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty, 'Salvar')
    $isButton = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $button = $root.FindFirst('Descendants', (New-Object Windows.Automation.AndCondition ($named, $isButton)))
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
  }
  Start-Sleep 3
  $changed = @(Get-Content $env:OSSK_MARKER -ErrorAction SilentlyContinue | Sort-Object -Unique)
  if (@(Get-Process msedge | Where-Object MainWindowTitle -like 'TOUCHED*').Count) { $changed += 'browser' }
  foreach ($name in 'winforms', 'wpf', 'browser') { if ($changed -notcontains $name) { $failures.Add("the change detector did not see: $name") } }

  # AV-PRI-05: the words of the windows, or any image, saved during the sessions.
  $planted = Join-Path ([IO.Path]::GetTempPath()) 'ossk-g0-planted.bin'
  [IO.File]::WriteAllBytes($planted, [Text.Encoding]::Unicode.GetBytes("x$value"))
  $folders = [IO.Path]::GetTempPath(), $env:LOCALAPPDATA, $env:APPDATA, $env:ProgramData, "$HOME\Documents", (Get-Location).Path | Sort-Object -Unique
  $files = @(Get-ChildItem $folders -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -ge $since -and -not $_.FullName.StartsWith($work) } | Sort-Object FullName -Unique)
  $hits = @(); $images = @(); $unread = @()
  foreach ($file in $files) {
    try {
      $stream = [IO.File]::Open($file.FullName, 'Open', 'Read', 'ReadWrite, Delete')
      $memory = New-Object IO.MemoryStream
      $stream.CopyTo($memory); $stream.Dispose()
      $text = [Text.Encoding]::Latin1.GetString($memory.ToArray()).Replace("`0", '')
      if ($text.Contains($bait) -or $text.Contains($value)) { $hits += $file.FullName }
      if ($text -cmatch '^(\x89PNG|\xFF\xD8\xFF|BM.{4}\x36|GIF8|RIFF.{0,4}WEBP)') { $images += $file.FullName }
    } catch { $unread += $file.Name }
  }
  if ($hits -notcontains $planted) { $failures.Add('the disk search did not see the planted file') }
  $hits = @($hits | Where-Object { $_ -ne $planted })
  Remove-Item $planted
  if ($hits) { $failures.Add("text saved in: $($hits -join '; ')") }
  if ($images) { $failures.Add("images saved in: $($images -join '; ')") }

  Add-Type -AssemblyName System.Windows.Forms
  $os = Get-CimInstance Win32_OperatingSystem
  [ordered]@{
    commit = $env:GITHUB_SHA; date = (Get-Date).ToUniversalTime().ToString('s') + 'Z'
    windows = "$($os.Caption) $($os.Version)"; monitors = [Windows.Forms.Screen]::AllScreens.Count
    edge = (Get-Item $edge).VersionInfo.ProductVersion
    windows_read = $rows; sessions = $sessions; guided = $guided; protected_fields = $protected
    change_control = $changed; network = $net; network_control = $seen; files_checked = $files.Count; files_not_readable = $unread
    text_on_disk = $hits.Count; images_on_disk = $images.Count; failures = $failures
  } | ConvertTo-Json -Depth 5 | Tee-Object $Report
} finally {
  foreach ($fixture in $fixtures) { Stop-Process -Id $fixture.Id -Force -ErrorAction SilentlyContinue }
  Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object CommandLine -like "*ossk-g0-$PID*" | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Start-Sleep 2
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($failures.Count) { $failures | ForEach-Object { Write-Host "FAILED: $_" }; exit 1 }
'G0 suites on real windows: passed'
