# Build & sign EbutYou (minSdk 10 Gingerbread -> targetSdk 36, single-DEX R8 shrunk)
param(
    [switch]$SkipVerify
)
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Manifest = Join-Path $Root "AndroidManifest.xml"
$ResDir = Join-Path $Root "res"
$SrcDir = Join-Path $Root "src"
$LibsDir = Join-Path $Root "libs"
$DistDir = Join-Path $Root "dist"
$KeyDir = Join-Path $Root "keystore"
$Keystore = Join-Path $KeyDir "ebutyou_release.keystore"
$ProguardRules = Join-Path $Root "proguard-rules.pro"

$BuildTools = "F:\Personal_Project\Android\sdk\build-tools\36.1.0"
$AndroidJar = "F:\Personal_Project\Android\sdk\platforms\android-36\android.jar"
$Aapt2 = Join-Path $BuildTools "aapt2.exe"
$D8Jar = Join-Path $BuildTools "lib\d8.jar"
$Zipalign = Join-Path $BuildTools "zipalign.exe"
$Apksigner = Join-Path $BuildTools "apksigner.bat"
$Javac = "E:\Java_JDKs\jdk-8\bin\javac.exe"
$Java = "E:\Java_JDKs\jdk-17\bin\java.exe"
$JarTool = "E:\Java_JDKs\jdk-17\bin\jar.exe"
$Keytool = "E:\Java_JDKs\jdk-17\bin\keytool.exe"

$env:JAVA_HOME = "E:\Java_JDKs\jdk-17"
$env:PATH = "E:\Java_JDKs\jdk-17\bin;$env:PATH"

New-Item -ItemType Directory -Force -Path $DistDir, $KeyDir | Out-Null

# Ensure BouncyCastle jars are present
if (-not (Test-Path (Join-Path $LibsDir "bctls-jdk15to18-1.72.jar"))) {
    & (Join-Path $PSScriptRoot "fetch_libs.ps1")
}

if (-not (Test-Path $Keystore)) {
    Write-Host "Generating signing keystore at $Keystore..."
    & $Keytool -genkeypair -v -keystore $Keystore -storepass ebutyou2026 -keypass ebutyou2026 `
        -alias ebutyou -keyalg RSA -keysize 2048 -validity 10000 `
        -dname "CN=EbutYou, O=CayGao, C=VN"
    if ($LASTEXITCODE -ne 0) { throw "keytool failed" }
}

$Work = Join-Path $env:TEMP "ebutyou_build_$([System.Diagnostics.Process]::GetCurrentProcess().Id)"
if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
New-Item -ItemType Directory -Force -Path "$Work\compiled_res", "$Work\gen", "$Work\classes", "$Work\dex" | Out-Null

try {
    Write-Host "=== 1. aapt2 compile ==="
    & $Aapt2 compile --dir $ResDir -o "$Work\compiled_res\res.zip"
    if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

    Write-Host "=== 2. aapt2 link (minSdk=10, targetSdk=36) ==="
    $ProtoApk = Join-Path $Work "proto.apk"
    & $Aapt2 link -I $AndroidJar --manifest $Manifest `
        --min-sdk-version 10 --target-sdk-version 36 `
        --java "$Work\gen" -o $ProtoApk --auto-add-overlay "$Work\compiled_res\res.zip"
    if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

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

    Write-Host "=== 4. R8 shrink & dex (min-api=10, single-DEX) ==="
    $R8Args = @(
        "-Xmx1536m",
        "-cp", $D8Jar,
        "com.android.tools.r8.R8",
        "--release",
        "--min-api", "10",
        "--lib", $AndroidJar,
        "--pg-conf", $ProguardRules,
        "--output", "$Work\dex",
        $ClassesJar
    ) + $LibJars
    & $Java @R8Args
    if ($LASTEXITCODE -ne 0) { throw "R8 failed" }

    $DexFiles = Get-ChildItem "$Work\dex" -Filter "*.dex" | Sort-Object Name
    Write-Host "DEX files generated: $($DexFiles.Count)"
    if ($DexFiles.Count -ne 1) {
        throw "Expected single classes.dex for API 10, got $($DexFiles.Count): $($DexFiles.Name -join ', ')"
    }
    $DexPath = $DexFiles[0].FullName
    python -c "import struct; d=open(r'$DexPath','rb').read(112); print(f'DEX size={len(open(r\"$DexPath\",\"rb\").read()):,} bytes | string_ids={struct.unpack_from(\"<I\",d,56)[0]:,} | type_ids={struct.unpack_from(\"<I\",d,64)[0]:,} | method_ids={struct.unpack_from(\"<I\",d,88)[0]:,}')"

    Write-Host "=== 5. Package, 16KB zipalign & sign ==="
    $WithDex = Join-Path $Work "with_dex.apk"
    python -c "import zipfile, shutil; shutil.copyfile(r'$ProtoApk', r'$WithDex'); z=zipfile.ZipFile(r'$WithDex','a',compression=zipfile.ZIP_DEFLATED); z.write(r'$DexPath','classes.dex'); z.close()"
    if ($LASTEXITCODE -ne 0) { throw "zip classes.dex failed" }

    $Aligned = Join-Path $Work "aligned.apk"
    & $Zipalign -f -P 16 4 $WithDex $Aligned
    if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }
    & $Zipalign -c -P 16 4 $Aligned
    if ($LASTEXITCODE -ne 0) { throw "zipalign check failed" }

    $OutApk = Join-Path $DistDir "EbutYou.apk"
    if (Test-Path $OutApk) { Remove-Item -Force $OutApk }
    & $Apksigner sign --ks $Keystore --ks-pass pass:ebutyou2026 --ks-key-alias ebutyou --key-pass pass:ebutyou2026 `
        --v1-signing-enabled true --v2-signing-enabled true --v3-signing-enabled true `
        --out $OutApk $Aligned
    if ($LASTEXITCODE -ne 0) { throw "apksigner failed" }

    if (-not $SkipVerify) {
        & $Apksigner verify --verbose $OutApk | Select-String "Verifies|Verified using v"
        if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed" }
        & $Aapt2 dump badging $OutApk | Select-String "package:|sdkVersion|targetSdkVersion|application-label:"
    }

    $kb = [Math]::Round((Get-Item $OutApk).Length / 1KB, 2)
    Write-Host "SUCCESS: $OutApk ($kb KB)"
} finally {
    if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
}
