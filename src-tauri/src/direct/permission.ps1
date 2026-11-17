$ErrorActionPreference='Stop'
$exe='__EXE__'; $address='__ADDRESS__'; $port=__PORT__
$ip=Get-NetIPAddress -AddressFamily IPv4 -IPAddress $address -AddressState Preferred
if(@($ip).Count -ne 1 -or (Get-NetConnectionProfile -InterfaceIndex $ip.InterfaceIndex).NetworkCategory -ne 'Private'){throw 'Private network required'}
$bytes=([Net.IPAddress]::Parse($address)).GetAddressBytes()
$minimum=if($bytes[0] -eq 10){8}elseif($bytes[0] -eq 172 -and $bytes[1] -ge 16 -and $bytes[1] -le 31){12}elseif($bytes[0] -eq 192 -and $bytes[1] -eq 168){16}else{throw 'RFC1918 address required'}
if($ip.PrefixLength -lt $minimum){throw 'Subnet extends beyond the private address range'}
$listener=@(Get-NetTCPConnection -State Listen -LocalAddress $address -LocalPort $port)
if($listener.Count -ne 1 -or (Get-Process -Id $listener[0].OwningProcess).Path -ne $exe){throw 'Listener does not belong to this application'}
$octets=([Net.IPAddress]::Parse($address)).GetAddressBytes()
$network=for($i=0;$i -lt 4;$i++){ $bits=[Math]::Min(8,[Math]::Max(0,[int]$ip.PrefixLength-8*$i));$mask=if($bits -eq 0){0}else{256-[Math]::Pow(2,8-$bits)};[int]$octets[$i] -band [int]$mask }
$subnet=($network -join '.')+'/'+$ip.PrefixLength
$hash=[Security.Cryptography.SHA256]::Create()
try{$suffix=([BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($exe.ToLowerInvariant()+'|'+$address)))).Replace('-','').Substring(0,16)}finally{$hash.Dispose()}
$name="WinDrop.Consent.$suffix.TCP.$port"
# Never replace existing rules or weaken explicit blocks / organization policy.
if(Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue){throw 'Rule already exists; inspect policy instead of creating duplicates'}
New-NetFirewallRule -Name $name -DisplayName 'WinDrop (Private local network, user approved)' -Description 'Created with explicit WinDrop consent' -Direction Inbound -Action Allow -Enabled True -Profile Private -Program $exe -Protocol TCP -LocalPort $port -LocalAddress $address -RemoteAddress $subnet -InterfaceAlias $ip.InterfaceAlias -EdgeTraversalPolicy Block | Out-Null
