# Packs each addon in addons\ into dist\<id>.volna, ready to be installed from a file or put on a site.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force dist | Out-Null
foreach ($manifest in Get-ChildItem addons\*\addon.json) {
    $id = (Get-Content $manifest -Raw -Encoding UTF8 | ConvertFrom-Json).id
    # Compress-Archive only writes files named .zip.
    $zip = Join-Path $PSScriptRoot "dist\$id.zip"
    Compress-Archive -Path (Join-Path $manifest.DirectoryName '*') -DestinationPath $zip -Force
    Move-Item $zip "dist\$id.volna" -Force
    Write-Output (Join-Path $PSScriptRoot "dist\$id.volna")
}
