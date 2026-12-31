# Build EbutYou PC v2.0.0 Native Desktop (Rust + egui + libmpv, ZERO Edge/WebView!)
$ErrorActionPreference = "Stop"

$PcRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$ProjRoot = (Resolve-Path (Join-Path $PcRoot "..")).Path
$DistDir = Join-Path $ProjRoot "dist"
$PortableDir = Join-Path $DistDir "EbutYouPC"
$TargetExe = Join-Path $DistDir "EbutYouPC.exe"
$RuntimeDll = Join-Path $PcRoot "runtime\libmpv-2.dll"
$GuideSrc = Join-Path $DistDir "HUONG_DAN_PC.txt"
$ZipOut = Join-Path $DistDir "EbutYouPC-v2.0.0-win64-portable.zip"

Get-Process -Name "EbutYouPC" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

if (-not (Test-Path $RuntimeDll)) {
    & (Join-Path $PSScriptRoot "fetch_libmpv.ps1")
}

if (-not (Test-Path (Join-Path $PcRoot "assets\ebutyou.ico"))) {
    python (Join-Path $PSScriptRoot "gen_ico.py")
    if ($LASTEXITCODE -ne 0) { throw "gen_ico.py failed" }
}

. "F:\Personal_Project\Android\TTS_android\pc-reader-rs\scripts\rust_env.ps1"

Write-Host "=== 1. cargo test ==="
cargo test --manifest-path (Join-Path $PcRoot "Cargo.toml")
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

Write-Host "=== 2. cargo build --release ==="
cargo build --release --manifest-path (Join-Path $PcRoot "Cargo.toml")
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

New-Item -ItemType Directory -Force -Path $DistDir, $PortableDir | Out-Null
Copy-Item -Force (Join-Path $PcRoot "target\release\ebutyou-pc.exe") $TargetExe
Copy-Item -Force $RuntimeDll (Join-Path $DistDir "libmpv-2.dll")

Copy-Item -Force $TargetExe (Join-Path $PortableDir "EbutYouPC.exe")
Copy-Item -Force $RuntimeDll (Join-Path $PortableDir "libmpv-2.dll")
if (Test-Path $GuideSrc) { Copy-Item -Force $GuideSrc (Join-Path $PortableDir "HUONG_DAN_PC.txt") }

Write-Host "=== 3. Verify DLL dependencies ==="
$objdump = "E:\personal_tool\.rust-env\mingw64\bin\objdump.exe"
if (Test-Path $objdump) {
    $dlls = & $objdump -p $TargetExe | Select-String "DLL Name:" | ForEach-Object { $_.Line.Trim() }
    $dlls | ForEach-Object { Write-Host "  $_" }
    $bad = $dlls | Where-Object { $_ -match "libgcc|libwinpthread|libstdc\+\+" }
    if ($bad) {
        Write-Warning "Found non-OS MinGW DLL dependencies: $($bad -join ', ')"
    } else {
        Write-Host "PASS: 0 MinGW runtime DLL dependencies!"
    }
}

Write-Host "=== 4. Create portable release ZIP ==="
if (Test-Path $ZipOut) { Remove-Item -Force $ZipOut }
Compress-Archive -Path "$PortableDir\*" -DestinationPath $ZipOut -CompressionLevel Optimal

$mbExe = [Math]::Round((Get-Item $TargetExe).Length / 1MB, 2)
$mbDll = [Math]::Round((Get-Item (Join-Path $DistDir "libmpv-2.dll")).Length / 1MB, 2)
$mbZip = [Math]::Round((Get-Item $ZipOut).Length / 1MB, 2)
Write-Host "SUCCESS: $TargetExe ($mbExe MB) + libmpv-2.dll ($mbDll MB)"
Write-Host "PORTABLE ZIP: $ZipOut ($mbZip MB)"
