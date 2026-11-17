param([Parameter(Mandatory=$true)][ValidateSet('1.0.0-rc.3.test.1','1.0.0-rc.3.test.2')][string]$Version)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Security
$workspace=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$identity=Get-Content (Join-Path $workspace 'artifacts\updater-validation\identity.json') -Raw | ConvertFrom-Json
if(!$identity.testOnly){throw 'Not a disposable validation identity'}
$env:TAURI_SIGNING_PRIVATE_KEY=$identity.privateKey
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=[Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes((Join-Path $identity.keyDirectory 'password.dpapi')),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser))
$env:WINDROP_VALIDATION_CA_PEM=[IO.File]::ReadAllText((Join-Path $identity.keyDirectory 'tls.crt'))
try{
    & node node_modules/@tauri-apps/cli/tauri.js build --features integration-harness --config ("artifacts/updater-validation/$Version.json")
    if($LASTEXITCODE -ne 0){throw 'Validation build failed'}
    $source=Join-Path $workspace ("src-tauri\target\release\bundle\nsis\WinDropUpdaterValidation_$($Version)_x64-setup.exe")
    Copy-Item -LiteralPath $source -Destination (Join-Path $workspace ("artifacts\updater-validation\$Version.exe"))
    Copy-Item -LiteralPath ($source+'.sig') -Destination (Join-Path $workspace ("artifacts\updater-validation\$Version.exe.sig"))
}finally{
    Remove-Item Env:/TAURI_SIGNING_PRIVATE_KEY,Env:/TAURI_SIGNING_PRIVATE_KEY_PASSWORD,Env:/WINDROP_VALIDATION_CA_PEM -ErrorAction SilentlyContinue
}
