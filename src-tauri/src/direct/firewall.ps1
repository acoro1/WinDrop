# Fixed embedded helper. Decode the request as data before inspecting policy.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new()
$request=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('__REQUEST__')) | ConvertFrom-Json
$exe=$request.executable;$address=$request.address;$port=$request.port;$action=$request.action
$callerPid=$request.callerPid
$expectedSubnet=$request.subnet;$expectedInterface=$request.interfaceAlias
$approvedNames=@($request.approvedNames)
$group='WinDrop.Direct.Managed.v1';$description='WinDrop-owned private LAN permission; schema=1'
function Bounds([string]$value){
    if($value -match '^(\d+\.\d+\.\d+\.\d+)(?:/(.+))?$'){
        $ip=[Net.IPAddress]::Parse($Matches[1]);$mask=$Matches[2];$b=$ip.GetAddressBytes()
        $n=[uint64]$b[0]*16777216+[uint64]$b[1]*65536+[uint64]$b[2]*256+$b[3]
        $bits=32
        if($mask){if($mask -match '^\d+$'){$bits=[int]$mask}else{$bytes=([Net.IPAddress]::Parse($mask)).GetAddressBytes();$bits=0;foreach($x in $bytes){$bits+=([Convert]::ToString($x,2).ToCharArray() | Where-Object {$_ -eq '1'} | Measure-Object).Count}}}
        if($bits -lt 0 -or $bits -gt 32){throw 'Invalid prefix'}
        $size=[Math]::Pow(2,32-$bits);$low=[Math]::Floor($n/$size)*$size
        return @([uint64]$low,[uint64]($low+$size-1))
    }
    return $null
}
function Covers($values,[string]$target){
    $wanted=Bounds $target;if(!$wanted){return $false}
    foreach($value in @($values)){
        if($value -in @('Any','LocalSubnet','LocalSubnet4')){return $true}
        if($value -match '^(\d+\.\d+\.\d+\.\d+)-(\d+\.\d+\.\d+\.\d+)$'){$lo=(Bounds $Matches[1])[0];$hi=(Bounds $Matches[2])[1];if($lo -le $wanted[0] -and $hi -ge $wanted[1]){return $true}}
        elseif($value -match '^\d+\.\d+\.\d+\.\d+(?:/[^/]+)?$'){$range=Bounds $value;if($range[0] -le $wanted[0] -and $range[1] -ge $wanted[1]){return $true}}
    };return $false
}
function PortMatches($values){foreach($value in @($values)){if($value -eq 'Any' -or $value -eq [string]$port){return $true};if($value -match '^(\d+)-(\d+)$' -and $port -ge [int]$Matches[1] -and $port -le [int]$Matches[2]){return $true}};return $false}
function CallerMatches([int]$candidatePid,[string]$expectedExecutable){$caller=Get-Process -Id $candidatePid -ErrorAction SilentlyContinue;return $null -ne $caller -and $caller.Path -eq $expectedExecutable}
function LocalUserApplies([string]$sddl,[string]$ownerSid){
    if(!$sddl -or $sddl -eq 'Any'){return $true}
    $identity=[Security.Principal.WindowsIdentity]::GetCurrent()
    $sids=@('S-1-1-0','S-1-5-11',$ownerSid)
    if($identity.User.Value -eq $ownerSid){$sids+=@($identity.Groups | ForEach-Object Value)}
    $descriptor=[Security.AccessControl.RawSecurityDescriptor]::new($sddl)
    foreach($ace in $descriptor.DiscretionaryAcl){if($ace.AceQualifier -eq [Security.AccessControl.AceQualifier]::AccessAllowed -and $ace.SecurityIdentifier.Value -in $sids){return $true}}
    if($identity.User.Value -eq $ownerSid){return $false}
    return $null # Different administrator credentials: do not infer unknown group membership.
}
function Owned($rule,$program){
    if($program -ne $exe){return $false}
    return ($rule.Group -eq $group -and $rule.Description -eq $description -and $rule.Name -like 'WinDrop.Managed.*') -or ($rule.Name -like 'WinDrop.Consent.*' -and $rule.Description -eq 'Created with explicit WinDrop consent') -or ($rule.Name -like 'WinDrop.Installed.*' -and $rule.Description -eq 'WinDrop-owned installed application rule, explicitly authorized by the user.')
}
function Inspect {
    $scope=[ordered]@{executable=$exe;address=$address;port=$port;interfaceAlias='';profile='Unavailable';subnet='';edgeTraversal='Block'}
    if($address){$ip=@(Get-NetIPAddress -AddressFamily IPv4 -IPAddress $address -AddressState Preferred -ErrorAction SilentlyContinue);if($ip.Count -eq 1){
        $scope.interfaceAlias=$ip[0].InterfaceAlias
        $connection=Get-NetConnectionProfile -InterfaceIndex $ip[0].InterfaceIndex -ErrorAction SilentlyContinue
        $scope.profile=if($connection){[string]$connection.NetworkCategory}else{'Unavailable'}
        $range=Bounds ($address+'/'+$ip[0].PrefixLength);$n=$range[0]
        $scope.subnet=([string]([Math]::Floor($n/16777216)%256)+'.'+[string]([Math]::Floor($n/65536)%256)+'.'+[string]([Math]::Floor($n/256)%256)+'.'+[string]($n%256))+'/'+$ip[0].PrefixLength
    }}
    $apps=@{};Get-NetFirewallApplicationFilter -PolicyStore ActiveStore | ForEach-Object {$apps[$_.InstanceID]=$_}
    $ownerSid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    if($address){$listener=@(Get-NetTCPConnection -State Listen -LocalAddress $address -LocalPort $port -ErrorAction SilentlyContinue);if($listener.Count -eq 1 -and (Get-Process -Id $listener[0].OwningProcess).Path -eq $exe){$process=Get-CimInstance Win32_Process -Filter ('ProcessId='+$listener[0].OwningProcess);$ownerSid=(Invoke-CimMethod -InputObject $process -MethodName GetOwnerSid).Sid}}
    $rules=@(Get-NetFirewallRule -PolicyStore ActiveStore -Direction Inbound)
    $owned=@();$allow=@();$blocks=@();$candidates=@();$otherPaths=@();$uncertain=$false
    foreach($r in $rules){
        $app=$apps[$r.InstanceID];$program=$app.Program
        if($program -ne $exe -and $program -ne 'Any'){if($program -match '[\\/]windrop\.exe$' -and [string]$r.Enabled -eq 'True'){$otherPaths+=$program};continue}
        if($program -eq 'Any' -and $app.Package -and $app.Package -ne 'Any'){continue}
        $p=$r | Get-NetFirewallPortFilter;$a=$r | Get-NetFirewallAddressFilter;$i=$r | Get-NetFirewallInterfaceFilter;$type=$r | Get-NetFirewallInterfaceTypeFilter;$service=$r | Get-NetFirewallServiceFilter;$security=$r | Get-NetFirewallSecurityFilter
        $record=[ordered]@{name=$r.Name;program=$program;action=[string]$r.Action;enabled=[string]$r.Enabled;profile=[string]$r.Profile;protocol=[string]$p.Protocol;ports=@($p.LocalPort);local=@($a.LocalAddress);remote=@($a.RemoteAddress);interfaces=@($i.InterfaceAlias);edgeTraversal=[string]$r.EdgeTraversalPolicy}
        $isOwned=Owned $r $program;if($isOwned){$owned+=[pscustomobject]$record}
        if([string]$r.Enabled -ne 'True' -or ([string]$r.Profile -notmatch 'Private|Any') -or $p.Protocol -notin @('TCP','6','Any','256') -or !(PortMatches $p.LocalPort)){continue}
        $candidates+=[pscustomobject]$record
        if(!$address -or !$scope.subnet -or !(Covers $a.LocalAddress $address) -or !(Covers $a.RemoteAddress $scope.subnet)){continue}
        if(!(@($i.InterfaceAlias) -contains 'Any') -and !(@($i.InterfaceAlias) -contains $scope.interfaceAlias)){continue}
        $adapter=if($scope.interfaceAlias){Get-NetAdapter | Where-Object Name -eq $scope.interfaceAlias}else{$null}
        $kind=if($adapter.NdisPhysicalMedium -eq 9 -or $adapter.PhysicalMediaType -match '802.11'){'Wireless'}else{'Lan'}
        if([string]$type.InterfaceType -notin @('Any',$kind)){continue}
        if($service.Service -ne 'Any' -or [string]$security.Authentication -ne 'NotRequired'){continue}
        $applies=LocalUserApplies $security.LocalUser $ownerSid
        if($null -eq $applies){$uncertain=$true;continue};if(!$applies){continue}
        if($security.RemoteUser -ne 'Any' -or $security.RemoteMachine -ne 'Any'){$uncertain=$true;continue}
        if([string]$r.Action -eq 'Block'){$blocks+=$r.Name}else{$allow+=$r.Name}
    }
    $policy=Get-NetFirewallProfile -PolicyStore ActiveStore -Name Private
    $status=if(!$address){'stopped'}elseif($scope.profile -eq 'Public'){'public'}elseif($scope.profile -ne 'Private' -or $uncertain){'unknown'}elseif(!$policy.Enabled){'firewallOff'}elseif([string]$policy.AllowInboundRules -eq 'False' -or [string]$policy.AllowLocalFirewallRules -eq 'False'){'policyBlocked'}elseif($blocks.Count){'blocked'}elseif($allow.Count){'allowed'}elseif([string]$policy.DefaultInboundAction -eq 'Allow'){'defaultAllow'}else{'permissionRequired'}
    [pscustomobject]@{scope=[pscustomobject]$scope;status=$status;ownedRules=@($owned);allowRules=@($allow);blockingRules=@($blocks);candidateRules=@($candidates);otherExecutablePaths=@($otherPaths | Sort-Object -Unique);defaultInbound=[string]$policy.DefaultInboundAction;localRulesAllowed=[string]$policy.AllowLocalFirewallRules;planId=''}
}
$before=Inspect
if($action -eq 'inspect'){$before | ConvertTo-Json -Depth 8 -Compress;exit}
if($action -notin @('apply','remove')){throw 'Unsupported action'}
if(!(CallerMatches ([int]$callerPid) $exe)){throw 'Requesting application exited; no delayed permission changes'}
$ownedNames=@($before.ownedRules | ForEach-Object name)
foreach($name in $approvedNames){if($name -notin $ownedNames){throw 'Owned permission changed; inspect again'}}
if($action -eq 'remove'){
    foreach($name in $approvedNames){Remove-NetFirewallRule -Name $name -ErrorAction Stop}
    foreach($name in $approvedNames){if(Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue){throw 'Removal not verified'}}
    exit
}
if($before.scope.profile -ne 'Private' -or $before.scope.subnet -ne $expectedSubnet -or $before.scope.interfaceAlias -ne $expectedInterface){throw 'Network scope changed; inspect and authorize again'}
if($before.status -in @('allowed','defaultAllow')){exit}
$b=([Net.IPAddress]::Parse($address)).GetAddressBytes();$bits=[int]($expectedSubnet.Split('/')[1]);$min=if($b[0] -eq 10){8}elseif($b[0] -eq 172 -and $b[1] -ge 16 -and $b[1] -le 31){12}elseif($b[0] -eq 192 -and $b[1] -eq 168){16}else{throw 'RFC1918 required'}
if($bits -lt $min){throw 'Subnet exceeds private range'}
if($before.status -in @('blocked','policyBlocked','firewallOff')){throw 'Review existing firewall policy; no automatic changes'}
$listener=@(Get-NetTCPConnection -State Listen -LocalAddress $address -LocalPort $port)
if($listener.Count -ne 1 -or (Get-Process -Id $listener[0].OwningProcess).Path -ne $exe){throw 'Installed application is not listening on the reviewed address and port'}
$hash=[Security.Cryptography.SHA256]::Create();try{$key=$exe.ToLowerInvariant()+'|'+$address+'|'+$port+'|'+$expectedSubnet+'|'+$expectedInterface;$suffix=([BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($key)))).Replace('-','').Substring(0,16)}finally{$hash.Dispose()}
$name='WinDrop.Managed.'+$suffix
$existing=Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue
$filters=@{Direction='Inbound';Action='Allow';Enabled='True';Profile='Private';Program=$exe;Protocol='TCP';LocalPort=$port;LocalAddress=$address;RemoteAddress=$expectedSubnet;InterfaceAlias=$expectedInterface;EdgeTraversalPolicy='Block'}
if($existing){
    if($name -notin $approvedNames -or !(Owned $existing ($existing | Get-NetFirewallApplicationFilter).Program)){throw 'Unreviewed rule collision'}
    Set-NetFirewallRule -InputObject $existing @filters | Out-Null
}else{
    $created=New-NetFirewallRule -Name $name -DisplayName 'WinDrop Direct (Private LAN)' -Group $group -Description $description @filters
}
try{
    $after=Inspect
    if($after.status -ne 'allowed' -or $name -notin $after.allowRules){throw 'Permission did not become effective'}
}catch{
    if($created){Remove-NetFirewallRule -InputObject $created -ErrorAction Stop}
    throw
}
