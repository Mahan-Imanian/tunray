# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Runs the startup reliability suite (VPN-001 to VPN-009) and saves its output.
# Usage: ./docs/audit/run-suite.ps1 -Out docs/audit/after/suite.txt
param([string]$Out = 'docs/audit/suite.txt')

$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$outPath = Join-Path $root $Out
New-Item -ItemType Directory -Force (Split-Path $outPath -Parent) | Out-Null
Push-Location (Join-Path $root 'core')
try {
    # The suite drives examples/fake_xray, which a filtered cargo test run doesn't build on its own.
    & cargo build -p vpn-core --examples 2>&1 | Out-Null
    $log = & cargo test -p vpn-core --test startup -- --test-threads 4 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $log + "exit=$code" | Set-Content -Encoding utf8 $outPath
    $log | Select-String -Pattern '^test |^test result' | ForEach-Object { $_.Line }
    "exit=$code, full output in $Out"
} finally {
    Pop-Location
}
