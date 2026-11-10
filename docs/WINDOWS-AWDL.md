# Transporte físico AWDL en Windows

Continuación de `1311ccc`, 10-11-2026. **No existe transporte AWDL operativo con
el controlador actual.** No se instalaron controladores ni se modificó firmware.

| Mecanismo | RX / TX reales | Canal, sincronización e IPv6 |
| --- | --- | --- |
| Native Wi-Fi | `WlanSetInterface` permite solicitar monitor si el driver lo implementa; no entrega paquetes ni ofrece inyección arbitraria | Consulta de canal no equivale a control de canal. No crea enlace AWDL |
| Native 802.11 / NDIS heredado | RAW_DATA/RAW_MGMT permiten RX mediante miniport/filtro. **Network Monitor prohíbe TX incluso por MiniportSendNetBufferLists** | OIDs de canal/frecuencia documentados para monitor; ese modo no es bidireccional |
| WDI | Interfaz SO-controlador. Las tareas P2P emiten acciones **Wi-Fi Direct**, no acciones AWDL ni datos AWDL | El mapeo de los OIDs heredados de canal/frecuencia permite consulta pero no set. No ofrece temporización AWDL a una aplicación |
| WiFiCx | Marco KMDF/NetAdapterCx para implementar drivers Wi-Fi, no API de usuario de MPDU arbitrarios | Windows 11; exige implementación del proveedor. No aporta enlace AWDL al driver existente |
| Npcap instalado | RX monitor condicional; managed entrega Ethernet. Raw Wi-Fi TX sigue pendiente en el proyecto | WlanHelper usa OIDs para canales; no incluye sincronización ni puerto IPv6 AWDL |
| WlanIhvControl | Canal de control específico del proveedor, sin contrato universal de RX/TX | IntelIHVRouter10.dll presente no prueba soporte AWDL. No se encontró contrato público Intel para inyección AWDL; no se inventan comandos privados |
| Intel Wireless-AC 9462 / 23.160.0.4 | Solo managed anunciado localmente. Intel no declara soporte de monitor/inyección en Windows | Sin canal monitor ni transporte AWDL demostrados |
| CommView for WiFi | RX y generador TX con **driver especial**. Interfaz TCP mirror RX/TX documentada; puede descartar envíos silenciosamente | Canal seleccionable; sin garantía de latencia/ACK AWDL. Candidato, no instalado, integrado ni validado |
| AirPcap TX/NX | Hardware/API históricos para captura y reinyección, ausentes en este equipo | Fin de disponibilidad en 2017; soporte oficial listado hasta Windows 8.1. No es una ruta validada en Windows 11 |

Fuentes primarias:

