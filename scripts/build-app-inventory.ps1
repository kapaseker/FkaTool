param(
    [string] $AndroidJar,
    [string] $D8 = 'd8',
    [string] $Javac = 'javac'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (!$AndroidJar) {
    $sdk = $env:ANDROID_HOME
    if (!$sdk) {
        $sdk = Split-Path -Parent (Split-Path -Parent (Get-Command adb).Source)
    }
    $AndroidJar = Join-Path $sdk 'platforms/android-36/android.jar'
}
$output = Join-Path $root 'device-helper/app-inventory.jar'
$work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
try {
    & $Javac --release 8 -cp $AndroidJar -d $work.FullName (Join-Path $root 'device-helper/AppInventory.java')
    if ($LASTEXITCODE) { throw 'javac failed' }
    & $D8 --release --min-api 21 --lib $AndroidJar --output (Join-Path $work.FullName 'app-inventory.jar') (Join-Path $work.FullName 'fkatool/AppInventory.class')
    if ($LASTEXITCODE) { throw 'd8 failed' }
    Copy-Item -LiteralPath (Join-Path $work.FullName 'app-inventory.jar') -Destination $output
} finally {
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    if ($work.Parent.FullName.TrimEnd('\') -eq $tempRoot.TrimEnd('\')) {
        Remove-Item -LiteralPath $work.FullName -Recurse -Force
    }
}
