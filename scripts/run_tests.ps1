# Pure-JVM unit tests for EbutYou core modules (TLS 1.2, Range proxy, Auth, InnerTube/Piped parsers, StreamSelector)
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$SrcDir = Join-Path $Root "src"
$TestDir = Join-Path $Root "tests"
$LibsDir = Join-Path $Root "libs"
$JsonJar = "C:\Users\Kien-DX\.gradle\caches\modules-2\files-2.1\org.json\json\20240303\ebb88e8fb5122b7506d5cf1d69f1ccdb790d22a\json-20240303.jar"
$Javac = "E:\Java_JDKs\jdk-17\bin\javac.exe"
$Java = "E:\Java_JDKs\jdk-17\bin\java.exe"

if (-not (Test-Path (Join-Path $LibsDir "bctls-jdk15to18-1.72.jar"))) {
    & (Join-Path $PSScriptRoot "fetch_libs.ps1")
}

$Work = Join-Path $env:TEMP "ebutyou_tests_$([System.Diagnostics.Process]::GetCurrentProcess().Id)"
if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
New-Item -ItemType Directory -Force -Path "$Work\classes" | Out-Null

try {
    $LibJars = @(Get-ChildItem $LibsDir -Filter "*.jar" | Select-Object -ExpandProperty FullName) + @($JsonJar)
    $Cp = $LibJars -join ";"

    $Sources = @(
        "$SrcDir\com\caygao\ebutyou\net\BcTlsHttpClient.java",
        "$SrcDir\com\caygao\ebutyou\net\HttpResponseData.java",
        "$SrcDir\com\caygao\ebutyou\net\HttpTransport.java",
        "$SrcDir\com\caygao\ebutyou\net\LocalRangeProxy.java",
        "$SrcDir\com\caygao\ebutyou\net\PairingLoginServer.java",
        "$SrcDir\com\caygao\ebutyou\api\VideoModels.java",
        "$SrcDir\com\caygao\ebutyou\api\AccountAuth.java",
        "$SrcDir\com\caygao\ebutyou\api\InnerTubeParser.java",
        "$SrcDir\com\caygao\ebutyou\api\InvidiousParser.java",
        "$SrcDir\com\caygao\ebutyou\api\MirrorPool.java",
        "$SrcDir\com\caygao\ebutyou\api\PipedParser.java",
        "$SrcDir\com\caygao\ebutyou\api\StreamSelector.java",
        "$SrcDir\com\caygao\ebutyou\api\MediaRepository.java"
    )
    $Sources = $Sources | Where-Object { Test-Path $_ }
    $Sources += (Get-ChildItem $TestDir -Filter "*.java" -Recurse | Select-Object -ExpandProperty FullName)

    & $Javac -encoding UTF-8 -cp $Cp -d "$Work\classes" $Sources
    if ($LASTEXITCODE -ne 0) { throw "Test compilation failed" }

    & $Java -cp "$Work\classes;$Cp" com.caygao.ebutyou.AllTests
    if ($LASTEXITCODE -ne 0) { throw "Unit tests failed" }
} finally {
    if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
}
