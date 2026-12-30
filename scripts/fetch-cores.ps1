# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Downloads the pinned Xray build, Wintun and OpenVPN, and checks each file against the hashes the engine pins.
# OpenVPN comes from its signed MSI; reading the MSI needs Python 3 (the olefile package is installed, hash-pinned).
param([string]$Dest = 'core/cores', [ValidateSet('x64', 'x86', 'arm64')][string]$Arch = 'x64')

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$of = @{
  x64   = @{ rust = 'x86_64'; xray = '64'; wintun = 'amd64'; wintunHash = 'e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce'; msi = 'amd64'; msiHash = '31809e97debe44c12be06ed892c2a43e55b67b31cb852827b7ec8f2d6c0b8dc6' }
  x86   = @{ rust = 'x86'; xray = '32'; wintun = 'x86'; wintunHash = 'd694fa46ab4cfebcb2632d094c7aa97278eef2f8052438621766d863ae98a931'; msi = 'x86'; msiHash = 'bbf4c4b76f6255ccb2fbec0203fe72e6c6269dfb7cb075436da69faff90c6101' }
  arm64 = @{ rust = 'aarch64'; xray = 'arm64-v8a'; wintun = 'arm64'; wintunHash = 'f7ba89005544be9d85231a9e0d5f23b2d15b3311667e2dad0debd344918a3f80'; msi = 'arm64'; msiHash = '1c5e21a537fb920f251de9f842f2582d744901d45a1cc5f1e911eade87b2d63f' }
}[$Arch]
# The table the engine pins for this processor, in one of its source files.
function Get-Pinned([string]$File, [string]$Name) {
  $source = Get-Content (Join-Path $root "core/crates/vpn-core/src/$File") -Raw
  $block = [regex]::Match($source, "(?s)#\[cfg\(all\(windows, target_arch = `"$($of.rust)`"\)\)\]\s*pub const ${Name}:.*?\];")
  if (-not $block.Success) { throw "$File has no $Name for $Arch" }
  [regex]::Matches($block.Value, '\("([A-Za-z0-9._-]+)", "([0-9a-f]{64})"\)') | ForEach-Object { @{ name = $_.Groups[1].Value; hash = $_.Groups[2].Value } }
}
$xray = @(Get-Pinned 'xray/core.rs' 'PINNED')[0]
$version = $xray.name
$xrayHash = $xray.hash
$wintunHash = $of.wintunHash

$out = Join-Path $Dest $version
New-Item -ItemType Directory -Force $out | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) "tunray-cores-$version-$Arch"
New-Item -ItemType Directory -Force $tmp | Out-Null

Invoke-WebRequest "https://github.com/XTLS/Xray-core/releases/download/v$version/Xray-windows-$($of.xray).zip" -OutFile "$tmp/xray.zip"
Expand-Archive "$tmp/xray.zip" -DestinationPath "$tmp/xray" -Force
Copy-Item "$tmp/xray/xray.exe" $out -Force
$got = (Get-FileHash "$out/xray.exe" -Algorithm SHA256).Hash.ToLower()
if ($got -ne $xrayHash) { throw "xray.exe hash $got does not match the pinned $xrayHash" }

Invoke-WebRequest 'https://www.wintun.net/builds/wintun-0.14.1.zip' -OutFile "$tmp/wintun.zip"
Expand-Archive "$tmp/wintun.zip" -DestinationPath "$tmp/wintun" -Force
Copy-Item "$tmp/wintun/wintun/bin/$($of.wintun)/wintun.dll" $out -Force
$got = (Get-FileHash "$out/wintun.dll" -Algorithm SHA256).Hash.ToLower()
if ($got -ne $wintunHash) { throw "wintun.dll hash $got does not match the pinned $wintunHash" }

Write-Host "Xray $version and Wintun 0.14.1 for $Arch are in $out, hashes checked."

# OpenVPN: version and file hashes come from vpn-core/src/openvpn.rs, the same table the service checks.
$ovpnRs = Get-Content (Join-Path $root 'core/crates/vpn-core/src/openvpn.rs') -Raw
$ovpnVersion = [regex]::Match($ovpnRs, 'pub const VERSION: &str = "([^"]+)"').Groups[1].Value
$files = @(Get-Pinned 'openvpn.rs' 'FILES')
$msiName = "OpenVPN-$ovpnVersion-I002-$($of.msi).msi"
$msiHash = $of.msiHash
$licenseHash = 'bdc79e56cda498dc959e20f91620836a65c4eeff329d00de1ba2ab146baf087f'
$ovpnOut = Join-Path $Dest "openvpn-$ovpnVersion"
New-Item -ItemType Directory -Force $ovpnOut | Out-Null

Invoke-WebRequest "https://swupdate.openvpn.org/community/releases/$msiName" -OutFile "$tmp/$msiName"
$got = (Get-FileHash "$tmp/$msiName" -Algorithm SHA256).Hash.ToLower()
if ($got -ne $msiHash) { throw "$msiName hash $got does not match the pinned $msiHash" }

# The MSI keeps its files in one cabinet stream, named by MSI file keys rather than real names.
python -m pip install --quiet --require-hashes --no-deps -r (Join-Path $PSScriptRoot 'olefile-requirements.txt')
$cab = Join-Path $tmp 'openvpn.cab'
python -I -c "import sys, olefile`nole = olefile.OleFileIO(sys.argv[1])`nfor e in ole.listdir(streams=True):`n    d = ole.openstream(e).read()`n    if d[:4] == b'MSCF':`n        open(sys.argv[2], 'wb').write(d)`n        break`nelse:`n    sys.exit('no cabinet in the MSI')" "$tmp/$msiName" $cab
if ($LASTEXITCODE -ne 0) { throw 'Reading the OpenVPN MSI failed' }
$x = Join-Path $tmp 'openvpn-x'
New-Item -ItemType Directory -Force $x | Out-Null
& "$env:SystemRoot\System32\expand.exe" $cab '-F:*' $x | Out-Null

foreach ($f in $files) {
  $key = if ($f.name -eq 'openvpn.exe') { 'bin.openvpn.exe' } else { $f.name -replace '-', '_' }
  Copy-Item (Join-Path $x $key) (Join-Path $ovpnOut $f.name) -Force
  $got = (Get-FileHash (Join-Path $ovpnOut $f.name) -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $f.hash) { throw "$($f.name) hash $got does not match the pinned $($f.hash)" }
}
Copy-Item (Join-Path $x 'license.txt') (Join-Path $ovpnOut 'LICENSE.txt') -Force
$got = (Get-FileHash (Join-Path $ovpnOut 'LICENSE.txt') -Algorithm SHA256).Hash.ToLower()
if ($got -ne $licenseHash) { throw "OpenVPN license.txt hash $got does not match the pinned $licenseHash" }

Write-Host "OpenVPN $ovpnVersion for $Arch ($($files.Count) files and its licence) is in $ovpnOut, hashes checked."
