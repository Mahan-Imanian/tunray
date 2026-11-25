# Downloads the pinned Xray build and Wintun and checks both against the hashes the engine pins.
param([string]$Dest = 'core/cores')

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$coreRs = Join-Path $root 'core/crates/vpn-core/src/xray/core.rs'
$match = Select-String -Path $coreRs -Pattern '\("(\d+\.\d+\.\d+)", "([0-9a-f]{64})"\)'
$version = $match.Matches[0].Groups[1].Value
$xrayHash = $match.Matches[0].Groups[2].Value
$wintunHash = 'e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce'

$out = Join-Path $Dest $version
New-Item -ItemType Directory -Force $out | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) "tunray-cores-$version"
New-Item -ItemType Directory -Force $tmp | Out-Null

Invoke-WebRequest "https://github.com/XTLS/Xray-core/releases/download/v$version/Xray-windows-64.zip" -OutFile "$tmp/xray.zip"
Expand-Archive "$tmp/xray.zip" -DestinationPath "$tmp/xray" -Force
Copy-Item "$tmp/xray/xray.exe" $out -Force
$got = (Get-FileHash "$out/xray.exe" -Algorithm SHA256).Hash.ToLower()
if ($got -ne $xrayHash) { throw "xray.exe hash $got does not match the pinned $xrayHash" }

Invoke-WebRequest 'https://www.wintun.net/builds/wintun-0.14.1.zip' -OutFile "$tmp/wintun.zip"
Expand-Archive "$tmp/wintun.zip" -DestinationPath "$tmp/wintun" -Force
Copy-Item "$tmp/wintun/wintun/bin/amd64/wintun.dll" $out -Force
$got = (Get-FileHash "$out/wintun.dll" -Algorithm SHA256).Hash.ToLower()
if ($got -ne $wintunHash) { throw "wintun.dll hash $got does not match the pinned $wintunHash" }

Write-Host "Xray $version and Wintun 0.14.1 are in $out, hashes checked."
