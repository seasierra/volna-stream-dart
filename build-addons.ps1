# Builds the addons in addons\, each into a folder of its own under dist\addons, ready to be picked
# with "Install from folder" in the app. With -Install they are also put where the app looks for them.
param([switch]$Install)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'addons\target' }
cargo build --release --manifest-path addons\Cargo.toml --target-dir $target
if ($LASTEXITCODE -ne 0) { throw 'the addons did not build' }
foreach ($manifest in Get-ChildItem addons\*\addon.json) {
    $addon = Get-Content $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
    $places = @(Join-Path $PSScriptRoot "dist\addons\$($addon.id)")
    if ($Install) { $places += Join-Path $env:APPDATA "dev.volnastream\addons\$($addon.id)" }
    foreach ($place in $places) {
        New-Item -ItemType Directory -Force $place | Out-Null
        Copy-Item $manifest, (Join-Path $target "release\$($addon.program)") $place
        Write-Output $place
    }
}
