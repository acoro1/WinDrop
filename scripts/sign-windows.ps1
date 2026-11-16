param([Parameter(Mandatory=$true,Position=0)][string]$FilePath)
$ErrorActionPreference='Stop'
# Called by Tauri for each executable/installer. Never export the private key.
$thumbprint=$env:WINDROP_CERTIFICATE_THUMBPRINT
$publisher=$env:WINDROP_CERTIFICATE_SUBJECT
if($thumbprint -notmatch '^[A-Fa-f0-9]{40}$' -or !$publisher){throw 'Set the authorized certificate thumbprint and exact publisher subject in the protected signing environment'}
$certificate=Get-Item -LiteralPath "Cert:\CurrentUser\My\$thumbprint"
$now=Get-Date
if(!$certificate.HasPrivateKey -or $certificate.NotBefore -gt $now -or $certificate.NotAfter -le $now){throw 'Signing certificate is expired, not yet valid or has no accessible private key'}
if($certificate.Subject -cne $publisher){throw 'Certificate publisher does not match the explicitly authorized identity'}
if(!($certificate.EnhancedKeyUsageList | Where-Object {$_.ObjectId -eq '1.3.6.1.5.5.7.3.3'})){throw 'Certificate is not a code-signing certificate'}
$chain=New-Object Security.Cryptography.X509Certificates.X509Chain
try {if(!$chain.Build($certificate)){throw 'Certificate chain validation failed'}} finally {$chain.Dispose()}
$tool=$env:WINDROP_SIGNTOOL
if(!$tool){$tool=(Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' | Sort-Object FullName -Descending | Select-Object -First 1).FullName}
if(!$tool -or !(Test-Path -LiteralPath $tool)){throw 'Windows SDK SignTool is required'}
$target=(Resolve-Path -LiteralPath $FilePath).Path
& $tool sign /sha1 $thumbprint /s My /fd SHA256 /tr https://timestamp.digicert.com /td SHA256 $target
if($LASTEXITCODE -ne 0){throw 'Authenticode signing or RFC3161 timestamp failed'}
& $tool verify /pa /all /v $target
if($LASTEXITCODE -ne 0){throw 'SignTool verification failed'}
$signature=Get-AuthenticodeSignature -LiteralPath $target
if($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate -or $signature.SignerCertificate.Subject -cne $publisher){throw 'Signature, timestamp or publisher verification failed'}
Write-Output 'Authenticode signature, timestamp and authorized publisher verified.'
