param(
    [Parameter(Mandatory=$true)][string[]]$FilePath,
    [Parameter(Mandatory=$true)][string]$Publisher,
    [switch]$VerifyTamper
)
$ErrorActionPreference='Stop'
$tool=$env:WINDROP_SIGNTOOL
if(!$tool){
    $tool=(Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' |
        Sort-Object FullName -Descending | Select-Object -First 1).FullName
}
if(!$tool -or !(Test-Path -LiteralPath $tool)){throw 'Windows SDK SignTool is required'}

foreach($path in $FilePath){
    $target=(Resolve-Path -LiteralPath $path).Path
    & $tool verify /pa /all /tw /v $target
    if($LASTEXITCODE -ne 0){throw 'Authenticode or timestamp verification failed'}
    $signature=Get-AuthenticodeSignature -LiteralPath $target
    if($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or !$signature.TimeStamperCertificate -or
        $signature.SignerCertificate.Subject -cne $Publisher){throw 'Unexpected Authenticode publisher or timestamp'}
    if(!$VerifyTamper){continue}

    $directory=Join-Path ([IO.Path]::GetTempPath()) ('windrop-signature-'+[Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $directory | Out-Null
    $modified=Join-Path $directory ([IO.Path]::GetFileName($target))
    try {
        $bytes=[IO.File]::ReadAllBytes($target)
        $pe=[BitConverter]::ToInt32($bytes,0x3c)
        $section=$pe+24+[BitConverter]::ToUInt16($bytes,$pe+20)
        $offset=[BitConverter]::ToUInt32($bytes,$section+20)
        if($offset -lt $section -or $offset -ge $bytes.Length){throw 'Invalid PE section for integrity test'}
        $bytes[$offset]=$bytes[$offset] -bxor 1
        [IO.File]::WriteAllBytes($modified,$bytes)
        $status=(Get-AuthenticodeSignature -LiteralPath $modified).Status
        if($status -ne 'HashMismatch'){throw "Expected HashMismatch for modified PE section, got $status"}
    } finally {
        if(Test-Path -LiteralPath $modified){Remove-Item -LiteralPath $modified}
        Remove-Item -LiteralPath $directory
    }
}
