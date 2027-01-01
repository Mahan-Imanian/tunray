# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2027 Mahan Imanian. See LICENSE.
# Turns the official WireGuard on and off while TunRay is in VPN mode, and checks that Windows stays up. Only for a
# throwaway test machine, as administrator: scripts/win-other-vpn.ps1 <setup.exe> [-Rounds 15] [-Reconnects 5]
param([Parameter(Mandatory)][string]$Setup, [int]$Rounds = 15, [int]$Reconnects = 5)

$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'This changes routes and the kill switch, so it only runs on a GitHub machine.' }
$app = Join-Path $env:ProgramFiles 'TunRay'
$wg = Join-Path $env:ProgramFiles 'WireGuard'
$work = Join-Path $env:RUNNER_TEMP 'other-vpn'
$tunnel = 'tunraytest'
$failed = 0
New-Item -ItemType Directory -Force $work | Out-Null

function Write-Result([bool]$ok, [string]$what) {
  if (-not $ok) { $script:failed++ }
  Write-Host "$(Get-Date -Format HH:mm:ss) $(if ($ok) { 'PASS' } else { 'FAIL' }) $what"
}
function Confirm-That([bool]$ok, [string]$what) {
  Write-Result $ok $what
  if (-not $ok) { throw "Can't go on without: $what" }
}
function Test-Web {
  & "$env:SystemRoot\System32\curl.exe" -s -m 15 -o NUL https://www.gstatic.com/generate_204
  $LASTEXITCODE -eq 0
}
function Get-Boot { (Get-CimInstance Win32_OperatingSystem).LastBootUpTime }
function Get-Dumps { @(Get-ChildItem "$env:SystemRoot\Minidump\*.dmp", "$env:SystemRoot\MEMORY.DMP" -ErrorAction SilentlyContinue).Count }

$id = 0
$next = $null
$notices = [Collections.Generic.List[object]]::new()
function Read-Engine([int]$ms) {
  if (-not $script:next) { $script:next = $script:reader.ReadLineAsync() }
  if (-not $script:next.Wait($ms)) { return }
  $line = $script:next.Result
  $script:next = $null
  if ($null -eq $line) { throw 'The engine closed the pipe' }
  $m = $line | ConvertFrom-Json
  if ($m.type -eq 'notice') { $script:notices.Add($m) }
  $m
}
function Send-Request([hashtable]$req, [int]$seconds = 30) {
  $script:id++
  $script:writer.WriteLine((@{ id = $script:id; req = $req } | ConvertTo-Json -Depth 30 -Compress))
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    $m = Read-Engine 500
    if ($m -and $m.id -eq $script:id) { return $m }
  }
  throw "The engine didn't answer $($req.type)"
}
function Get-Phase { (Send-Request @{ type = 'get_state' }).data.conn.phase }
function Wait-Phase([string]$phase, [int]$seconds) {
  $end = (Get-Date).AddSeconds($seconds)
  do { if ((Get-Phase) -eq $phase) { return $true }; Start-Sleep -Milliseconds 700 } while ((Get-Date) -lt $end)
  $false
}
# Keeps reading, so the engine never waits for this script.
function Wait-Reading([int]$seconds) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) { Read-Engine 500 | Out-Null }
}
function Get-Kinds { @($script:notices | ForEach-Object kind | Where-Object { $_ -in 'gave_way', 'other_vpn_blocked' }) -join ',' }
function Connect-TunRay([bool]$killSwitch) {
  $s = (Send-Request @{ type = 'get_settings' }).data
  $s.kill_switch = $killSwitch
  Confirm-That (Send-Request @{ type = 'set_settings'; settings = $s } 60).ok "the kill switch is set to $killSwitch"
  Confirm-That (Send-Request @{ type = 'connect'; id = $script:target } 60).ok 'connecting starts'
  Confirm-That (Wait-Phase 'on' 60) 'VPN mode connects'
  Start-Sleep 3
  Confirm-That (Test-Web) 'the internet works in VPN mode'
}
function Start-WireGuard([string]$networks) {
  # Nothing answers at this address. The adapter and its routes come up all the same.
  @"
[Interface]
PrivateKey = $script:private
Address = 10.66.0.2/24

[Peer]
PublicKey = $script:peer
AllowedIPs = $networks
Endpoint = 127.0.0.1:51999
"@ | Set-Content "$work\$tunnel.conf" -Encoding ascii
  & "$wg\wireguard.exe" /installtunnelservice "$work\$tunnel.conf" | Out-Null
  $end = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $end) {
    if (Get-NetAdapter -Name $tunnel -ErrorAction SilentlyContinue | Where-Object Status -eq 'Up') { return $true }
    Start-Sleep -Milliseconds 500
  }
  $false
}
function Stop-WireGuard {
  & "$wg\wireguard.exe" /uninstalltunnelservice $tunnel | Out-Null
  $end = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $end) {
    if (-not (Get-NetAdapter -Name $tunnel -ErrorAction SilentlyContinue)) { return $true }
    Start-Sleep -Milliseconds 500
  }
  $false
}

