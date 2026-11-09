[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$ErrorActionPreference = 'Stop'
$helper = Join-Path $env:WINDIR 'System32\Npcap\WlanHelper.exe'
$npcapDll = Join-Path $env:WINDIR 'System32\Npcap\wpcap.dll'
$npcapPresent = (Test-Path $npcapDll) -or (Test-Path 'HKLM:\SOFTWARE\Npcap')
$npcapService = Get-Service -Name 'npcap' -ErrorAction SilentlyContinue
$npcapOptions = Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\npcap\Parameters' -ErrorAction SilentlyContinue
function Read-NpcapOption([string]$name) {
  if ($null -eq $npcapOptions -or $null -eq $npcapOptions.PSObject.Properties[$name]) { return $null }
  return [bool]($npcapOptions.$name -eq 1)
}
$adapters = @(Get-NetAdapter -Physical | Where-Object {
  $_.NdisPhysicalMedium -eq 9 -or $_.InterfaceDescription -match '(?i)wireless|wi-fi|wifi|wlan|802\.11|intel.*wi|mediatek.*wi|qualcomm.*wi'
} | ForEach-Object {
  $adapter = $_
  $modes = @()
  $errorText = $null
  if (Test-Path $helper) {
    try {
      $modeOutput = & $helper ([string]$adapter.Name) modes 2>&1 | Out-String
      if ($LASTEXITCODE -eq 0 -and $modeOutput.Trim() -ne 'Failure') {
        $modes = @($modeOutput.Trim() -split '[,\s]+' | Where-Object { $_ -match '^(managed|monitor|master|wfd_device|wfd_owner|wfd_client)$' } | Select-Object -Unique)
        if ($modes.Count -eq 0) { $errorText = 'La herramienta no devolvio modos reconocidos.' }
      } else { $errorText = ('WlanHelper: ' + $modeOutput.Trim()) }
    } catch { $errorText = $_.Exception.Message }
  } else { $errorText = 'WlanHelper no disponible.' }
  [ordered]@{
    name = [string]$adapter.Name
    description = [string]$adapter.InterfaceDescription
    status = [string]$adapter.Status
    driverVersion = [string]$adapter.DriverVersion
    interfaceGuid = [string]$adapter.InterfaceGuid
    npcapModes = @($modes)
    npcapMonitorAdvertised = [bool]($modes -contains 'monitor')
    npcapProbeError = $errorText
  }
})
$netshDriversText = (& netsh wlan show drivers 2>&1 | Out-String)
$netshDriversExit = $LASTEXITCODE
$netshInterfacesText = (& netsh wlan show interfaces 2>&1 | Out-String)
$netshInterfacesExit = $LASTEXITCODE
$report = [ordered]@{
  platform = [Environment]::OSVersion.VersionString
  adapters = $adapters
  npcapInstalled = [bool]$npcapPresent
  npcapOptions = [ordered]@{
    dot11Support = Read-NpcapOption 'Dot11Support'
    adminOnly = Read-NpcapOption 'AdminOnly'
    winPcapCompatible = Read-NpcapOption 'WinPcapCompatible'
  }
  npcapServiceStatus = if ($npcapService) { [string]$npcapService.Status } else { 'Not found' }
  wlanInterfacesSucceeded = ($netshInterfacesExit -eq 0)
  wlanInterfacesOutput = [string]$netshInterfacesText
  netshSucceeded = ($netshDriversExit -eq 0)
  netshDriversOutput = [string]$netshDriversText
  awdlTxVerified = $false
  awdlRxVerified = $false
  findings = @(
    'WlanHelper modes declara modos operativos del controlador; managed no equivale a monitor.'
    'La consulta WLAN de Windows solo enumera interfaces; no demuestra inyeccion 802.11.'
    'Monitor anunciado tampoco demuestra soporte AWDL ni transmision de tramas arbitrarias.'
    'AWDL RX, AWDL TX y transferencias reales siguen sin verificar.'
  )
}
ConvertTo-Json -InputObject $report -Compress -Depth 8
