# Fetch pure-Java BouncyCastle TLS 1.2 libraries (zero native .so, Android 2.3.3 API 10 compatible)
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$LibsDir = Join-Path $Root "libs"
New-Item -ItemType Directory -Force -Path $LibsDir | Out-Null

$GradleBcProv = Join-Path $env:USERPROFILE ".gradle\caches\modules-2\files-2.1\org.bouncycastle\bcprov-jdk15to18\1.72\1c53885369e89f9798974bf633b55a764c54b5c61\bcprov-jdk15to18-1.72.jar"
$DstBcProv = Join-Path $LibsDir "bcprov-jdk15to18-1.72.jar"
if (-not (Test-Path $DstBcProv)) {
    if (Test-Path $GradleBcProv) {
        Copy-Item -Force $GradleBcProv $DstBcProv
        Write-Host "Copied bcprov from Gradle cache"
    } else {
        Invoke-WebRequest -UseBasicParsing -Uri "https://repo1.maven.org/maven2/org/bouncycastle/bcprov-jdk15to18/1.72/bcprov-jdk15to18-1.72.jar" -OutFile $DstBcProv
    }
}

$Downloads = @(
    @{ Name = "bctls-jdk15to18-1.72.jar"; Url = "https://repo1.maven.org/maven2/org/bouncycastle/bctls-jdk15to18/1.72/bctls-jdk15to18-1.72.jar" },
    @{ Name = "bcutil-jdk15to18-1.72.jar"; Url = "https://repo1.maven.org/maven2/org/bouncycastle/bcutil-jdk15to18/1.72/bcutil-jdk15to18-1.72.jar" }
)
foreach ($d in $Downloads) {
    $dst = Join-Path $LibsDir $d.Name
    if (-not (Test-Path $dst) -or (Get-Item $dst).Length -lt 10000) {
        Write-Host "Downloading $($d.Name)..."
        Invoke-WebRequest -UseBasicParsing -Uri $d.Url -OutFile $dst
    }
}

Get-ChildItem $LibsDir -Filter "*.jar" | ForEach-Object {
    "{0} ({1:N0} bytes)" -f $_.Name, $_.Length
}
