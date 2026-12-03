# Read-only policy regression: evaluates pure helper functions; never edits Windows rules.
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../src-tauri/src/direct/firewall.ps1'
$tokens=$null;$parseErrors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path $source),[ref]$tokens,[ref]$parseErrors)
if($parseErrors.Count){throw 'Firewall helper parse error'}
foreach($definition in $ast.FindAll({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst]},$true)){Invoke-Expression $definition.Extent.Text}
function Assert($condition,[string]$message){if(!$condition){throw $message}}
Assert (Covers @('192.168.1.0/255.255.255.0') '192.168.1.0/24') 'Netmask notation must match CIDR'
Assert (!(Covers @('192.168.56.0/24') '192.168.1.0/24')) 'Virtual LAN must not cover Wi-Fi LAN'
Assert (!(Covers @('192.168.1.5') '192.168.1.0/24')) 'One peer does not permit the whole local subnet'
Assert (Covers @('192.168.1.0-192.168.1.255') '192.168.1.0/24') 'Address range matching'
$port=29876
Assert (PortMatches @('29876')) 'Exact TCP port'
Assert (!(PortMatches @('29877'))) 'Other TCP port'
$exe='C:\Installed\windrop.exe';$group='WinDrop.Direct.Managed.v1';$description='WinDrop-owned private LAN permission; schema=1'
$owned=[pscustomobject]@{Group=$group;Description=$description;Name='WinDrop.Managed.test'}
Assert (Owned $owned $exe) 'Current owned permission'
Assert (!(Owned $owned 'C:\Development\windrop.exe')) 'Never remove another executable permission'
$foreign=[pscustomobject]@{Group='OtherApp';Description=$description;Name='WinDrop.Managed.test'}
Assert (!(Owned $foreign $exe)) 'Ownership requires group and description'
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
Assert (LocalUserApplies ('O:LSD:(A;;CC;;;'+$sid+')') $sid) 'Current user scope'
Assert (!(LocalUserApplies 'O:LSD:(A;;CC;;;S-1-5-21-0-0-0-4242)' $sid)) 'Another user rule must not be reported as blocking this application'
Assert (CallerMatches $PID (Get-Process -Id $PID).Path) 'Live caller identity'
Assert (!(CallerMatches 999999999 $exe)) 'Closed requester cannot change permissions later'
Assert (!(CallerMatches $PID $exe)) 'PID alone does not authorize another executable'

# Run the generated loader without RunAs. No policy mutation is performed.
$template=Get-Content -Raw (Join-Path $PSScriptRoot '../src-tauri/src/direct/firewall-elevate.ps1')
$exe=Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
$sample="'approved test request'`n#"+('x'*16000)
$shellData=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($exe))
$scriptData=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($sample))
$wrapper=[ScriptBlock]::Create($template.Replace('__SHELL__',$shellData).Replace('__SCRIPT__',$scriptData))
& {
    function Start-Process {
        param($FilePath,$WindowStyle,$Verb,$ArgumentList,[switch]$Wait,[switch]$PassThru)
        Assert ($Verb -eq 'RunAs' -and $Wait -and $PassThru) 'Expected explicit UAC path'
        Assert ($ArgumentList[-1].Length -lt 8000) 'Encoded loader should fit the elevation command line'
        $result=& $FilePath @ArgumentList
        $exitCode=$LASTEXITCODE
        Assert ($result -eq 'approved test request') 'Child process must execute the original request'
        [pscustomobject]@{ExitCode=$exitCode}
    }
    & $wrapper
}
Write-Output 'Read-only firewall policy, caller lifecycle and elevation loader checks passed.'
