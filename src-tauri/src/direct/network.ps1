$ErrorActionPreference='Stop'
$profiles=@{}
$identities=@{}
Get-NetConnectionProfile | ForEach-Object { $profiles[[int]$_.InterfaceIndex]=[string]$_.NetworkCategory; $identities[[int]$_.InterfaceIndex]=[string]$_.InstanceID }
$routes=@(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue)
$addresses=@(Get-NetIPAddress -AddressFamily IPv4 -AddressState Preferred)
$result=@(Get-NetAdapter | Where-Object Status -eq 'Up' | ForEach-Object {
    $adapter=$_
    foreach($ip in $addresses | Where-Object InterfaceIndex -eq $adapter.ifIndex){
        [pscustomobject]@{
            address=$ip.IPAddress; name=$adapter.Name; description=$adapter.InterfaceDescription
            physical=[bool]$adapter.HardwareInterface
            kind=if($adapter.NdisPhysicalMedium -eq 9 -or $adapter.PhysicalMediaType -match '802.11'){'wifi'}else{'ethernet'}
            private=($profiles[[int]$adapter.ifIndex] -eq 'Private')
            networkId=[string]$identities[[int]$adapter.ifIndex]
            defaultRoute=[bool]($routes | Where-Object InterfaceIndex -eq $adapter.ifIndex)
        }
    }
})
ConvertTo-Json -InputObject $result -Compress
