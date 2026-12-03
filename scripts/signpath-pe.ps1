param(
    [Parameter(Mandatory=$true)][string]$Version,
    [Parameter(Mandatory=$true)][string[]]$FilePath,
    [switch]$RequireUnsigned
)
$ErrorActionPreference = 'Stop'
if ($Version -cnotmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$') {
    throw 'Expected a version from the checked-out WinDrop project'
}
foreach ($file in $FilePath) {
    $target = (Resolve-Path -LiteralPath $file).Path
    $metadata = [Diagnostics.FileVersionInfo]::GetVersionInfo($target)
    if ($metadata.ProductName -cne 'WinDrop' -or $metadata.ProductVersion -cne $Version) {
        throw "Unexpected PE product name or version in $([IO.Path]::GetFileName($target))"
    }
    if ($RequireUnsigned -and (Get-AuthenticodeSignature -LiteralPath $target).Status -ne 'NotSigned') {
        throw "Expected an unsigned input for this step: $([IO.Path]::GetFileName($target))"
    }
}
