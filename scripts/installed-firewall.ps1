# Preview only unless -Apply is supplied after explicit user authorization.
[CmdletBinding(SupportsShouldProcess=$true)]
param(
  [Parameter(Mandatory=$true)][string]$Executable,
  [Parameter(Mandatory=$true)][string]$Address,
  [ValidateRange(1,65535)][int]$Port=29876,
  [switch]$Remove,
  [switch]$Apply
)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Executable).Path
if ([IO.Path]::GetFileName($exe) -ne 'windrop.exe') { throw 'Select the installed windrop.exe.' }
if ($exe -match '[\\/]target[\\/](debug|release)[\\/]') { throw 'Use the installed executable, not a build output.' }
$ip=Get-NetIPAddress -AddressFamily IPv4 -IPAddress $Address -ErrorAction Stop
if (@($ip).Count -ne 1) { throw 'Select one local IPv4 interface.' }
$profile=Get-NetConnectionProfile -InterfaceIndex $ip.InterfaceIndex
if (!$Remove -and $profile.NetworkCategory -ne 'Private') { throw 'Network must already be Private. No profile will be changed.' }
$sha=[Security.Cryptography.SHA256]::Create()
try { $suffix=([BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($exe.ToLowerInvariant())))).Replace('-','').Substring(0,16) } finally { $sha.Dispose() }
$name="WinDrop.Installed.$suffix.TCP.$Port"
$octets=([Net.IPAddress]::Parse($Address)).GetAddressBytes()
$network=for($i=0;$i -lt 4;$i++){ $bits=[Math]::Min(8,[Math]::Max(0,[int]$ip.PrefixLength-8*$i));$mask=if($bits -eq 0){0}else{256-[Math]::Pow(2,8-$bits)};[int]$octets[$i] -band [int]$mask }
$subnet=($network -join '.')+'/'+$ip.PrefixLength
$existing=@(Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue)
$plan=@{Name=$name;DisplayName='WinDrop installed (Private LAN)';Description='WinDrop-owned installed application rule, explicitly authorized by the user.';Direction='Inbound';Action='Allow';Enabled='True';Profile='Private';Program=$exe;Protocol='TCP';LocalPort=$Port;LocalAddress=$Address;RemoteAddress=$subnet;InterfaceAlias=$ip.InterfaceAlias;EdgeTraversalPolicy='Block'}
$plan | ConvertTo-Json | Write-Output
if (!$Apply) { Write-Output 'PREVIEW ONLY. Firewall unchanged. -Apply requires explicit authorization and elevation.'; return }
if ($Remove) {
  foreach($rule in $existing){
    $program=($rule | Get-NetFirewallApplicationFilter).Program
    if($program -ne $exe -or $rule.Description -ne $plan.Description){throw 'Existing rule does not match WinDrop ownership; no changes made.'}
    if($PSCmdlet.ShouldProcess($name,'Remove WinDrop-owned rule')){$rule | Remove-NetFirewallRule}
  }
} else {
  if($existing.Count){Write-Output 'Rule already exists. No duplicate created; review it before changing settings.';return}
  if($PSCmdlet.ShouldProcess("$exe $Address TCP $Port from $subnet Private",'Create installed WinDrop rule')){New-NetFirewallRule @plan}
}
