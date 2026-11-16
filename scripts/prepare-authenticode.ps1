$ErrorActionPreference='Stop'
if(!$env:WINDROP_CERTIFICATE_THUMBPRINT -or !$env:WINDROP_CERTIFICATE_SUBJECT){throw 'No authorized certificate configured; unsigned test builds remain available with the base Tauri configuration'}
$script=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'sign-windows.ps1')).Path
$config=@{bundle=@{windows=@{signCommand="powershell.exe -NoProfile -NonInteractive -File `"$script`" `"%1`""}}}
$output=Join-Path $PSScriptRoot '..\artifacts\tauri.authenticode.json'
New-Item -ItemType Directory -Force (Split-Path $output) | Out-Null
[IO.File]::WriteAllText($output,($config | ConvertTo-Json -Depth 5),[Text.UTF8Encoding]::new($false))
Write-Output 'Prepared public Authenticode build configuration. Certificate availability and trust are checked by the signing hook.'
