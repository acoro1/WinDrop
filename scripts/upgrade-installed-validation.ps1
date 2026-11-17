param([string]$Installer,[switch]$Resume,[string]$PreviousBackup)
$ErrorActionPreference='Stop'
$workspace=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$candidateVersion=(Get-Content (Join-Path $workspace 'package.json') -Raw | ConvertFrom-Json).version
if(!$Installer){$Installer="artifacts/WinDrop_$($candidateVersion)_x64-setup.exe"}
$entry=Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/WinDrop
$target=[IO.Path]::GetFullPath($entry.InstallLocation.Trim('"'))
# This runner upgrades only the existing test-owned registered installation.
if(!$target.StartsWith((Join-Path $workspace 'artifacts\install-smoke-'),[StringComparison]::OrdinalIgnoreCase)){throw 'Not the known test-owned installation; use the normal upgrade wizard'}
$exe=Join-Path $target 'windrop.exe'
$installerPath=(Resolve-Path -LiteralPath (Join-Path $workspace $Installer)).Path
$baseline=@{};$personal=Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'org.windrop.desktop'
foreach($file in Get-ChildItem -LiteralPath $personal -Filter '*.json'){$baseline[$file.FullName]=(Get-FileHash -LiteralPath $file.FullName).Hash}
$backup=if($Resume){(Resolve-Path -LiteralPath (Join-Path $workspace $PreviousBackup)).Path}else{Join-Path $workspace ('artifacts\installed-rc1-backup-'+[Guid]::NewGuid().ToString('N'))}
if(!$Resume){New-Item -ItemType Directory -Path $backup | Out-Null}
$resources=@('windrop.exe','uninstall.exe','THIRD_PARTY_NOTICES.md','THIRD_PARTY_LICENSES.txt','DEPENDENCIES.json','LICENSE')
if(!$Resume){foreach($name in $resources){Copy-Item -LiteralPath (Join-Path $target $name) -Destination (Join-Path $backup $name)}}
foreach($process in Get-CimInstance Win32_Process -Filter "Name='windrop.exe'" | Where-Object ExecutablePath -eq $exe){
    $listeners=@(Get-NetTCPConnection -State Listen | Where-Object OwningProcess -eq $process.ProcessId)
    if($listeners.Count){throw 'Installed application has a listener; leave it running and finish transfers first'}
    $owned=Get-Process -Id $process.ProcessId
    if(!$owned.CloseMainWindow() -or !$owned.WaitForExit(10000)){throw 'Installed application did not close normally; no forced termination'}
}
if(!$Resume){$install=Start-Process -FilePath $installerPath -WindowStyle Hidden -ArgumentList @('/S',"/D=$target") -PassThru
if(!$install.WaitForExit(60000) -or $install.ExitCode -ne 0){throw 'Upgrade failed or timed out'}}
foreach($name in $resources){if(!(Test-Path -LiteralPath (Join-Path $target $name))){throw "Missing payload $name"}}
& node (Join-Path $workspace 'scripts\verify-installed-binary.mjs') (Join-Path $workspace 'src-tauri\target\release\windrop.exe') $exe
if($LASTEXITCODE -ne 0){throw 'Installed executable differs from the verified Release'}
$names=@('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_USER_DATA_FOLDER','WINDROP_CDP_PORT','WINDROP_SMOKE_REPORT')
$saved=@{};foreach($name in $names){$saved[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
$app=$null
function Wait-App(){ $timer=[Diagnostics.Stopwatch]::StartNew();while($timer.Elapsed.TotalSeconds -lt 45){try{if(Invoke-RestMethod http://127.0.0.1:9226/json/list -TimeoutSec 2){return}}catch{};Start-Sleep -Milliseconds 200};throw 'Installed CDP did not start' }
function Run-Node([string]$Script){& node $Script;if($LASTEXITCODE -ne 0){throw "Installed validation failed: $Script"}}
Push-Location $workspace
try{
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9226 --remote-debugging-address=127.0.0.1'
    $env:WINDROP_CDP_PORT='9226';$env:WINDROP_SMOKE_REPORT=Join-Path $workspace "artifacts\installed-smoke-$candidateVersion.json"
    [Environment]::SetEnvironmentVariable('WEBVIEW2_USER_DATA_FOLDER',$null,'Process')
    $app=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
    Wait-App;Run-Node 'scripts/release-smoke.mjs'
    [void]$app.CloseMainWindow();if(!$app.WaitForExit(10000)){throw 'Normal installed test did not close'}
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $workspace 'artifacts\rc2-installed-normal-webview'
    $app=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
    Wait-App;Run-Node 'scripts/experience-integration.mjs'
    [void]$app.CloseMainWindow();if(!$app.WaitForExit(10000)){throw 'Installed language test did not close'}
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $workspace 'artifacts\rc2-installed-isolated-webview'
    $app=Start-Process -FilePath $exe -ArgumentList '--isolated-validation' -WindowStyle Hidden -PassThru
    Wait-App;Run-Node 'scripts/connection-auto-integration.mjs'
    $version=(Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/WinDrop).DisplayVersion
    $result=@{passed=$true;fromVersion=(Get-Item -LiteralPath (Join-Path $backup 'windrop.exe')).VersionInfo.ProductVersion;version=$version;target=$target;backup=$backup;resources=$resources.Count;binaryMatchesReleaseExceptBundleMarker=$true;normalInstalledStartup=$true;installedDirectLan=$true;personalJsonFilesPreserved=$baseline.Count;installerSha256=(Get-FileHash -LiteralPath $installerPath).Hash;physicalSafari=$false;firewallChanged=$false;interactiveWizardTested=$false}
    $result | ConvertTo-Json | Set-Content "artifacts/installed-validation-$candidateVersion.json" -Encoding utf8
    $result | ConvertTo-Json
}finally{
    if($app -and !$app.HasExited){[void]$app.CloseMainWindow();if(!$app.WaitForExit(10000)){Write-Warning 'Owned installed test remains running'}}
    foreach($name in $names){[Environment]::SetEnvironmentVariable($name,$saved[$name],'Process')}
    Pop-Location
    foreach($path in $baseline.Keys){if(!(Test-Path -LiteralPath $path) -or (Get-FileHash -LiteralPath $path).Hash -ne $baseline[$path]){throw 'Personal JSON changed; inspect before proceeding'}}
}
