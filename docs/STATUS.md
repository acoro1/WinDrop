# Estado verificable de WinDrop

Auditoría y pruebas locales: 9 de noviembre de 2026. **El objetivo de transferir
por AirDrop con dispositivos Apple sigue pendiente.** No se ha verificado ninguna
transferencia inalámbrica Windows–Apple. No se modifican firmware, controladores,
modos Wi-Fi, canales ni reglas de firewall.

## Auditoría del estado inicial

La carpeta contenía Tauri 2, Rust y TypeScript/Vite, sin repositorio Git ni
`AGENTS.md`. Se creó un commit del estado 0.4.0 antes de cambiarlo.
La UI seleccionaba archivos y mostraba diagnósticos mediante PowerShell/netsh.
Npcap enumeraba interfaces y contaba paquetes, pero **no había un analizador
AWDL**, pruebas, motor de transferencia, listeners ni descubrimiento real.
`discover_peers` y `send_files` devolvían errores explícitos. La captura anunciaba
cinco segundos, pero `pcap_next_ex` podía bloquear en una interfaz sin tráfico.
La configuración MSI tampoco declaraba el icono `.ico` existente.

## Componentes actuales

| Componente | Estado y evidencia | Pendiente |
| --- | --- | --- |
| Escritorio Tauri / TypeScript | Compila; selección y arrastre, metadatos, diagnósticos, captura y cancelación | Prueba visual interactiva completa y accesibilidad |
| Native Wi-Fi | Llamadas directas `WlanOpenHandle`, `WlanEnumInterfaces`, `WlanQueryInterface`, liberación RAII | No ofrece una API universal de inyección AWDL |
| Npcap | Enumeración y captura real en este equipo; lectura no bloqueante, errores y cancelación | No se cambia a monitor ni se transmite |
| AWDL portátil | Owly fijado por SHA: construcción y lectura de tramas, sincronización, elección, secuencias, peers e IPv6 | Conectar sus acciones TX, temporizadores y entrega IP a una radio utilizable |
| Análisis de captura | DLT 105/127, Radiotap, FCS cuando está declarado, validación de longitudes, PSF/MIF/TLV, IPv6 y A-MSDU | Validación con capturas AWDL reales de este equipo; no reensambla fragmentos |
| Descubrimiento pasivo | Peers de tramas válidas y DNS-SD `_airdrop._tcp` dentro de IPv6/UDP AWDL; verifica checksum UDP y limita caché | RX real AWDL; anuncios BLE y descubrimiento activo; consulta TLS `/Discover` con Apple |
| Motor AirDrop | TLS 1.2/1.3, `/Discover`, `/Ask`, `/Upload`, gzip/CPIO y DVZip mediante Owly; eventos de progreso y confirmación | Interoperabilidad Apple, integración de sesiones en la UI y DVZip con Apple |
| Archivos recibidos | Staging y validación de rutas Windows; prueba de recepción y colisión sin sobrescribir | Auditoría adicional de límites, reparse points y fallos durante commit de varios archivos |
| Cancelación | Captura y transporte; pruebas de cancelación previa y mientras espera al receptor | Probar cancelación durante subida y casos de entrega ya confirmada |
| Seguridad | Everyone: cifrado y consentimiento, sin afirmar identidad Apple | Contacts Only, autenticación Apple y cualquier mecanismo nuevo de emparejamiento |
| Historial y configuración | No se fabrican transferencias ni se guardan identidades observadas en disco | Historial persistente, ajustes de recepción y flujo de solicitudes cuando exista radio |
| Instalación | NSIS y MSI x64 generados correctamente; avisos de licencia incluidos | Instalación/desinstalación interactiva, firma y pruebas Windows 10 |

Los nombres, clases de dispositivo y anuncios mDNS son datos no autenticados.
Una dirección link-local calculada desde una MAC **no** implica que Windows
tenga una interfaz, ruta, ámbito ni vecino configurados para alcanzarla.
El botón de envío permanece deshabilitado. No se abre ningún listener de red al
arrancar. Las pruebas usan exclusivamente `::1` y directorios temporales.

## Hardware observado

Windows 11, compilación 22631; Intel Wireless-AC 9462; controlador 23.160.0.4.
Se omiten SSID, MAC y GUID personales del informe guardado aquí.

| Consulta | Resultado |
| --- | --- |
| WlanHelper `modes` | Solo `managed` |
| Native Wi-Fi, modo actual | `4`, Extensible Station |
| Native Wi-Fi, canal durante la prueba | `64` |
| `pcap_can_set_rfmon` | No disponible |
| Captura pasiva real | 108 paquetes, 92044 bytes, 5009 ms |
| Enlace devuelto | DLT 1, Ethernet |
| AWDL observado | 0 tramas de acción, 0 paquetes IPv6 AWDL, 0 peers |
| AWDL TX / enlace IP / transferencia Apple | Sin verificar |

