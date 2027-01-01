# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2027 Mahan Imanian. See LICENSE.
# Turns the official WireGuard on and off while TunRay is in VPN mode, and checks that Windows stays up. Only for a
# throwaway test machine, as administrator: scripts/win-other-vpn.ps1 <setup.exe> [-Rounds 15] [-Reconnects 5]
# With -Only block it checks just what happens when WireGuard blocks all other traffic while the kill switch is on.
param([Parameter(Mandatory)][string]$Setup, [int]$Rounds = 15, [int]$Reconnects = 5, [ValidateSet('all', 'block')][string]$Only = 'all')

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
$showLog = $false
function Read-Engine([int]$ms) {
  if (-not $script:next) { $script:next = $script:reader.ReadLineAsync() }
  if (-not $script:next.Wait($ms)) { return }
  $line = $script:next.Result
  $script:next = $null
  if ($null -eq $line) { throw 'The engine closed the pipe' }
  $m = $line | ConvertFrom-Json
  if ($m.event) { $m = $m.event }
  if ($m.type -eq 'notice') { $script:notices.Add($m) }
  # Xray's own lines name every connection, so only its problems are shown.
  if ($script:showLog -and $m.type -eq 'log' -and ($m.entry.source -ne 'xray' -or $m.entry.level -ne 'info')) {
    Write-Host "$(Get-Date -Format HH:mm:ss)   log: $($m.entry.level) | $($m.entry.source) | $($m.entry.line)"
  }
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
function Set-KillSwitch([bool]$on) {
  $s = (Send-Request @{ type = 'get_settings' }).data
  $s.kill_switch = $on
  (Send-Request @{ type = 'set_settings'; settings = $s } 60).ok
}
# With $before the kill switch is on before TunRay connects, otherwise it's turned on while TunRay is connected.
function Connect-TunRay([bool]$killSwitch, [bool]$before = $false) {
  $first = $killSwitch -and $before
  Confirm-That (Set-KillSwitch $first) "the kill switch is $(if ($first) { 'on' } else { 'off' }) before connecting"
  $script:showLog = $true
  $from = Get-Date
  Confirm-That (Send-Request @{ type = 'connect'; id = $script:target } 60).ok 'connecting starts'
  $on = Wait-Phase 'on' 60
  Write-Host "VPN mode is $(Get-Phase) $([int]((Get-Date) - $from).TotalSeconds) s after connecting started"
  if (-not $on) {
    foreach ($n in $script:notices) { Write-Host "  notice: $($n.kind) | $($n.title) | $($n.detail)" }
    Write-Host 'The test server says:'
    Get-Content "$work\server.log" -Tail 60 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  $_" }
  }
  Confirm-That $on 'VPN mode connects'
  if ($killSwitch -and -not $before) {
    Confirm-That (Set-KillSwitch $true) 'the kill switch turns on'
    Confirm-That (Wait-Phase 'on' 60) 'VPN mode is on with the kill switch'
  }
  Start-Sleep 3
  Confirm-That (Test-Web) 'the internet works in VPN mode'
  $script:showLog = $false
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

# The filters the kill switch has in Windows now.
function Get-Filters {
  & netsh wfp show filters file="$work\wfp.xml" | Out-Null
  @(Select-String -Path "$work\wfp.xml" -Pattern '<name>TunRay kill switch: block the rest').Count
}
function Write-State([datetime]$from) {
  $c = (Send-Request @{ type = 'get_state' }).data.conn
  Write-Host "$(Get-Date -Format HH:mm:ss) $([int]((Get-Date) - $from).TotalSeconds) s: TunRay $($c.phase), says blocked $($c.blocked), block filters $(Get-Filters)"
  foreach ($n in $script:notices) { Write-Host "  notice: $($n.kind) | $($n.title) | $($n.detail)" }
  foreach ($n in $script:notices) { $script:seen.Add([string]$n.kind); $script:titles.Add([string]$n.title) }
  $script:notices.Clear()
  $c
}
# Windows takes the 0.0.0.0/0 route with the lowest sum.
function Write-Metrics {
  foreach ($r in Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue) {
    Write-Host "  0.0.0.0/0 on $($r.InterfaceAlias): route $($r.RouteMetric) + adapter $($r.InterfaceMetric) = $($r.RouteMetric + $r.InterfaceMetric)"
  }
}
# Connects with the kill switch on, waits until WireGuard counts as new, and lets it block all else for a while.
# A GitHub machine that is cut off for much longer than 40 s may be given up on.
function Start-Blocking([bool]$before, [int]$seconds) {
  Connect-TunRay $true $before
  $filters = Get-Filters
  Write-Host "block filters before WireGuard: $filters"
  Write-Result ($filters -gt 0) 'the block is in place before WireGuard'
  Wait-Reading 65
  $script:notices.Clear()
  $script:seen.Clear()
  $script:titles.Clear()
  $script:showLog = $true
  $from = Get-Date
  Confirm-That (Start-WireGuard '0.0.0.0/0') 'WireGuard is up with 0.0.0.0/0'
  $open = 0
  $off = 0
  $blocked = 0
  while (((Get-Date) - $from).TotalSeconds -lt $seconds) {
    $c = Write-State $from
    if ($c.phase -eq 'off') { $off++ }
    if ($c.blocked) { $blocked++ }
    if ((Get-Filters) -eq 0) { $open++ }
    if (-not $script:metrics) { Write-Metrics; $script:metrics = $true }
    Wait-Reading 3
  }
  Write-Result ($script:seen -contains 'other_vpn_blocked') 'the warning about the other VPN came'
  Write-Result ($open -eq 0) "the block was in place at every look ($open without it)"
  Write-Result ($off -eq 0 -and $blocked -eq 0) "TunRay stayed on ($off looks off, $blocked that say traffic is blocked)"
  Write-Result ($script:seen -notcontains 'vpn_retrying' -and $script:titles -notcontains 'Reconnected') 'TunRay said neither that it is off nor that it reconnected'
}
# WireGuard goes off, and TunRay is left alone.
function Test-LeftAlone([bool]$before) {
  Start-Blocking $before 40
  Write-Result (Stop-WireGuard) 'WireGuard turns off'
  $from = Get-Date
  $back = $null
  $off = 0
  $open = 0
  while ($null -eq $back -and ((Get-Date) - $from).TotalSeconds -lt 30) {
    $c = Write-State $from
    if ($c.phase -eq 'off') { $off++ }
    if ((Get-Filters) -eq 0) { $open++ }
    if ($c.phase -eq 'on' -and (Test-Web)) { $back = [int]((Get-Date) - $from).TotalSeconds } else { Wait-Reading 3 }
  }
  Write-Result ($null -ne $back) "the internet works through TunRay again (after $back s)"
  Write-Result ($off -eq 0 -and $open -eq 0) "TunRay never went off and kept its block ($off looks off, $open without the block)"
}
# The user disconnects TunRay while WireGuard is on.
function Test-Disconnect([bool]$before) {
  Start-Blocking $before 28
  $from = Get-Date
  Write-Result (Send-Request @{ type = 'disconnect' } 60).ok 'TunRay takes the disconnect'
  Wait-Reading 8
  $c = Write-State $from
  $filters = Get-Filters
  Write-Result ($c.phase -eq 'off' -and -not $c.blocked -and $filters -eq 0) "TunRay is off and its block is gone (TunRay $($c.phase), says blocked $($c.blocked), $filters block filters)"
  Write-Result (Test-WireGuard) 'WireGuard stays on'
  Write-Result (Stop-WireGuard) 'WireGuard turns off'
  Write-Result (Wait-Web 60) 'the internet works once both are off'
  Write-Result ((Get-Phase) -eq 'off') 'TunRay stays off'
}
# The user turns the kill switch off in Settings while WireGuard is on, so TunRay gives way to it.
function Test-SwitchOff([bool]$before) {
  Start-Blocking $before 28
  $from = Get-Date
  Write-Result (Set-KillSwitch $false) 'TunRay takes the setting'
  while (((Get-Date) - $from).TotalSeconds -lt 12) {
    $c = Write-State $from
    Wait-Reading 2
  }
  $c = Write-State $from
  $filters = Get-Filters
  $told = @($script:seen | Where-Object { $_ -eq 'gave_way' }).Count
  Write-Result ($filters -eq 0 -and -not $c.blocked) "the block is gone ($filters block filters, says blocked $($c.blocked))"
  Write-Result ($c.phase -eq 'off' -and $told -eq 1) "TunRay gave way and said so once (TunRay $($c.phase), said $told times)"
  Write-Result (Test-WireGuard) 'WireGuard stays on'
  Write-Result (Stop-WireGuard) 'WireGuard turns off'
  Write-Result (Wait-Web 60) 'the internet works once WireGuard is off'
  Write-Result ((Get-Phase) -eq 'off') 'TunRay stays off'
}
function Test-WireGuard { [bool](Get-NetAdapter -Name $tunnel -ErrorAction SilentlyContinue | Where-Object Status -eq 'Up') }
function Wait-Web([int]$seconds) {
  $from = Get-Date
  do {
    if (Test-Web) {
      Write-Host "the internet works after $([int]((Get-Date) - $from).TotalSeconds) s"
      return $true
    }
    Wait-Reading 2
  } while (((Get-Date) - $from).TotalSeconds -lt $seconds)
  $false
}
# One case that can't go on doesn't keep the others from running.
function Invoke-Case([string]$name, [scriptblock]$case, [bool]$before) {
  Write-Host "$name, kill switch turned on $(if ($before) { 'before connecting' } else { 'while connected' })"
  try { & $case $before } catch { Write-Result $false "$name stopped: $_" }
  $script:showLog = $false
  Stop-WireGuard | Out-Null
  Send-Request @{ type = 'disconnect' } 60 | Out-Null
  Confirm-That (Wait-Phase 'off' 30) 'VPN mode is off'
  # GitHub hears from the machine again before the next case.
  Wait-Reading 30
}
$seen = [Collections.Generic.List[string]]::new()
$titles = [Collections.Generic.List[string]]::new()
$metrics = $false

$boot = Get-Boot
$crashes = Get-Crashes
$dumps = Get-Dumps
Write-Host "Windows $([Environment]::OSVersion.Version), started $($boot.ToString('s')), $dumps crash files"

# Undoes the network changes when this script hangs, so the runner can still report.
@"
Start-Sleep $(if ($Only -eq 'block') { 1740 } else { 1680 })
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

  # A server on this machine, as in win-check.ps1. Its own traffic leaves on the real adapter. It asks DNS itself
  # over HTTPS, because VPN mode blocks port 53 outside the tunnel for a server on this machine.
  $route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } | Select-Object -First 1
  $own = (Get-NetIPAddress -InterfaceIndex $route.InterfaceIndex -AddressFamily IPv4)[0].IPAddress
  $uuid = [guid]::NewGuid().ToString()
  @{
    log = @{ loglevel = 'info'; dnsLog = $true; access = "$work\server.log"; error = "$work\server.log" }
    dns = @{ servers = @('https://1.1.1.1/dns-query', 'https://8.8.8.8/dns-query'); queryStrategy = 'UseIPv4' }
    inbounds = @(@{ listen = $own; port = 24443; protocol = 'vless'; settings = @{ clients = @(@{ id = $uuid }); decryption = 'none' } }, @{ listen = '127.0.0.1'; port = 24444; protocol = 'http' })
    outbounds = @(@{ protocol = 'freedom'; streamSettings = @{ sockopt = @{ interface = $route.InterfaceAlias; domainStrategy = 'UseIPv4' } } })
  } | ConvertTo-Json -Depth 10 | Set-Content "$work\server.json"
  $xray = (Get-ChildItem "$app\cores\*\xray.exe")[0].FullName
  $server = Start-Process $xray "run -c `"$work\server.json`"" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$work\server.out"
  Start-Sleep 3
  Confirm-That (-not $server.HasExited) 'the test server runs'
  # Asked without TunRay first, so a slow lookup of the server's own doesn't count against TunRay. Each time is shown.
  $answers = $false
  foreach ($try in 1..5) {
    $took = & "$env:SystemRoot\System32\curl.exe" -s -m 15 -x http://127.0.0.1:24444 -o NUL -w '%{time_total}' https://www.gstatic.com/generate_204
    $answers = $LASTEXITCODE -eq 0
    Write-Host "the test server's answer without TunRay, try ${try}: $(if ($answers) { 'yes' } else { 'no' }), $took s"
    if ($answers) { break }
  }
  Confirm-That $answers 'the test server reaches the internet without TunRay'
  # TunRay checks lookups through this name.
  & "$env:SystemRoot\System32\curl.exe" -s -m 15 -x http://127.0.0.1:24444 -o NUL https://dns.google/
  Write-Result ($LASTEXITCODE -eq 0) 'the test server reaches dns.google'
  $added = Send-Request @{ type = 'import'; source = @{ from = 'text'; text = "vless://$uuid@${own}:24443?encryption=none&type=tcp#check" } }
  Confirm-That ($added.ok -and $added.data.ids) 'the test server can be added'
  $target = $added.data.ids[0]

  # With 0.0.0.0/0 WireGuard blocks all other traffic itself, so these rounds use the two halves.
  $all = '0.0.0.0/1, 128.0.0.0/1'
  if ($Only -eq 'block') {
    foreach ($before in $false, $true) {
      Invoke-Case 'Case a: WireGuard goes off and TunRay is left alone' ${function:Test-LeftAlone} $before
      Invoke-Case 'Case b: the user disconnects TunRay while WireGuard is on' ${function:Test-Disconnect} $before
    }
    Invoke-Case 'Case c: the kill switch goes off in Settings while WireGuard is on' ${function:Test-SwitchOff} $true
  } else {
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
  }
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
# The clean-up above ends with an error code when the tunnel is already gone.
exit 0
