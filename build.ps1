# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Margen67
<#
.SYNOPSIS
    Personal build + install script: builds GModShade-rs for THIS machine and installs it.
.DESCRIPTION
    Uses target-cpu=native (the resulting DLL may not run on other CPUs; CI never uses this
    script). Installs nothing unless the build succeeded and the output looks like an x64 DLL.
    Only files that belong to GModShade-rs are replaced.
#>
[CmdletBinding()]
param(
    [string]$GmodDir = 'C:\Program Files (x86)\Steam\steamapps\common\GarrysMod'
)

$ErrorActionPreference = 'Stop'
$env:POWERSHELL_TELEMETRY_OPTOUT = '1'
$repo = $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'

if (!(Test-Path -LiteralPath (Join-Path $GmodDir 'garrysmod'))) {
    throw "Not a Garry's Mod folder: $GmodDir"
}

Push-Location $repo
try {
    Write-Output "== Building (nightly, release, target-cpu=native)"
    # Passed through RUSTFLAGS so it applies to the target crates only, not build scripts.
    $env:RUSTFLAGS = '-C target-cpu=native'
    cargo +nightly build --release --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE); nothing was installed" }
}
finally {
    Pop-Location
    Remove-Item Env:\RUSTFLAGS -ErrorAction SilentlyContinue
}

$dll = Join-Path $repo "target\$target\release\gmodshade.dll"
if (!(Test-Path -LiteralPath $dll)) { throw "Build output missing: $dll" }

# Check the PE header says x86-64 before touching the game folder.
$bytes = [System.IO.File]::ReadAllBytes($dll)
$peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
$machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
if ($bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A -or $machine -ne 0x8664) {
    throw "$dll is not a 64-bit Windows DLL; nothing was installed"
}
Write-Output ("Built {0} ({1:N0} bytes)" -f $dll, $bytes.Length)

$gm = Join-Path $GmodDir 'garrysmod'
$installs = @(
    # The engine's mod-shader loader finds this at start-up (GAMEBIN).
    @{ From = $dll; To = Join-Path $gm 'bin\win64\game_shader_dx9.dll' },
    # Binary module: registers the shader DLL at run time if the engine did not load it.
    @{ From = $dll; To = Join-Path $gm 'lua\bin\gmcl_gmodshade_win64.dll' }
)
foreach ($item in $installs) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $item.To) | Out-Null
    try {
        Copy-Item -LiteralPath $item.From -Destination $item.To -Force
    }
    catch {
        throw "Could not write $($item.To) (is Garry's Mod running?): $_"
    }
    Write-Output "Installed $($item.To)"
}

# The addon folder belongs entirely to GModShade-rs, so it is replaced as a whole. An older
# 'addons\gmodshade' folder from earlier builds is not touched: remove it yourself when you no
# longer need it.
$addonDest = Join-Path $gm 'addons\gmodshade-rs'
if (Test-Path -LiteralPath $addonDest) {
    Write-Output "Replacing $addonDest"
    Remove-Item -LiteralPath $addonDest -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $addonDest | Out-Null
Copy-Item -Path (Join-Path $repo 'addon\*') -Destination $addonDest -Recurse -Force
Write-Output "Installed addon to $addonDest"
Write-Output "Done. Restart Garry's Mod so the engine loads the shader DLL."