El contador de paquetes varía con el tráfico. Esta captura no demuestra que no
haya dispositivos Apple cerca: el backend no está entregando tramas 802.11.
`netsh` muestra «Monitor inalámbrico admitido» en este equipo; esa línea describe
proyección inalámbrica/Miracast y no demuestra modo monitor de captura 802.11.
[Validación oficial de proyección inalámbrica](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/wireless-projection-validation-misc).

## Evaluación de interfaces y alternativas

- **Npcap:** utilizable para enumeración y captura actual. El soporte raw 802.11
  requiere instalación y controlador compatibles. Un retorno de envío de pcap
  tampoco probaría emisión por el aire. No se prueba inyección Ethernet como si
  fuera AWDL. [Guía oficial](https://npcap.com/guide/npcap-devguide.html).
- **Native Wi-Fi:** útil para estado e interfaces. Las consultas implementadas no
  proporcionan transmisión arbitraria de tramas. [WlanQueryInterface](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/nf-wlanapi-wlanqueryinterface).
- **WiFiCx:** marco KMDF para controladores, Windows 11; no resuelve desde una
  aplicación de usuario ni cubre Windows 10. [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/netcx/wifi-wdf-class-extension-wificx).
- **WDI / NDIS:** interfaces entre el sistema y controladores; no una vía de
  usuario independiente del controlador para emitir AWDL. No se desarrollan ni
  instalan componentes de kernel. [Guía WDI](https://learn.microsoft.com/en-us/windows-hardware/drivers/network/wdi-miniport-driver-design-guide).
- **Wi-Fi Direct:** su presencia en la lista de adaptadores no significa AWDL.
  No se implementa una sustitución que exija aplicaciones en Apple.
- **Otras tarjetas/controladores:** podrían exponer capacidades distintas;
  deben validarse RX, TX, temporización, canal y ACK por combinación. No se
  promete compatibilidad por fabricante ni se instala otro controlador.
- **Linux/WSL/ESP32:** fuera de los requisitos. El backend ESP32 de Wayline no
  se adopta. No se usa Wintun ni se instala un adaptador virtual.

## Licencias y revisión upstream

`omdrop-owl` redirige actualmente a Owly y `omdrop-windows` a Wayline.
Se integran únicamente `owly-awdl` y `owly-airdrop` 0.4.2, revisión
`6f2e8ea99aed0687558d78a1dd49154ab3a5fa76`, declarados MIT. Se conserva el aviso
completo en el código y el instalador. No se integra el daemon Linux ni sus
componentes heredados. OWL tiene cabeceras GPL-3.0-or-later y Wayline anuncia
GPLv3; no se copia código de ellos. Su reutilización futura requeriría revisar
las obligaciones sobre la obra combinada, los archivos concretos y dependencias.
Npcap se carga del sistema y no se redistribuye.

## Validación reproducible

Desde la raíz:

```powershell
npm ci
npm run web:build
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run build -- --ci
```

Las pruebas cubren entradas truncadas y malformadas, FCS, bitmaps Radiotap
extendidos, límite y caducidad de peers, anuncios mDNS válidos y checksum
incorrecto, construcción de acciones del nodo, captura inactiva acotada,
errores de backend, rechazo de Ethernet como AWDL, rutas Windows peligrosas,
selecciones duplicadas y transferencias TLS locales aceptadas, rechazadas,
canceladas y con colisiones de nombre. Las entradas fabricadas para estas
pruebas no se presentan nunca como dispositivos reales en la aplicación.

El motor soporta cifrado, no identidad Apple. La cancelación no deshace una
entrega que el receptor ya haya confirmado; la preparación de archivos que ya
esté ejecutándose en un hilo bloqueante puede finalizar en segundo plano.

Resultados locales sobre Windows 11 y Rust 1.99.1:

| Comprobación | Resultado |
| --- | --- |
| Lectura y escritura del workspace | Correctas; archivo temporal leído y eliminado |
| `cargo check --locked` | Correcto, primero sobre el estado original y después sobre 0.5.0 |
| `cargo test --locked` | 16 pruebas correctas; ningún fallo ni prueba ignorada |
| `cargo fmt -- --check` | Correcto |
| `cargo clippy --locked --all-targets -- -D warnings` | Correcto |
| `npm run web:build` | TypeScript y Vite correctos |
| `npm run build -- --ci` | Release nativo y ambos instaladores correctos |
| `windrop-diag` / `--npcap` / captura Intel | Ejecutados sobre el hardware descrito arriba |
| Pruebas visuales / instalación interactiva / Apple | No ejecutadas |

Artefactos generados (no se versionan los binarios):

- `src-tauri/target/release/windrop.exe`
- `src-tauri/target/release/bundle/nsis/WinDrop_0.5.0_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/WinDrop_0.5.0_x64_en-US.msi`

El primer intento MSI falló por no declarar el `.ico` que ya existía. Se añadió
la declaración y se comprobó la generación de ambos formatos. La CI Windows
ahora ejecuta comprobaciones Rust, pruebas de protocolo, build web y empaquetado.
