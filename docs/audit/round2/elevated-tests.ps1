# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.

# VPN-mode checks that need administrator rights. Run on a test PC, never on a PC whose own connection must stay up:
# VPN mode carries all of the PC's traffic while each case runs.
#
#   powershell -ExecutionPolicy Bypass -File elevated-tests.ps1 -Bin <folder with tunray-svc.exe, vpnctl.exe and cores> -Server 1
#
# -Server is a server number or name from `vpnctl list`. Results go to -Out as one line per case plus the service log.
# A SYSTEM scheduled task turns VPN mode off after -WatchdogMinutes even if this script is stopped.

param(
    [Parameter(Mandatory)] [string] $Bin,
    [Parameter(Mandatory)] [string] $Server,
    [string] $Out = (Join-Path $PSScriptRoot "elevated-results"),
    [int] $WarmRuns = 5,
    [int] $WatchdogMinutes = 20
)

$ErrorActionPreference = 'Stop'
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this from an elevated PowerShell.'
}
New-Item -ItemType Directory -Force $Out | Out-Null
$vpnctl = Join-Path $Bin 'vpnctl.exe'
$svc = Join-Path $Bin 'tunray-svc.exe'
$results = Join-Path $Out 'results.txt'
Set-Content -Encoding utf8 $results "TunRay elevated run on $env:COMPUTERNAME, $(Get-Date -Format s)"

function Write-Result([string] $id, [string] $verdict, [string] $note) {
    $line = "{0,-8} {1,-6} {2}" -f $id, $verdict, $note
    Add-Content -Encoding utf8 $results $line
    Write-Host $line
}

function Get-NetState {
    [pscustomobject]@{
        Routes = (Get-NetRoute -ErrorAction SilentlyContinue | Where-Object { $_.DestinationPrefix -notlike 'ff*' } |
                  ForEach-Object { "$($_.DestinationPrefix) $($_.InterfaceAlias) $($_.NextHop)" } | Sort-Object) -join "`n"
        Dns    = (Get-DnsClientServerAddress -ErrorAction SilentlyContinue | Where-Object ServerAddresses |
                  ForEach-Object { "$($_.InterfaceAlias) $($_.AddressFamily) $($_.ServerAddresses -join ',')" } | Sort-Object) -join "`n"
        Proxy  = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings').ProxyEnable
    }
}

function Invoke-Svc([string[]] $argv, [int] $timeoutSec = 90) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $vpnctl -ArgumentList (@('--any-owner', 'svc') + $argv) -NoNewWindow -PassThru `
        -RedirectStandardOutput "$Out\last.out" -RedirectStandardError "$Out\last.err"
    if (-not $p.WaitForExit($timeoutSec * 1000)) { $p.Kill(); return @{ ok = $false; ms = $t.ElapsedMilliseconds; text = 'timed out' } }
    @{ ok = ($p.ExitCode -eq 0); ms = $t.ElapsedMilliseconds; text = ((Get-Content "$Out\last.out", "$Out\last.err" -Raw -ErrorAction SilentlyContinue) -join ' ').Trim() }
}

# Traffic must leave through TunRay's adapter, and the physical one must not carry it.
function Test-Tunnel {
    $own = Get-NetAdapter -Name 'TunRay' -ErrorAction SilentlyContinue
    if (-not $own -or $own.Status -ne 'Up') { return 'adapter not up' }
    $r4 = Find-NetRoute -RemoteIPAddress 1.1.1.1 -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($r4.InterfaceAlias -ne 'TunRay') { return "IPv4 route goes through $($r4.InterfaceAlias)" }
    try { $null = Invoke-WebRequest 'https://www.gstatic.com/generate_204' -UseBasicParsing -TimeoutSec 10 } catch { return "no traffic: $($_.Exception.Message)" }
    try { $null = Resolve-DnsName example.com -ErrorAction Stop } catch { return "no lookups: $($_.Exception.Message)" }
    $r6 = Find-NetRoute -RemoteIPAddress 2606:4700:4700::1111 -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($r6 -and $r6.InterfaceAlias -ne 'TunRay') { return "ok, but IPv6 routes through $($r6.InterfaceAlias)" }
    'ok'
}

# Watchdog: a SYSTEM task that turns VPN mode off and ends Xray if this script dies.
$wd = 'TunRayElevatedWatchdog'
$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -Command `"& '$vpnctl' --any-owner svc stop; Stop-Process -Name xray,tunray-svc -Force -ErrorAction SilentlyContinue`""
$trigger = New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes($WatchdogMinutes)
Register-ScheduledTask -TaskName $wd -Action $action -Trigger $trigger -User 'SYSTEM' -RunLevel Highest -Force | Out-Null