function Get-Crashes { @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; Id = 1001; ProviderName = 'Microsoft-Windows-WER-SystemErrorReporting' } -ErrorAction SilentlyContinue).Count }

$boot = Get-Boot
$crashes = Get-Crashes
$dumps = Get-Dumps
Write-Host "Windows $([Environment]::OSVersion.Version), started $($boot.ToString('s')), $dumps crash files"

# Undoes the network changes when this script hangs, so the runner can still report.
@"
Start-Sleep 1680
if (Test-Path '$work\done') { exit }
& '$wg\wireguard.exe' /uninstalltunnelservice $tunnel
Stop-Process -Name tunrayd, xray -Force -ErrorAction SilentlyContinue
Start-Process '$app\uninstall.exe' '/S _?=$app' -Wait
"@ | Set-Content "$work\undo.ps1"
Start-Process pwsh "-NoProfile -File `"$work\undo.ps1`"" -WindowStyle Hidden

$engine = $null
$server = $null
try {
  $msi = "$work\wireguard.msi"
  Invoke-WebRequest https://download.wireguard.com/windows-client/wireguard-amd64-1.1.1.msi -OutFile $msi
  $sign = Get-AuthenticodeSignature $msi
  Confirm-That ($sign.Status -eq 'Valid' -and $sign.SignerCertificate.Subject -match 'WireGuard LLC') 'the WireGuard installer is signed by WireGuard LLC'
  $p = Start-Process msiexec "/i `"$msi`" /qn /norestart DO_NOT_LAUNCH=1" -PassThru -Wait
  Confirm-That ($p.ExitCode -eq 0 -and (Test-Path "$wg\wg.exe")) "WireGuard installs (exit code $($p.ExitCode))"
  $private = & "$wg\wg.exe" genkey
  $peer = & "$wg\wg.exe" genkey | & "$wg\wg.exe" pubkey

  $p = Start-Process $Setup '/S' -PassThru -Wait
  Confirm-That ($p.ExitCode -eq 0) "TunRay installs (exit code $($p.ExitCode))"
  $engine = Start-Process "$app\tunrayd.exe" -PassThru -WindowStyle Hidden
  $pipe = [IO.Pipes.NamedPipeClientStream]::new('.', "tunray.$($env:USERNAME -replace '[^A-Za-z0-9]', '_')", [IO.Pipes.PipeDirection]::InOut, [IO.Pipes.PipeOptions]::Asynchronous)
  $pipe.Connect(20000)
  $writer = [IO.StreamWriter]::new($pipe); $writer.AutoFlush = $true
  $reader = [IO.StreamReader]::new($pipe)
  Confirm-That (Send-Request @{ type = 'hello'; version = 1 }).ok 'the engine answers'
  Confirm-That (Send-Request @{ type = 'set_vpn_mode'; enabled = $true }).ok 'VPN mode can be chosen'
  $end = (Get-Date).AddSeconds(20)
  do { Start-Sleep 1; $service = (Send-Request @{ type = 'get_state' }).data.conn.vpn_service } while ($service -ne 'ready' -and (Get-Date) -lt $end)
  Confirm-That ($service -eq 'ready') "the engine finds the service ($service)"

  # A server on this machine, as in win-check.ps1. Its own traffic leaves on the real adapter.
  $route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } | Select-Object -First 1
  $own = (Get-NetIPAddress -InterfaceIndex $route.InterfaceIndex -AddressFamily IPv4)[0].IPAddress
  $uuid = [guid]::NewGuid().ToString()
  @{
    log = @{ loglevel = 'warning' }
    inbounds = @(@{ listen = $own; port = 24443; protocol = 'vless'; settings = @{ clients = @(@{ id = $uuid }); decryption = 'none' } })
    outbounds = @(@{ protocol = 'freedom'; streamSettings = @{ sockopt = @{ interface = $route.InterfaceAlias } } })
  } | ConvertTo-Json -Depth 10 | Set-Content "$work\server.json"
  $xray = (Get-ChildItem "$app\cores\*\xray.exe")[0].FullName
  $server = Start-Process $xray "run -c `"$work\server.json`"" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$work\server.out"
  Start-Sleep 3
  Confirm-That (-not $server.HasExited) 'the test server runs'
  $added = Send-Request @{ type = 'import'; source = @{ from = 'text'; text = "vless://$uuid@${own}:24443?encryption=none&type=tcp#check" } }
  Confirm-That ($added.ok -and $added.data.ids) 'the test server can be added'
  $target = $added.data.ids[0]

  # With 0.0.0.0/0 WireGuard blocks all other traffic itself, so these rounds use the two halves.
  $all = '0.0.0.0/1, 128.0.0.0/1'
  Connect-TunRay $true
  Wait-Reading 65
  foreach ($i in 1..$Rounds) {
    $notices.Clear()
    $up = Start-WireGuard $all
    # The notice comes after about 4 s, so the first and last round wait for it.
    $told = $i -in 1, $Rounds
    Wait-Reading $(if ($told) { 15 } else { 5 })
    $phase = Get-Phase
    $kinds = Get-Kinds
    Write-Host "$(Get-Date -Format HH:mm:ss) round ${i}: turning WireGuard off"
    $down = Stop-WireGuard
    Wait-Reading 5
    $web = Test-Web
    $after = Get-Phase
    Write-Result ($up -and $down -and $phase -eq 'on' -and $after -eq 'on' -and $web -and (-not $told -or $kinds -eq 'other_vpn_blocked')) "round $i, kill switch on (WireGuard up $up, off $down, TunRay $phase then $after, notices '$kinds', internet $web)"
  }
  $notices.Clear()
  $up = Start-WireGuard '10.77.0.0/16'
  Wait-Reading 15
  Write-Result ($up -and (Get-Phase) -eq 'on' -and -not (Get-Kinds)) "a tunnel for one network changes nothing (up $up, notices '$(Get-Kinds)')"
  Stop-WireGuard | Out-Null

  foreach ($i in 1..$Reconnects) {
    Send-Request @{ type = 'disconnect' } 60 | Out-Null
    Confirm-That (Wait-Phase 'off' 30) 'VPN mode is off'
    Connect-TunRay $false
    # A VPN that was on less than a minute ago isn't a new one for TunRay.
    Wait-Reading 65
    $notices.Clear()
    $up = Start-WireGuard '0.0.0.0/0'
    Wait-Reading 15
    $phase = Get-Phase
    $kinds = Get-Kinds
    Write-Host "$(Get-Date -Format HH:mm:ss) round ${i}: turning WireGuard off"
    $down = Stop-WireGuard
    Wait-Reading 5
    $web = Test-Web
    Write-Result ($up -and $down -and $phase -eq 'off' -and $kinds -eq 'gave_way' -and $web) "round $i, kill switch off (WireGuard up $up, off $down, TunRay $phase, notices '$kinds', internet $web)"
  }
  Connect-TunRay $false
  Confirm-That (Send-Request @{ type = 'disconnect' } 60).ok 'disconnecting starts'
  Confirm-That (Wait-Phase 'off' 30) 'VPN mode disconnects'
  Send-Request @{ type = 'shutdown' } 10 | Out-Null
} finally {
  if (Test-Path "$wg\wireguard.exe") { & "$wg\wireguard.exe" /uninstalltunnelservice $tunnel 2>&1 | Out-Null }
  if ($server -and -not $server.HasExited) { $server.Kill() }
  if ($engine -and -not $engine.WaitForExit(10000)) { $engine.Kill() }
  if (Test-Path "$app\uninstall.exe") { Start-Process "$app\uninstall.exe" "/S _?=$app" -Wait }
  New-Item "$work\done" -Force | Out-Null
  Write-Result ((Get-Boot) -eq $boot) 'Windows has not restarted'
  Write-Result ((Get-Dumps) -eq $dumps) 'no new crash file'
  Write-Result ((Get-Crashes) -eq $crashes) 'no new crash in the event log'
  Write-Result (-not (Get-Service TunRaySvc -ErrorAction SilentlyContinue) -and -not (Test-Path "$app\tunrayd.exe")) 'TunRay uninstalls'
}
if ($failed) { throw "$failed checks failed" }
