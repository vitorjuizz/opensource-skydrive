# The whole program on a real Windows desktop, with a stand-in for Claude Code.
# It really clicks and types: run it only on a disposable machine.
param([Parameter(Mandatory)][string]$Folder, [Parameter(Mandatory)][string]$Tools)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "ossk-assistente-$PID"
[void](New-Item -ItemType Directory $work)
$marker = Join-Path $work 'marca.txt'
$bin = Join-Path $HOME '.local\bin'
[void](New-Item -ItemType Directory -Force $bin)
Copy-Item "$Tools/examples/claude_falso.exe" "$bin/claude.exe"
$diary = Join-Path $bin 'perguntas.txt'
$data = Join-Path $env:LOCALAPPDATA 'OSSK Assistente'
[void](New-Item -ItemType Directory -Force $data)
[IO.File]::WriteAllText("$data/preferencias.txt", "aceito=1`nplano=2`ncuidadoso=0`nvoz=0`nmicrofone=0`naviso_microfone=1`n")
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  public struct R { public int L, T, X, B; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr w, int id);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out R r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, string b);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, StringBuilder b);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static void Click(IntPtr w) { R r; GetWindowRect(w, out r); At((r.L + r.X) / 2, (r.T + r.B) / 2); }
  public static void At(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(80); mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(200); }
  delegate bool E(IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr w, int i);
  [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr w, out int p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder b, int n);
  public static string List() { var o = new StringBuilder(); EnumWindows((w, l) => { if (IsWindowVisible(w)) { int p; GetWindowThreadProcessId(w, out p); var c = new StringBuilder(200); GetClassName(w, c, 200); R r; GetWindowRect(w, out r); o.AppendFormat("{0} {1} [" + Text(w) + "] style={2:x} ex={3:x} {4},{5},{6},{7}\n", p, c, GetWindowLong(w, -16), GetWindowLong(w, -20), r.L, r.T, r.X, r.B); } return true; }, IntPtr.Zero); return o.ToString(); }
  public static string Text(IntPtr w) { var b = new StringBuilder(60000); SendMessage(w, 13, (IntPtr)60000, b); return b.ToString(); }
}
'@
[void][W]::SetProcessDPIAware()
$failures = New-Object Collections.Generic.List[string]
function Check($name, [bool]$ok, $detail = '') { if ($ok) { Write-Host "ok     $name" } else { $failures.Add($name); Write-Host "FAILED $name  $detail" } }
function Main { [W]::FindWindow('OsskJanela', 'Assistente OSSK (experimental)') }
function Card { [W]::FindWindow('OsskCartao', [NullString]::Value) }
function Bar { [W]::Text([W]::FindWindow('OsskBarra', [NullString]::Value)) }
function Log { [W]::Text([W]::GetDlgItem((Main), 104)) }
function Status { [W]::Text([W]::GetDlgItem((Main), 105)) }
function Marks { if (Test-Path $marker) { @([IO.File]::ReadAllLines($marker)) } else { @() } }
function Until([scriptblock]$test, $seconds = 40) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { if (& $test) { return $true }; Start-Sleep -Milliseconds 150 }; $false }
# The person: gives focus to a window, then writes in the program and presses Enviar.
function Front($window) { $r = New-Object W+R; [void][W]::GetWindowRect($window, [ref]$r); [W]::At($r.L + 150, $r.T + 14); Start-Sleep -Milliseconds 300 }
function Ask($text) {
  [void](Until { (Status) -like 'Pronto*' -or (Status) -like 'Parado*' })
  [void][W]::SendMessage([W]::GetDlgItem((Main), 104), 12, [IntPtr]::Zero, '')
  [void][W]::SendMessage([W]::GetDlgItem((Main), 103), 12, [IntPtr]::Zero, $text)
  [void][W]::PostMessage((Main), 0x111, [IntPtr]1, [IntPtr]::Zero)
}
function Photo {
  if ($env:OSSK_FOTO) {
    $script:photos++
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $size = [Windows.Forms.SystemInformation]::VirtualScreen
    $picture = New-Object Drawing.Bitmap $size.Width, $size.Height
    [Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $stream = New-Object IO.MemoryStream; $picture.Save($stream, [Drawing.Imaging.ImageFormat]::Jpeg)
    $text = [Convert]::ToBase64String($stream.ToArray())
    for ($i = 0; $i -lt $text.Length; $i += 900) { Write-Host "FOTO$script:photos $($text.Substring($i, [math]::Min(900, $text.Length - $i)))" }
  }
}
function Finished { Until { (Log) -match 'Assistente: ' } 60 }

$processes = @()
$script:photos = 0
try {
  # A window of PowerShell itself counts as a terminal, where every step needs a card.
  $system = "$env:SYSTEMROOT\System32\WindowsPowerShell\v1.0"
  Copy-Item "$system\powershell.exe" "$work\janela-teste.exe"
  $processes += Start-Process "$work\janela-teste.exe" -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSScriptRoot\janela.ps1`"", '-Marker', "`"$marker`""
  $processes += Start-Process -FilePath "$Folder/assistente.exe" -PassThru
  Check 'opens' (Until { (Main) -ne [IntPtr]::Zero -and (Marks) -contains 'pronta' } 60)
  $fixture = [W]::FindWindow([NullString]::Value, 'OSSK Teste')
  [void][W]::PostMessage((Main), 0x111, [IntPtr]110, [IntPtr]::Zero)
  Start-Sleep 3
  Check 'bar is ready' ((Bar) -like '*Fale ou escreva*') (Bar)

  foreach ($page in 124, 125, 123, 122, 121, 120) { [W]::Click([W]::GetDlgItem((Main), $page)); Start-Sleep 1; Photo }
  Check 'the panel opens every page' (-not $processes[1].HasExited)
  # Out of the way of the window of the test.
  [void][W]::PostMessage((Main), 0x111, [IntPtr]2, [IntPtr]::Zero); Start-Sleep 1

  Front $fixture
  Ask 'clique em Gravar'
  Check 'click without the model' ((Finished) -and (Marks) -contains 'gravar=') (Log)

  Front $fixture
  Ask 'escreva João, ação 2026 no campo Nome'
  [void](Finished)
  Ask 'clique em Gravar'
  Check 'writes and clicks behind the person' ((Finished) -and (Marks) -contains 'gravar=João, ação 2026') "$(Log) $(Marks)"

  Front $fixture
  Ask 'teste: clicar=Gravar'
  Check 'asks before the texts of the window go to the model' ((Until { (Card) -ne [IntPtr]::Zero } 20) -and -not (Test-Path $diary)) (Log)
  [void][W]::PostMessage((Main), 0x111, [IntPtr]102, [IntPtr]::Zero); Start-Sleep 1

  Front $fixture
  Ask 'fim da página'
  Check 'asks before it takes the keyboard, or scrolls behind' ((Until { (Card) -ne [IntPtr]::Zero -or (Log) -match 'Assistente: ' } 20)) (Log)
  [void][W]::PostMessage((Main), 0x111, [IntPtr]102, [IntPtr]::Zero); Start-Sleep 1

  Front $fixture
  Ask 'escreva abc123 no campo Senha'
  Check 'password refused' ((Until { (Log) -match 'Assistente: ' -or (Card) -ne [IntPtr]::Zero } 20) -and (Marks) -notcontains 'senha') (Log)
  [void][W]::PostMessage((Main), 0x111, [IntPtr]102, [IntPtr]::Zero); Start-Sleep 1
  Front $fixture
  Ask 'clique em Pagar agora'
  Check 'payment refused' ((Finished) -and (Marks) -notcontains 'pagar' -and (Log) -match 'Não faço') (Log)

  Front $fixture
  Ask 'clique em Enviar'
  Check 'card appears' (Until { (Card) -ne [IntPtr]::Zero } 20) (Log)
  Start-Sleep 1
  # Every place where the two buttons that allow can be.
  $r = New-Object W+R; [void][W]::GetWindowRect((Card), [ref]$r)
  Photo
  Check 'card is on the screen, beside the button' ($r.L -gt -30 -and $r.T -gt -30 -and $r.X -lt 1060 -and $r.B -lt 800) "$($r.L),$($r.T),$($r.X),$($r.B)"
  foreach ($x in 209, 371) {
    for ($y = 110; $y -lt $r.B - $r.T - 60; $y += 18) {
      [W]::At($r.L + $x, $r.T + $y)
      [void][W]::PostMessage((Card), 0x202, [IntPtr]::Zero, [IntPtr]($y * 65536 + $x))
    }
  }
  [void][W]::PostMessage((Card), 0x100, [IntPtr]9, [IntPtr]::Zero); [void][W]::PostMessage((Card), 0x100, [IntPtr]9, [IntPtr]::Zero); [void][W]::PostMessage((Card), 0x100, [IntPtr]13, [IntPtr]::Zero); Start-Sleep 1
  Check 'a program cannot press Permitir' ((Card) -ne [IntPtr]::Zero -and (Marks) -notcontains 'enviar')
  $since = Get-Date
  Check 'nothing was registered' (-not (Test-Path "$data/permissoes.dat"))
  Check 'card expires as no' ((Until { (Card) -eq [IntPtr]::Zero } 40) -and (Marks) -notcontains 'enviar')

  $page = Join-Path $work 'pagina.html'; Copy-Item "$PSScriptRoot/pagina.html" $page
  $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
  $processes += Start-Process $edge -PassThru -ArgumentList "--app=file:///$($page.Replace('\', '/'))", "--user-data-dir=$work\edge", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--window-size=600,400', '--window-position=30,30'
  [void](Until { [W]::FindWindow([NullString]::Value, 'OSSK Pagina') -ne [IntPtr]::Zero } 60); Start-Sleep 4
  Front ([W]::FindWindow([NullString]::Value, 'OSSK Pagina'))
  Ask 'escreva bolo de fubá no campo Busca'
  [void](Finished)
  Ask 'clique em Procurar'
  [void](Finished)
  Check 'browser page' (Until { [W]::FindWindow([NullString]::Value, 'VISTO bolo de fubá') -ne [IntPtr]::Zero } 10) "$(Log)`n$([W]::List())"

  Ask 'abrir Notepad'
  Check 'opens a program' ((Finished) -and (Until { @(Get-Process notepad -ErrorAction SilentlyContinue).Count -gt 0 } 15)) (Log)
  Start-Sleep 2
  Ask 'abrir https://example.com'
  [void](Finished)
  Write-Host "talk without the model file: $([W]::Text([W]::GetDlgItem((Main), 101)))"
  Check 'still alive' (-not $processes[1].HasExited)
  Check 'no call to the model without a yes' (-not (Test-Path $diary))
} catch { $failures.Add("$_"); Write-Host "FAILED $_ $($_.ScriptStackTrace)" } finally {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $size = [Windows.Forms.SystemInformation]::VirtualScreen
  Write-Host "screen $($size.Width)x$($size.Height)"
  foreach ($process in $processes) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
}
if ($failures.Count) { if (Test-Path $diary) { Get-Content $diary -Tail 6 | ForEach-Object { $_.Substring(0, [math]::Min(900, $_.Length)) } }; exit 1 }
'experimental assistant on real Windows: passed'