$console = Start-Process $svc -ArgumentList 'run-console' -PassThru -WindowStyle Minimized
Start-Sleep -Seconds 2
try {
    $before = Get-NetState

    # EV-001 cold start: first start after the service came up.
    $r = Invoke-Svc @('start', $Server)
    Write-Result 'EV-001' $(if ($r.ok -and (Test-Tunnel) -like 'ok*') { 'pass' } else { 'FAIL' }) "cold start $($r.ms) ms; $(Test-Tunnel); $($r.text.Substring(0, [Math]::Min(300, $r.text.Length)))"

    # EV-002 forced Xray kill: the supervisor restarts it, and traffic comes back.
    Stop-Process -Name xray -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 5
    Write-Result 'EV-002' $(if ((Test-Tunnel) -like 'ok*') { 'pass' } else { 'FAIL' }) "after killing xray: $(Test-Tunnel)"

    # EV-003 stop restores routes, DNS and the proxy setting.
    $r = Invoke-Svc @('stop')
    Start-Sleep -Seconds 2
    $after = Get-NetState
    $same = ($after.Routes -eq $before.Routes) -and ($after.Dns -eq $before.Dns) -and ($after.Proxy -eq $before.Proxy)
    Write-Result 'EV-003' $(if ($r.ok -and $same) { 'pass' } else { 'FAIL' }) "restored routes $($after.Routes -eq $before.Routes), dns $($after.Dns -eq $before.Dns), proxy $($after.Proxy -eq $before.Proxy)"
    if (-not $same) { $before | Format-List | Out-File "$Out\EV-003-before.txt"; $after | Format-List | Out-File "$Out\EV-003-after.txt" }

    # EV-004 warm starts, full check, then quick.
    foreach ($quick in @($false, $true)) {
        $times = @()
        $fails = 0
        for ($i = 0; $i -lt $WarmRuns; $i++) {
            $argv = @('start', $Server) + $(if ($quick) { @('--quick') } else { @() })
            $r = Invoke-Svc $argv
            if ($r.ok -and (Test-Tunnel) -like 'ok*') { $times += $r.ms } else { $fails++; Add-Content "$Out\EV-004.txt" $r.text }
            $null = Invoke-Svc @('stop')
            Start-Sleep -Seconds 1
        }
        $sorted = $times | Sort-Object
        $med = if ($sorted) { $sorted[[int]($sorted.Count / 2)] } else { 'n/a' }
        Write-Result $(if ($quick) { 'EV-004q' } else { 'EV-004' }) $(if ($fails -eq 0) { 'pass' } else { 'FAIL' }) "$WarmRuns warm starts, $fails failed, median $med ms"
    }

    # EV-005 a second start while on: replaces the session without a gap in routes.
    $null = Invoke-Svc @('start', $Server)
    $r = Invoke-Svc @('start', $Server)
    Write-Result 'EV-005' $(if ($r.ok -and (Test-Tunnel) -like 'ok*') { 'pass' } else { 'FAIL' }) "restart while on: $($r.ms) ms; $(Test-Tunnel)"
    $null = Invoke-Svc @('stop')

    # EV-006 service restart while on: the next service run must clean up and start again.
    $null = Invoke-Svc @('start', $Server)
    Stop-Process -Id $console.Id -Force
    Stop-Process -Name xray -Force -ErrorAction SilentlyContinue
    $console = Start-Process $svc -ArgumentList 'run-console' -PassThru -WindowStyle Minimized
    Start-Sleep -Seconds 3
    $r = Invoke-Svc @('start', $Server)
    Write-Result 'EV-006' $(if ($r.ok -and (Test-Tunnel) -like 'ok*') { 'pass' } else { 'FAIL' }) "start after a killed service: $(Test-Tunnel); $($r.text.Substring(0, [Math]::Min(300, $r.text.Length)))"
    $null = Invoke-Svc @('stop')
    Start-Sleep -Seconds 2
    $after = Get-NetState
    Write-Result 'EV-007' $(if ($after.Routes -eq $before.Routes -and $after.Dns -eq $before.Dns) { 'pass' } else { 'FAIL' }) 'routes and DNS back after the service was killed and restarted'

    # EV-019 Xray killed 4 times within a minute: VPN mode allows 3 restarts, so the 4th stop must end it.
    $r = Invoke-Svc @('start', $Server)
    for ($i = 0; $i -lt 4; $i++) {
        Stop-Process -Name xray -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 3
    }
    $st = Invoke-Svc @('status')
    $own = Get-NetAdapter -Name 'TunRay' -ErrorAction SilentlyContinue
    $gone = (-not $own) -or ($own.Status -ne 'Up')
    Write-Result 'EV-019' $(if ($r.ok -and $st.text -like '*stopped 4 times*' -and $gone) { 'pass' } else { 'FAIL' }) "after 4 kills: adapter gone $gone; $($st.text.Substring(0, [Math]::Min(300, $st.text.Length)))"
    $null = Invoke-Svc @('stop')
    Start-Sleep -Seconds 2

    # EV-025 to EV-030: the kill switch. It ends 30 s after the last pipe client leaves, so a holder keeps the pipe open.
    function Test-Open {
        try { $null = Invoke-WebRequest 'https://www.gstatic.com/generate_204' -UseBasicParsing -TimeoutSec 5; $true } catch { $false }
    }
    function Get-KillFilters {
        netsh wfp show filters file="$Out\filters.xml" | Out-Null
        @(Select-String -Path "$Out\filters.xml" -Pattern 'TunRay kill switch' -SimpleMatch -ErrorAction SilentlyContinue).Count
    }
    function Start-Holder([string[]] $extra) {
        $h = Start-Process $vpnctl -ArgumentList (@('--any-owner', 'svc', 'start', $Server, '--kill-switch', '--hold') + $extra) -NoNewWindow -PassThru `
            -RedirectStandardOutput "$Out\holder.out" -RedirectStandardError "$Out\holder.err"
        for ($i = 0; $i -lt 60; $i++) {
            Start-Sleep -Seconds 1
            if ((Invoke-Svc @('status')).text -like '*"running": true*') { break }
        }
        $h
    }
    function Stop-XrayUntilOff {
        for ($i = 0; $i -lt 4; $i++) { Stop-Process -Name xray -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 3 }
    }

    # EV-025 the tunnel works with the kill switch on, and the filters are there.
    $holder = Start-Holder @('--allow-lan')
    $n = Get-KillFilters
    $gw = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Where-Object { $_.InterfaceAlias -notlike 'TunRay*' } | Select-Object -First 1).NextHop
    $lan = if ($gw) { Test-Connection $gw -Count 1 -Quiet } else { 'no gateway' }
    Write-Result 'EV-025' $(if ((Test-Tunnel) -like 'ok*' -and $n -gt 0) { 'pass' } else { 'FAIL' }) "$(Test-Tunnel); $n kill switch filters; gateway $gw answers: $lan"

    # EV-026 Xray stops 4 times: VPN mode ends, and traffic and lookups stay blocked.
    Stop-XrayUntilOff
    $st = Invoke-Svc @('status')
    $open = Test-Open
    $dns = try { $null = Resolve-DnsName example.com -DnsOnly -QuickTimeout -ErrorAction Stop; 'answered' } catch { 'blocked' }
    Write-Result 'EV-026' $(if ($st.text -like '*"blocking": true*' -and -not $open -and $dns -eq 'blocked') { 'pass' } else { 'FAIL' }) "web open $open, lookup $dns; $($st.text.Substring(0, [Math]::Min(300, $st.text.Length)))"

    # EV-027 while blocked, the service still looks names up and a new start gets through.
    $lk = Invoke-Svc @('lookup', 'example.com')
    $r = Invoke-Svc @('start', $Server, '--kill-switch', '--allow-lan')
    Write-Result 'EV-027' $(if ($lk.text -like '*"found"*example.com*' -and $r.ok -and (Test-Tunnel) -like 'ok*') { 'pass' } else { 'FAIL' }) "lookup: $($lk.text.Substring(0, [Math]::Min(200, $lk.text.Length))); start ok $($r.ok); $(Test-Tunnel)"

    # EV-028 Stop removes every filter and traffic flows directly again.
    $null = Invoke-Svc @('stop')
    Start-Sleep -Seconds 2
    $n = Get-KillFilters
    Write-Result 'EV-028' $(if ($n -eq 0 -and (Test-Open)) { 'pass' } else { 'FAIL' }) "$n kill switch filters left after stop"
    Stop-Process -Id $holder.Id -Force -ErrorAction SilentlyContinue

    # EV-029 the client that turned it on goes away: the block ends about 30 s later.
    $holder = Start-Holder @()
    Stop-XrayUntilOff
    Stop-Process -Id $holder.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 5
    $early = Get-KillFilters
    Start-Sleep -Seconds 35
    $late = Get-KillFilters
    Write-Result 'EV-029' $(if ($early -gt 0 -and $late -eq 0 -and (Test-Open)) { 'pass' } else { 'FAIL' }) "filters 5 s after the client left: $early, 40 s after: $late"

    # EV-030 the service process dies while blocking: Windows removes the filters with it.
    $holder = Start-Holder @()
    Stop-XrayUntilOff
    Stop-Process -Id $console.Id -Force
    Start-Sleep -Seconds 2
    $n = Get-KillFilters
    Write-Result 'EV-030' $(if ($n -eq 0 -and (Test-Open)) { 'pass' } else { 'FAIL' }) "$n kill switch filters after the service was killed"
    Stop-Process -Id $holder.Id -Force -ErrorAction SilentlyContinue
    $console = Start-Process $svc -ArgumentList 'run-console' -PassThru -WindowStyle Minimized
    Start-Sleep -Seconds 2

    Write-Result 'EV-008' 'manual' 'network drop, sleep and resume, another VPN connected, OpenVPN, EV-020 to EV-024: see elevated-tests.md'
}
finally {
    $null = Invoke-Svc @('stop') 30
    Stop-Process -Id $console.Id -Force -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $wd -Confirm:$false -ErrorAction SilentlyContinue
    Copy-Item 'C:\ProgramData\TunRay\svc.log' "$Out\svc.log" -ErrorAction SilentlyContinue
}
