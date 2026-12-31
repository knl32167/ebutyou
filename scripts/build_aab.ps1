# Build & sign Google Play Android App Bundle (dist/EbutYou.aab, minSdk=10 -> targetSdk=36)
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Manifest = Join-Path $Root "AndroidManifest.xml"
$ResDir = Join-Path $Root "res"
$SrcDir = Join-Path $Root "src"
$LibsDir = Join-Path $Root "libs"
$ToolsDir = Join-Path $LibsDir "tools"
$DistDir = Join-Path $Root "dist"
$Keystore = Join-Path $Root "keystore\ebutyou_release.keystore"
$ProguardRules = Join-Path $Root "proguard-rules.pro"
$BundletoolJar = Join-Path $ToolsDir "bundletool-all.jar"

$BuildTools = "F:\Personal_Project\Android\sdk\build-tools\36.1.0"
$AndroidJar = "F:\Personal_Project\Android\sdk\platforms\android-36\android.jar"
$Aapt2 = Join-Path $BuildTools "aapt2.exe"
$D8Jar = Join-Path $BuildTools "lib\d8.jar"
$Javac = "E:\Java_JDKs\jdk-8\bin\javac.exe"
$Java = "E:\Java_JDKs\jdk-17\bin\java.exe"
$JarTool = "E:\Java_JDKs\jdk-17\bin\jar.exe"
$Jarsigner = "E:\Java_JDKs\jdk-17\bin\jarsigner.exe"

$env:JAVA_HOME = "E:\Java_JDKs\jdk-17"
$env:PATH = "E:\Java_JDKs\jdk-17\bin;$env:PATH"

New-Item -ItemType Directory -Force -Path $DistDir, $ToolsDir | Out-Null

if (-not (Test-Path (Join-Path $LibsDir "bctls-jdk15to18-1.72.jar"))) {
    & (Join-Path $PSScriptRoot "fetch_libs.ps1")
}
if (-not (Test-Path $Keystore)) {
    throw "Keystore not found at $Keystore. Run scripts/build_apk.ps1 first."
}
if (-not (Test-Path $BundletoolJar)) {
    Write-Host "Downloading official Google bundletool..."
    $btUrl = "https://github.com/google/bundletool/releases/download/1.17.2/bundletool-all-1.17.2.jar"
    & curl.exe -fL -sS -o $BundletoolJar $btUrl
    if ($LASTEXITCODE -ne 0) { throw "Failed to download bundletool" }
}

$Work = Join-Path $env:TEMP "ebutyou_aab_$([System.Diagnostics.Process]::GetCurrentProcess().Id)"
if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
New-Item -ItemType Directory -Force -Path "$Work\compiled_res", "$Work\gen", "$Work\classes", "$Work\dex", "$Work\proto_unpacked", "$Work\base\manifest", "$Work\base\dex" | Out-Null

try {
    Write-Host "=== 1. aapt2 compile ==="
    & $Aapt2 compile --dir $ResDir -o "$Work\compiled_res\res.zip"
    if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

    Write-Host "=== 2. aapt2 link --proto-format (minSdk=10, targetSdk=36) ==="
    $ProtoApk = Join-Path $Work "proto.apk"
    & $Aapt2 link --proto-format -I $AndroidJar --manifest $Manifest `
        --min-sdk-version 10 --target-sdk-version 36 `
        --java "$Work\gen" -o $ProtoApk --auto-add-overlay "$Work\compiled_res\res.zip"
    if ($LASTEXITCODE -ne 0) { throw "aapt2 link --proto-format failed" }

    Write-Host "=== 3. javac -source 1.7 -target 1.7 ==="
    $LibJars = Get-ChildItem $LibsDir -Filter "*.jar" | Select-Object -ExpandProperty FullName
    $Classpath = ($AndroidJar + ";" + ($LibJars -join ";"))
    $JavaFiles = @(
        Get-ChildItem $SrcDir -Filter "*.java" -Recurse | Select-Object -ExpandProperty FullName
        Get-ChildItem "$Work\gen" -Filter "*.java" -Recurse | Select-Object -ExpandProperty FullName
    )
    $ArgFile = Join-Path $Work "sources.txt"
    $JavaFiles | ForEach-Object { '"' + ($_ -replace '\\', '/') + '"' } | Set-Content -Encoding ASCII $ArgFile
    & $Javac -source 1.7 -target 1.7 -encoding UTF-8 -bootclasspath $AndroidJar -cp $Classpath -d "$Work\classes" "@$ArgFile"
    if ($LASTEXITCODE -ne 0) { throw "javac failed" }

    $ClassesJar = Join-Path $Work "classes.jar"
    & $JarTool cf $ClassesJar -C "$Work\classes" .
    if ($LASTEXITCODE -ne 0) { throw "jar failed" }

    Write-Host "=== 4. R8 shrink & dex (single-DEX) ==="
    $R8Args = @(
        "-Xmx1536m", "-cp", $D8Jar, "com.android.tools.r8.R8",
        "--release", "--min-api", "10", "--lib", $AndroidJar,
        "--pg-conf", $ProguardRules, "--output", "$Work\dex",
        $ClassesJar
    ) + $LibJars
    & $Java @R8Args
    if ($LASTEXITCODE -ne 0) { throw "R8 failed" }

    Write-Host "=== 5. Assemble base.zip module & build AAB ==="
    python -c "import zipfile, os, shutil; z=zipfile.ZipFile(r'$ProtoApk'); z.extractall(r'$Work\proto_unpacked'); z.close(); shutil.copyfile(r'$Work\proto_unpacked\AndroidManifest.xml', r'$Work\base\manifest\AndroidManifest.xml'); shutil.copyfile(r'$Work\proto_unpacked\resources.pb', r'$Work\base\resources.pb'); res_src=r'$Work\proto_unpacked\res'; res_dst=r'$Work\base\res'; os.path.isdir(res_src) and shutil.copytree(res_src, res_dst); shutil.copyfile(r'$Work\dex\classes.dex', r'$Work\base\dex\classes.dex'); base_zip=r'$Work\base.zip'; bz=zipfile.ZipFile(base_zip,'w',compression=zipfile.ZIP_DEFLATED); [bz.write(os.path.join(dp,fn), os.path.relpath(os.path.join(dp,fn), r'$Work\base').replace(os.sep,'/')) for dp,_,fns in os.walk(r'$Work\base') for fn in fns]; bz.close()"
    if ($LASTEXITCODE -ne 0) { throw "assemble base.zip failed" }

    $OutAab = Join-Path $DistDir "EbutYou.aab"
    if (Test-Path $OutAab) { Remove-Item -Force $OutAab }
    & $Java -jar $BundletoolJar build-bundle --modules="$Work\base.zip" --output=$OutAab
    if ($LASTEXITCODE -ne 0) { throw "bundletool build-bundle failed" }

    Write-Host "=== 6. Sign & validate AAB ==="
    & $Jarsigner -keystore $Keystore -storepass ebutyou2026 -keypass ebutyou2026 `
        -sigalg SHA256withRSA -digestalg SHA-256 $OutAab ebutyou
    if ($LASTEXITCODE -ne 0) { throw "jarsigner failed" }

    & $Java -jar $BundletoolJar validate --bundle=$OutAab
    if ($LASTEXITCODE -ne 0) { throw "bundletool validate failed" }

    $kb = [Math]::Round((Get-Item $OutAab).Length / 1KB, 2)
    Write-Host "SUCCESS: $OutAab ($kb KB)"
} finally {
    if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
}
