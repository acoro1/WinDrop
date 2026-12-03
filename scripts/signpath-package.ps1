param(
    [Parameter(Mandatory=$true)][string]$Application,
    [Parameter(Mandatory=$true)][string]$Diagnostic,
    [Parameter(Mandatory=$true)][string]$Version,
    [string]$OutputDirectory = 'artifacts/signpath/nsis-input'
)
$ErrorActionPreference = 'Stop'
$bundleConfig = Get-Content -Raw 'src-tauri/tauri.conf.json' | ConvertFrom-Json
if ($bundleConfig.version -cne $Version -or $bundleConfig.bundle.createUpdaterArtifacts -ne $false -or
    $bundleConfig.bundle.windows.signCommand -or $bundleConfig.bundle.windows.certificateThumbprint) {
    throw 'SignPath packaging requires the matching default NSIS configuration without updater artifacts or a local signer'
}
& "$PSScriptRoot/signpath-pe.ps1" -FilePath $Application -Version $Version
$applicationPath = (Resolve-Path -LiteralPath $Application).Path
$diagnosticPath = (Resolve-Path -LiteralPath $Diagnostic).Path
if ((Get-AuthenticodeSignature -LiteralPath $diagnosticPath).Status -ne 'NotSigned') {
    throw 'The diagnostic tool is outside the SignPath request and must be the unsigned build output'
}
$expected = (Get-FileHash -LiteralPath $applicationPath -Algorithm SHA256).Hash
$expectedDiagnostic = (Get-FileHash -LiteralPath $diagnosticPath -Algorithm SHA256).Hash
$targetDirectory = 'src-tauri/target/release'
New-Item -ItemType Directory -Force $targetDirectory, $OutputDirectory | Out-Null
$stagedExe = Join-Path (Resolve-Path -LiteralPath $targetDirectory).Path 'windrop.exe'
$stagedDiagnostic = Join-Path (Resolve-Path -LiteralPath $targetDirectory).Path 'windrop-diag.exe'
if ($applicationPath -ne $stagedExe) {
    Copy-Item -LiteralPath $applicationPath -Destination $stagedExe
}
if ($diagnosticPath -ne $stagedDiagnostic) {
    Copy-Item -LiteralPath $diagnosticPath -Destination $stagedDiagnostic
}
npm exec tauri bundle -- --ci --bundles nsis --no-sign --no-binary-patching
if ($LASTEXITCODE -ne 0) { throw 'NSIS packaging failed' }
if ((Get-FileHash -LiteralPath $stagedExe -Algorithm SHA256).Hash -ne $expected -or
    (Get-FileHash -LiteralPath $stagedDiagnostic -Algorithm SHA256).Hash -ne $expectedDiagnostic) {
    throw 'NSIS packaging modified a reviewed executable'
}
$installer = Join-Path $targetDirectory "bundle/nsis/WinDrop_${Version}_x64-setup.exe"
& "$PSScriptRoot/signpath-pe.ps1" -FilePath $installer -Version $Version -RequireUnsigned
Copy-Item -LiteralPath $installer -Destination (Join-Path $OutputDirectory 'WinDrop-Setup-x64.exe')