- [WlanSetInterface y modos admitidos](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/nf-wlanapi-wlansetinterface), [WlanIhvControl](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/nf-wlanapi-wlanihvcontrol).
- [Network Monitor: prohibición de TX](https://learn.microsoft.com/en-us/previous-versions/windows/hardware/wireless/network-monitor-operation-mode), [indicaciones RAW](https://learn.microsoft.com/en-us/previous-versions/windows/hardware/wireless/indicating-raw-802-11-packets), [OID de canal](https://learn.microsoft.com/en-us/previous-versions/windows/hardware/wireless/oid-dot11-current-channel).
- [Mapeo Native WLAN/WDI](https://learn.microsoft.com/en-us/windows-hardware/drivers/network/wdi-oid-to-wdi-message-mapping), [acciones P2P](https://learn.microsoft.com/en-us/windows-hardware/drivers/network/oid-wdi-task-p2p-send-request-action-frame), [WiFiCx](https://learn.microsoft.com/en-us/windows-hardware/drivers/netcx/wifi-wdf-class-extension-wificx).
- [Npcap raw RX](https://npcap.com/guide/npcap-devguide.html), [raw Wi-Fi TX pendiente, issue 85](https://github.com/nmap/npcap/issues/85), [WlanHelper y sus OIDs](https://github.com/nmap/npcap/blob/master/packetWin7/WlanHelper/WlanHelper/Tool.cpp).
- [Intel: monitor e inyección](https://www.intel.com/content/www/us/en/support/articles/000058933/wireless/intel-wireless-ac-products.html).
- [CommView: driver y generador](https://www.tamos.com/htmlhelp/commwifi/using_the_program.htm), [interfaz RX/TX y descarte silencioso](https://www.tamos.com/htmlhelp/commwifi/mobile/advanced_topics.htm).
- [CommView: restricciones por modelo](https://www.tamos.com/products/commwifi/technotes), [inyección documentada con adaptadores compatibles](https://www.tamos.com/products/commwifi/wireless-ap-simulation). Sus notas excluyen inyección en AX200/AX201 y BE200/BE202: compatibilidad de captura no implica TX. Publica cambios de canal de 20–80 ms por adaptador; no es garantía de ventanas AWDL.
- [AirPcap: soporte y fin de disponibilidad](https://support.riverbed.com/content/support/software/legacy/airpcap.html).

## Código y evidencia local

Se reutiliza `npcap.rs`: `--capture-monitor` solicita `pcap_set_rfmon(handle, 1)`
antes de `pcap_activate`, conserva errores, exige DLT 105/127 y cierra el handle
con RAII. No hace fallback a Ethernet. Puede interrumpir la asociación si se
acepta; libpcap gestiona el modo durante la vida del handle. No selecciona canal
ni transmite. La aplicación conserva su captura pasiva existente.

Pruebas físicas de esta continuación, Windows 11 22631 / Intel 9462 / 23.160.0.4:

| Prueba | Resultado |
| --- | --- |
| WlanHelper modes / Native Wi-Fi | managed solamente / modo 4, canal 64, conectado |
| pcap_can_set_rfmon | No disponible |
| Solicitud real pcap_set_rfmon(1) | Acepta la opción de configuración; **pcap_activate falla con -1, Generic error**. El error no especifica la causa interna del miniport |
| Captura existente después del intento | DLT 1, 302 paquetes, 287479 bytes, 5001 ms; 0 acciones y 0 IPv6 AWDL |
| TX / sincronización / IPv6 físicos | No disponibles ni verificados. No se envían tramas Ethernet como si fueran AWDL |

No hubo prueba con iPhone. Cero observaciones en DLT 1 no prueba ausencia de Apple.
La prueba automatizada nueva rechaza Ethernet y enlaces desconocidos como RX
monitor y verifica que RX 802.11 no concede TX, canal ni puerto IPv6. Las pruebas
existentes del ejecutor usan colas en memoria: no demuestran emisión física.

Validación final: `cargo build --locked --bins`, `cargo test --locked` (25/25),
`cargo clippy --locked --all-targets -- -D warnings`, `cargo fmt -- --check`,
`npm run check` y `git diff --check` correctos. `npm run dev` en ejecución sin
instalar WinDrop; `node scripts/dev-smoke.mjs` pasa en WebView real, sin errores
de consola, DLT 1 y `transportReady=false`.

Reproducción tras `cargo build --locked --bins` desde `src-tauri`:

```powershell
.\src-tauri\target\debug\windrop-diag.exe --npcap
# Usar el nombre NPF enumerado para el adaptador físico:
.\src-tauri\target\debug\windrop-diag.exe --capture-monitor '<nombre NPF>'
.\src-tauri\target\debug\windrop-diag.exe --capture '<nombre NPF>'
```

## Primera prueba con iPhone

El prerrequisito pendiente es un backend/driver Windows que reciba y emita
acciones **y datos** AWDL sin asociación a un AP, preserve MAC/cabeceras, cumpla
rate/ACK de `Air` y permita un canal fijo verificable. La sincronización ya la
implementa Owly; necesita recibir y emitir esas tramas a tiempo. Una segunda
radio independiente debe confirmar TX en el aire: un retorno positivo o eco
local no bastan. CommView merece una prueba separada solo con autorización para
su driver, licencia y hardware compatible; no garantiza por sí mismo AWDL.

Después: iPhone cercano, desbloqueado, Wi-Fi y Bluetooth activos, AirDrop para
todos durante 10 minutos y pantalla Compartir/AirDrop abierta. En un canal AWDL
permitido y soportado: observar acciones Apple, confirmar TX Windows externamente,
descubrimiento/sincronización mutuos y finalmente IPv6 bidireccional. Para `Netif`
hace falta pila IPv6 de usuario o interfaz virtual autorizada con ámbito,
rutas/vecinos y conexión real al motor; sockets de la Wi-Fi normal no sirven.
Solo después procede AirDrop. Tener un iPhone no elimina el bloqueo del driver.
Referencia de preparación: [guía de AirDrop de Apple](https://support.apple.com/es-us/guide/iphone/iphcd8b9f0af/ios).
