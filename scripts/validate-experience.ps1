param([string]$Executable='src-tauri/target/release/windrop.exe',[switch]$Large)
$ErrorActionPreference='Stop'
$workspace=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe=(Resolve-Path -LiteralPath (Join-Path $workspace $Executable)).Path
$session=Join-Path $workspace ('artifacts\rc2-validation-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $session | Out-Null
$personal=Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'org.windrop.desktop'
$baseline=@{}
foreach($file in Get-ChildItem -LiteralPath $personal -Filter '*.json' -ErrorAction SilentlyContinue){$baseline[$file.FullName]=(Get-FileHash -LiteralPath $file.FullName).Hash}
$names=@('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_USER_DATA_FOLDER','WINDROP_CDP_PORT','WINDROP_APP_ORIGIN','WINDROP_LAN_IP')
$saved=@{};foreach($name in $names){$saved[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
$app=$null;$browser=$null
function Run-Node([string[]]$Arguments){ & node @Arguments;if($LASTEXITCODE -ne 0){throw "Validation failed: $($Arguments -join ' ')"} }
function Wait-Cdp([int]$Port){$timer=[Diagnostics.Stopwatch]::StartNew();while($timer.Elapsed.TotalSeconds -lt 45){try{if(Invoke-RestMethod "http://127.0.0.1:$Port/json/list" -TimeoutSec 2){return}}catch{};Start-Sleep -Milliseconds 200};throw "CDP $Port unavailable"}
Push-Location $workspace
try {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9225 --remote-debugging-address=127.0.0.1'
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $session 'webview'
    $env:WINDROP_CDP_PORT='9225';$env:WINDROP_APP_ORIGIN='http://tauri.localhost/'
    $app=Start-Process -FilePath $exe -ArgumentList '--isolated-validation' -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $session 'app.stderr.log')
    Wait-Cdp 9225
    Run-Node @('scripts/release-smoke.mjs')
    Run-Node @('scripts/experience-integration.mjs')
    Run-Node @('scripts/connection-auto-integration.mjs')
    Run-Node @('scripts/ui-integration.mjs')
    $edge=Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'
    $browser=Start-Process -FilePath $edge -WindowStyle Hidden -ArgumentList @('--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--remote-debugging-port=9224','--remote-debugging-address=127.0.0.1',('--user-data-dir="'+(Join-Path $session 'edge')+'"'),'about:blank') -PassThru
    Wait-Cdp 9224
    if($Large){Run-Node @('scripts/direct-integration.mjs','--browser','--large')}else{Run-Node @('scripts/direct-integration.mjs','--browser')}
    if($browser -and !$browser.HasExited){Stop-Process -Id $browser.Id;[void]$browser.WaitForExit(5000)}
    $browser=Start-Process -FilePath $edge -WindowStyle Hidden -ArgumentList @('--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--remote-debugging-port=9224','--remote-debugging-address=127.0.0.1',('--user-data-dir="'+(Join-Path $session 'edge-batches')+'"'),'about:blank') -PassThru
    Wait-Cdp 9224
    Run-Node @('scripts/browser-batch-integration.mjs')
    Run-Node @('scripts/capture-screenshots.mjs')
    $result=@{passed=$true;executable=$exe;isolatedBackend=$true;session=$session;largeRequested=[bool]$Large;physicalSafari=$false;personalFilesPreserved=$baseline.Count}
    $result | ConvertTo-Json | Set-Content (Join-Path $session 'result.json') -Encoding utf8
    $result | ConvertTo-Json
} finally {
    if($app -and !$app.HasExited){[void]$app.CloseMainWindow();if(!$app.WaitForExit(10000)){Write-Warning 'Owned test app did not close'}}
    if($browser -and !$browser.HasExited){Stop-Process -Id $browser.Id}
    foreach($name in $names){[Environment]::SetEnvironmentVariable($name,$saved[$name],'Process')}
    Pop-Location
    foreach($path in $baseline.Keys){if(!(Test-Path -LiteralPath $path) -or (Get-FileHash -LiteralPath $path).Hash -ne $baseline[$path]){throw 'Personal preference/history hash changed; inspect before proceeding'}}
}
