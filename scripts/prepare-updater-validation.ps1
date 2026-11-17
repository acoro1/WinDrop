# Disposable signing identity for A -> B acceptance, never a distribution key.
$ErrorActionPreference='Stop'
$workspace=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$keyRoot=Join-Path $env:LOCALAPPDATA ('WinDrop\ValidationSigning\'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $keyRoot | Out-Null
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
& icacls $keyRoot /inheritance:r /grant:r "*$($sid):(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' | Out-Null
if($LASTEXITCODE -ne 0){throw 'Could not protect disposable key directory'}
Add-Type -AssemblyName System.Security
$random=New-Object byte[] 32;$rng=[Security.Cryptography.RandomNumberGenerator]::Create();try{$rng.GetBytes($random)}finally{$rng.Dispose()}
$password=[Convert]::ToBase64String($random)
$protected=[Security.Cryptography.ProtectedData]::Protect([Text.Encoding]::UTF8.GetBytes($password),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
[IO.File]::WriteAllBytes((Join-Path $keyRoot 'password.dpapi'),$protected)
$private=Join-Path $keyRoot 'validation.key'
$output=& node node_modules/@tauri-apps/cli/tauri.js signer generate --ci --password $password --write-keys $private 2>&1
if($LASTEXITCODE -ne 0){throw 'Official Tauri validation key generation failed'}
$openssl='C:\Program Files\Git\usr\bin\openssl.exe'
$ErrorActionPreference='Continue'
$tlsOutput=& $openssl req -x509 -newkey rsa:2048 -nodes -keyout (Join-Path $keyRoot 'tls.key') -out (Join-Path $keyRoot 'tls.crt') -days 3 -subj '/CN=127.0.0.1' -addext 'subjectAltName=IP:127.0.0.1' 2>&1
$tlsExit=$LASTEXITCODE;$ErrorActionPreference='Stop'
if($tlsExit -ne 0){throw 'Could not prepare loopback TLS certificate'}
$pub=[IO.File]::ReadAllText($private+'.pub').Trim()
$artifact=Join-Path $workspace 'artifacts\updater-validation';New-Item -ItemType Directory -Path $artifact -Force | Out-Null
$receipt=@{keyDirectory=$keyRoot;privateKey=$private;publicKey=$pub;testOnly=$true;endpoint='https://127.0.0.1:39451/latest.json'}
$receipt | ConvertTo-Json | Set-Content (Join-Path $artifact 'identity.json') -Encoding utf8
foreach($version in @('1.0.0-rc.3.test.1','1.0.0-rc.3.test.2')){
    $config=@{productName='WinDropUpdaterValidation';mainBinaryName='windrop-updater-validation';identifier='org.windrop.updater-validation';version=$version;bundle=@{createUpdaterArtifacts=$true};plugins=@{updater=@{pubkey=$pub;endpoints=@($receipt.endpoint);requireSignedVersion=$true;windows=@{installMode='quiet'}}}}
    [IO.File]::WriteAllText((Join-Path $artifact ("$version.json")),($config | ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))
}
Write-Output 'Disposable official Tauri signing identity and pinned loopback TLS validation configuration prepared. Production key/distribution configuration unchanged.'
