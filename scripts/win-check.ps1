# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Installs TunRay on a test machine, checks its engine and service, and removes it again. With -Vpn it also connects in
# VPN mode through a server on the same machine and checks the kill switch. Run it as administrator, never on a PC
# that has TunRay in use: scripts/win-check.ps1 <setup.exe> [-Vpn]
param([Parameter(Mandatory)][string]$Setup, [switch]$Vpn)

$ErrorActionPreference = 'Stop'
$app = Join-Path $env:ProgramFiles 'TunRay'
$work = Join-Path ([IO.Path]::GetTempPath()) 'tunray-check'
New-Item -ItemType Directory -Force $work | Out-Null

function Confirm-That([bool]$ok, [string]$what) {
  if (-not $ok) { throw "FAILED: $what" }
  Write-Host "passed: $what"
}
function Test-Web([string[]]$with) {
  & "$env:SystemRoot\System32\curl.exe" -s -m 15 -o NUL @with https://www.gstatic.com/generate_204
  $LASTEXITCODE -eq 0
}
$script:id = 0
function Send-Request([hashtable]$req, [int]$seconds = 30) {
  $script:id++
  $script:writer.WriteLine((@{ id = $script:id; req = $req } | ConvertTo-Json -Depth 30 -Compress))
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    if (-not $script:next) { $script:next = $script:reader.ReadLineAsync() }
    if (-not $script:next.Wait(500)) { continue }
    $line = $script:next.Result
    $script:next = $null
    if ($null -eq $line) { throw 'The engine closed the pipe' }
    $m = $line | ConvertFrom-Json
    if ($m.id -eq $script:id) { return $m }
  }
  throw "The engine didn't answer $($req.type)"
}
function Wait-Phase([string]$phase, [int]$seconds) {
  $end = (Get-Date).AddSeconds($seconds)
  do {
    $s = (Send-Request @{ type = 'get_state' }).data
    if ($s.conn.phase -eq $phase) { return $true }
    Start-Sleep 1
  } while ((Get-Date) -lt $end)
  Write-Host ($s | ConvertTo-Json -Depth 10 -Compress)
  $false
}

$p = Start-Process $Setup '/S' -PassThru -Wait
Confirm-That ($p.ExitCode -eq 0) "silent install (exit code $($p.ExitCode))"
Confirm-That ($null -ne (Get-Service TunRaySvc -ErrorAction SilentlyContinue)) 'the VPN mode service is installed'

$engine = Start-Process "$app\tunrayd.exe" -PassThru -WindowStyle Hidden
$server = $null
try {
  $pipe = [IO.Pipes.NamedPipeClientStream]::new('.', "tunray.$($env:USERNAME -replace '[^A-Za-z0-9]', '_')", [IO.Pipes.PipeDirection]::InOut, [IO.Pipes.PipeOptions]::Asynchronous)
  $pipe.Connect(20000)
  $writer = [IO.StreamWriter]::new($pipe); $writer.AutoFlush = $true
  $reader = [IO.StreamReader]::new($pipe)
  Confirm-That (Send-Request @{ type = 'hello'; version = 1 }).ok 'the engine answers'
  Confirm-That (Send-Request @{ type = 'set_vpn_mode'; enabled = $true }).ok 'VPN mode can be chosen'
  $end = (Get-Date).AddSeconds(20)
  do { Start-Sleep 1; $service = (Send-Request @{ type = 'get_state' }).data.conn.vpn_service } while ($service -ne 'ready' -and (Get-Date) -lt $end)
  Confirm-That ($service -eq 'ready') "the engine finds the service ($service)"

  if ($Vpn) {
    $route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } | Select-Object -First 1
    $own = (Get-NetIPAddress -InterfaceIndex $route.InterfaceIndex -AddressFamily IPv4)[0].IPAddress
    $log = (Join-Path $work 'server.log')
    Remove-Item $log -ErrorAction SilentlyContinue
    $uuid = [guid]::NewGuid().ToString()
    # The server's own traffic leaves on the real adapter. It runs as TunRay's Xray, which the kill switch lets through.
    @{
      log = @{ access = $log; loglevel = 'warning' }
      inbounds = @(@{ listen = $own; port = 24443; protocol = 'vless'; settings = @{ clients = @(@{ id = $uuid }); decryption = 'none' } })
      outbounds = @(@{ protocol = 'freedom'; streamSettings = @{ sockopt = @{ interface = $route.InterfaceAlias } } })
    } | ConvertTo-Json -Depth 10 | ForEach-Object { [IO.File]::WriteAllText("$work\server.json", $_) }
    $xray = (Get-ChildItem "$app\cores\*\xray.exe")[0].FullName
    $server = Start-Process $xray "run -c `"$work\server.json`"" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$work\server.out"
    Start-Sleep 3
    Confirm-That (-not $server.HasExited) 'the test server runs'

    Confirm-That (Test-Web) 'the internet works before connecting'
    $added = Send-Request @{ type = 'import'; source = @{ from = 'text'; text = "vless://$uuid@${own}:24443?encryption=none&type=tcp#check" } }
    Confirm-That ($added.ok -and $added.data.ids) 'the test server can be added'
    $target = $added.data.ids[0]
    Confirm-That (Send-Request @{ type = 'connect'; id = $target } 60).ok 'connecting starts'
    Confirm-That (Wait-Phase 'on' 60) 'VPN mode connects'
    Start-Sleep 3
    Confirm-That (Test-Web) 'the internet works in VPN mode'
    Confirm-That ([bool](Select-String -Path $log -Pattern ':443' -Quiet)) 'the server saw the traffic'
    Confirm-That (Test-Web '--interface', $own) 'without the kill switch an app can go around VPN mode'

    $settings = (Send-Request @{ type = 'get_settings' }).data
    $settings.kill_switch = $true
    Confirm-That (Send-Request @{ type = 'set_settings'; settings = $settings } 60).ok 'the kill switch turns on'
    Confirm-That (Wait-Phase 'on' 60) 'VPN mode is connected with the kill switch'
    Start-Sleep 3
    Confirm-That (Test-Web) 'the internet works with the kill switch'
    Confirm-That (-not (Test-Web '--interface', $own)) 'the kill switch stops an app that goes around VPN mode'

    $settings.kill_switch = $false
    Confirm-That (Send-Request @{ type = 'set_settings'; settings = $settings } 60).ok 'the kill switch turns off'
    Confirm-That (Send-Request @{ type = 'disconnect' } 60).ok 'disconnecting starts'
    Confirm-That (Wait-Phase 'off' 30) 'VPN mode disconnects'
    Start-Sleep 3
    Confirm-That (Test-Web) 'the internet works after disconnecting'
  }
  Send-Request @{ type = 'shutdown' } 10 | Out-Null
} finally {
  if ($server -and -not $server.HasExited) { $server.Kill() }
  if (-not $engine.WaitForExit(10000)) { $engine.Kill() }
  # The uninstaller copies itself away and returns at once, unless _?= names its folder.
  Start-Process "$app\uninstall.exe" "/S _?=$app" -Wait
}
Confirm-That ($null -eq (Get-Service TunRaySvc -ErrorAction SilentlyContinue)) 'uninstalling removes the service'
Confirm-That (-not (Test-Path "$app\tunrayd.exe")) 'uninstalling removes the engine'
