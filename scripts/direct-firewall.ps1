# Preview by default. Use -Apply only after the owner explicitly authorizes it.
[CmdletBinding(SupportsShouldProcess=$true)]
param(
    [Parameter(Mandatory=$true)][string]$Address,
    [ValidateRange(1,65535)][int]$Port = 29876,
    [switch]$Apply
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../src-tauri/target/debug/windrop.exe')).Path
$ip = Get-NetIPAddress -AddressFamily IPv4 -IPAddress $Address -ErrorAction Stop
if (@($ip).Count -ne 1) { throw 'Choose exactly one local IPv4 interface.' }
$profile = Get-NetConnectionProfile -InterfaceIndex $ip.InterfaceIndex
if ($profile.NetworkCategory -ne 'Private') { throw 'The selected network must already be Private. This script never changes its profile.' }
$listener = @(Get-NetTCPConnection -State Listen -LocalAddress $Address -LocalPort $Port -ErrorAction Stop)
if ($listener.Count -ne 1 -or (Get-Process -Id $listener[0].OwningProcess).Path -ne $exe) {
    throw 'Start this repository Direct server on the selected IP and port first. The listener must belong to its windrop.exe.'
}
$octets = ([Net.IPAddress]::Parse($Address)).GetAddressBytes()
$prefix = [int]$ip.PrefixLength
$network = for ($i=0; $i -lt 4; $i++) {
    $bits = [Math]::Min(8,[Math]::Max(0,$prefix - 8*$i))
    $mask = if ($bits -eq 0) { 0 } else { 256 - [Math]::Pow(2,8-$bits) }
    [int]$octets[$i] -band [int]$mask
}
$subnet = ($network -join '.') + '/' + $prefix
$name = "WinDrop.Direct.Dev.TCP.$Port"
$plan = @{Name=$name;DisplayName="WinDrop Direct development TCP $Port (Private LAN)";Description='Explicitly authorized local development access. Remove this named rule when no longer needed.';Direction='Inbound';Action='Allow';Enabled='True';Profile='Private';Program=$exe;Protocol='TCP';LocalPort=$Port;LocalAddress=$Address;RemoteAddress=$subnet;InterfaceAlias=$ip.InterfaceAlias;EdgeTraversalPolicy='Block'}
Write-Output ($plan | ConvertTo-Json)
# Equivalent rules must be reviewed before any write. Never modify an existing rule.
$existing = @(Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue)
$equivalent = @(Get-NetFirewallApplicationFilter -PolicyStore ActiveStore -ErrorAction Stop | Where-Object {
    $_.Program -eq $exe -or ($_.Program -eq 'Any' -and ($_.Package -eq 'Any' -or [string]::IsNullOrEmpty($_.Package)))
} | Get-NetFirewallRule | Where-Object { $_.Enabled -eq 'True' -and $_.Direction -eq 'Inbound' -and $_.Action -eq 'Allow' -and [string]$_.Profile -match 'Private|Any' } | ForEach-Object {
    $rule = $_
    $portFilter = $rule | Get-NetFirewallPortFilter
    $matchesPort = @($portFilter.LocalPort | Where-Object {
        $_ -eq 'Any' -or $_ -eq "$Port" -or ($_ -match '^(\d+)-(\d+)$' -and $Port -ge [int]$Matches[1] -and $Port -le [int]$Matches[2])
    }).Count -gt 0
    if ($portFilter.Protocol -in @('TCP','6','Any','256') -and $matchesPort) { $rule }
})
if ($existing.Count -or $equivalent.Count) {
    $existing + $equivalent | Select-Object Name,DisplayName,Enabled,Action,Profile | Format-Table | Out-String | Write-Output
    throw 'An existing or potentially equivalent application rule needs review. No duplicate was created.'
}
if (!$Apply) { Write-Output 'PREVIEW ONLY: firewall unchanged. -Apply requires explicit owner authorization and an elevated PowerShell.'; return }
if ($PSCmdlet.ShouldProcess("$exe TCP $Address`:$Port from $subnet on Private/$($ip.InterfaceAlias)", 'Create restricted WinDrop Direct firewall rule')) {
    New-NetFirewallRule @plan | Select-Object Name,Enabled,Direction,Action,Profile
}
