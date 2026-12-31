# Download official libmpv-2.dll (standard x86_64, no AVX2 requirement) into pc-app/runtime/
$ErrorActionPreference = "Stop"

$PcRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$RuntimeDir = Join-Path $PcRoot "runtime"
$OutDll = Join-Path $RuntimeDir "libmpv-2.dll"

if ((Test-Path $OutDll) -and ((Get-Item $OutDll).Length -gt 10MB)) {
    $mb = [Math]::Round((Get-Item $OutDll).Length / 1MB, 2)
    Write-Host "libmpv-2.dll already cached: $OutDll ($mb MB)"
    exit 0
}

New-Item -ItemType Directory -Force -Path $RuntimeDir | Out-Null

Write-Host "Querying latest shinchiro/mpv-winbuild-cmake release..."
$rel = Invoke-RestMethod -Uri "https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest" -Headers @{ "User-Agent" = "EbutYou-Build" }
$asset = $rel.assets | Where-Object { $_.name -match "^mpv-dev-x86_64-2.*\.7z$" -and $_.name -notmatch "-v3-" } | Select-Object -First 1
if (-not $asset) {
    throw "Could not find standard mpv-dev-x86_64-*.7z asset in release $($rel.tag_name)"
}

$TmpDir = Join-Path $env:TEMP "ebutyou_libmpv_$([System.Diagnostics.Process]::GetCurrentProcess().Id)"
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null
$Archive = Join-Path $TmpDir $asset.name

try {
    Write-Host "Downloading $($asset.name) ($([Math]::Round($asset.size / 1MB, 2)) MB)..."
    & curl.exe -fL -sS -o $Archive $asset.browser_download_url
    if ($LASTEXITCODE -ne 0) { throw "curl download failed ($LASTEXITCODE)" }

    Write-Host "Extracting libmpv-2.dll..."
    $SevenZ = @("C:\Program Files\7-Zip\7z.exe", "C:\Program Files (x86)\7-Zip\7z.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $SevenZ) {
        $cmd7 = Get-Command 7z, 7zr -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($cmd7) { $SevenZ = $cmd7.Source }
    }
    if ($SevenZ) {
        & $SevenZ e -y "-o$TmpDir" $Archive libmpv-2.dll | Out-Null
        if ($LASTEXITCODE -ne 0) {
            & $SevenZ x -y "-o$TmpDir" $Archive | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "7z extract failed ($LASTEXITCODE)" }
        }
    } else {
        $SevenZr = Join-Path $TmpDir "7zr.exe"
        & curl.exe -fL -sS -o $SevenZr "https://www.7-zip.org/a/7zr.exe"
        if ($LASTEXITCODE -ne 0) { throw "Failed to download 7zr.exe" }
        & $SevenZr e -y "-o$TmpDir" $Archive libmpv-2.dll | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "7zr extract failed ($LASTEXITCODE)" }
    }

    $Found = Get-ChildItem -Path $TmpDir -Filter "libmpv-2.dll" -Recurse | Select-Object -First 1
    if (-not $Found) { throw "libmpv-2.dll not found inside $($asset.name)" }

    Copy-Item -Force $Found.FullName $OutDll

    # Verify PE MZ header and reasonable size
    $bytes = [System.IO.File]::ReadAllBytes($OutDll)
    if ($bytes.Length -lt 10MB -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
        throw "Invalid libmpv-2.dll PE binary"
    }
    $mb = [Math]::Round($bytes.Length / 1MB, 2)
    Write-Host "SUCCESS: $OutDll ($mb MB, release $($rel.tag_name))"
} finally {
    if (Test-Path $TmpDir) { Remove-Item -Recurse -Force $TmpDir }
}
