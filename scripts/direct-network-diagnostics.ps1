# Read-only: never changes firewall rules, adapters or network profiles.
param(
    [Parameter(Mandatory=$true)][string]$Address,
    [ValidateRange(1,65535)][int]$Port = 29876,
    [string]$Program = (Join-Path $PSScriptRoot '../src-tauri/target/debug/windrop.exe')
)
$ErrorActionPreference = 'Stop'
$Program = [IO.Path]::GetFullPath($Program)
$inspectionErrors = @()
$apps = @{}
Get-NetFirewallApplicationFilter -PolicyStore ActiveStore -ErrorAction SilentlyContinue -ErrorVariable +inspectionErrors | ForEach-Object { $apps[$_.InstanceID] = $_ }
$ports = @{}
Get-NetFirewallPortFilter -PolicyStore ActiveStore -ErrorAction SilentlyContinue -ErrorVariable +inspectionErrors | ForEach-Object { $ports[$_.InstanceID] = $_ }
$candidates = @(Get-NetFirewallRule -PolicyStore ActiveStore -Enabled True -Direction Inbound | ForEach-Object {
    $rule = $_
    $app = $apps[$rule.InstanceID].Program
    $filter = $ports[$rule.InstanceID]
    if (($app -eq 'Any' -or $app -eq $Program) -and $filter.Protocol -in @('TCP','6','Any','256')) {
        $matches = @($filter.LocalPort | Where-Object {
            $_ -eq 'Any' -or $_ -eq "$Port" -or ($_ -match '^(\d+)-(\d+)$' -and $Port -ge [int]$Matches[1] -and $Port -le [int]$Matches[2])
        }).Count -gt 0
        if ($matches) {
            $addressFilter = $rule | Get-NetFirewallAddressFilter
            [pscustomobject]@{Name=$rule.Name;DisplayName=$rule.DisplayName;Action=[string]$rule.Action;Profile=[string]$rule.Profile;Program=$app;Package=$apps[$rule.InstanceID].Package;LocalPort=$filter.LocalPort;LocalAddress=$addressFilter.LocalAddress;RemoteAddress=$addressFilter.RemoteAddress;Service=($rule | Get-NetFirewallServiceFilter).Service}
        }
    }
})
$listeners = @(Get-NetTCPConnection -State Listen -LocalPort $Port -ErrorAction SilentlyContinue | ForEach-Object {
    [pscustomobject]@{Address=$_.LocalAddress;Port=$_.LocalPort;PID=$_.OwningProcess;Program=(Get-Process -Id $_.OwningProcess).Path}
})
[pscustomobject]@{
    At=(Get-Date -Format o)
    RequestedAddress=$Address
    RequestedPort=$Port
    Program=$Program
    Adapters=@(Get-NetAdapter | Select-Object Name,InterfaceDescription,Status,ifIndex)
    IPv4=@(Get-NetIPAddress -AddressFamily IPv4 | Select-Object InterfaceAlias,IPAddress,PrefixLength)
    IPv6=@(Get-NetIPAddress -AddressFamily IPv6 | Select-Object InterfaceAlias,IPAddress,PrefixLength)
    DNS=@(Get-DnsClientServerAddress | Select-Object InterfaceAlias,AddressFamily,ServerAddresses)
    DefaultRoutes=@(Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Select-Object InterfaceIndex,NextHop,RouteMetric)
    Profiles=@(Get-NetConnectionProfile | Select-Object InterfaceAlias,@{N='Category';E={[string]$_.NetworkCategory}})
    Listeners=$listeners
    FirewallProfiles=@(Get-NetFirewallProfile -PolicyStore ActiveStore | Select-Object Name,Enabled,DefaultInboundAction,AllowInboundRules,AllowLocalFirewallRules,NotifyOnListen,LogBlocked)
    CandidateInboundRules=$candidates
    InspectionErrors=@($inspectionErrors | ForEach-Object { $_.Exception.Message })
    Note='A same-PC HTTP success does not test incoming Wi-Fi firewall filtering or Safari. Candidate rules can also have service/interface/security restrictions; this is not a packet-drop trace.'
} | ConvertTo-Json -Depth 7
