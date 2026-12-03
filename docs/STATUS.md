# Estado verificable de WinDrop

## 1.0.0-rc.5 — evaluación local

La instalación de referencia rc.4 fue comprobada por el propietario con
iPhone e iPad. rc.5 prepara HTTPS con certificado público, firma de Windows
y distribución. Consulta [el informe actual](FINAL-REPORT.md) para los
resultados de la compilación, instalación y pruebas pendientes.

## 1.0.0-rc.3 — 2026-11-17

La regla inicial apuntaba solo al ejecutable debug; la instalación real carecía
de permiso con entrada bloqueada por defecto. Se creó y verificó con UAC una
regla exacta para el programa instalado, Private, TCP 29876 y su subred/interfaz.
El instalador rc.3 y sus transferencias se verificaron localmente. No hay
evidencia de un cliente remoto ni de Safari físico: su aceptación sigue pendiente.

La actualización firmada A → B pasó en un producto de prueba separado. El
actualizador de producción permanece BLOQUEADO por distribución anónima y
custodia recuperable de claves pendientes. No se declara el proyecto terminado.
La eliminación/recreación elevada de permisos también necesita completar UAC.
Consultar [FINAL-REPORT.md](FINAL-REPORT.md) para pruebas y entregables actuales.

## 1.0.0-rc.2 — 2026-11-17

La entrega actual incorpora selección automática de redes físicas privadas,
consentimiento HTTP por red, renovación de invitaciones, ayuda de conexión,
permiso de firewall con consentimiento/UAC, idiomas Español/English/Automático,
Ajustes generales/avanzados y Actualizaciones con navegación propia.

Los resultados actuales y el estado de publicación se encuentran en
[FINAL-REPORT.md](FINAL-REPORT.md). La prueba física de Safari y la concesión
real del permiso de firewall siguen pendientes. No se declara resuelto el fallo
físico del móvil ni se publica una versión estable.

La evidencia histórica de 0.5.0 que sigue no sustituye las pruebas de rc.2.

## Direct integrado sobre 0.5.0

Direct es la vista predeterminada y funciona independientemente del bloqueo de
radio Native. Implementa servidor Rust HTTP/HTTPS, QR temporal de un uso,
confirmación de dispositivos/recepciones en Windows, cookies de sesión acotadas,
streaming binario sin filtros, SHA-256 por bloque y de disco, reanudación de
subidas por prefijo verificado, descargas Range, vista previa de audio,
cancelación/revocación, historial persistente y carpeta/cuota configurables.

HTTPS no presupone confianza de Safari en certificados propios: requiere
configuración explícita. La alternativa HTTP muestra y exige aceptar su falta
de cifrado. [Detalles y límites verificables](DIRECT.md).

Validación Rust ampliada: 33 pruebas correctas, incluidos sockets HTTP/TLS y disco
reales; TypeScript/Vite y Clippy correctos. La integración entre el cliente Node y
el proceso Tauri pasó: QR visible decodificado, transferencias de 2.147.483.665
bytes en cada sentido y SHA-256. Edge en viewport móvil completó descarga a
disco, subida desde su selector y verificación del archivo guardado. También se
probó la dirección LAN de este mismo PC y decodificación de un MP3 de silencio
generado para pruebas; esto no equivale a conectar otro equipo por el aire.
Las pruebas del ejecutor Native siguen
siendo simuladas; las de Direct no dependen de ese ejecutor. No se ha probado un
iPhone físico ni Windows 10 en esta máquina.

La revisión final comprueba además límites de dispositivos/operaciones, cuota,
rate limiting, reutilización exacta de la invitación consumida y cierre efectivo
del socket al detener. Direct queda detenido tras las pruebas; la aplicación
permanece abierta desde `npm run dev`, con Wi-Fi preferida y destino inicial
Descargas/WinDrop. Los archivos grandes generados para probar se han eliminado.

## Evidencia previa de Native (9–10 de noviembre de 2026)

Investigación física posterior sobre `1311ccc`: [WINDOWS-AWDL.md](WINDOWS-AWDL.md),
10-11-2026, incluye solicitud monitor real fallida y límites documentados de TX.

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
| Escritorio Tauri / TypeScript | `npm run dev` comprobado en WebView real; inicio/parada, diagnóstico, exclusión de sesiones, bloqueo de envío y exportación nativa verificados | Pruebas de accesibilidad y transferencia física |
| Native Wi-Fi | Llamadas directas `WlanOpenHandle`, `WlanEnumInterfaces`, `WlanQueryInterface`, liberación RAII | No ofrece una API universal de inyección AWDL |
| Npcap | Sesiones pasivas de 1–120 s, actualizaciones cada 250 ms, errores concretos y cancelación; apertura y lectura reales comprobadas | No se cambia a monitor ni se transmite |
| AWDL portátil | Núcleo y ejecutor `driver` de Owly conectados mediante `AwdlRuntime`; prueba de descubrimiento entre dos nodos y entrega IPv6 en memoria | Proveedor Windows con RX/TX crudo, rate/ACK, canal controlado y puerto IPv6 |
| Análisis de captura | DLT 105/127, Radiotap, FCS cuando está declarado, validación de longitudes, PSF/MIF/TLV, IPv6 y A-MSDU | Validación con capturas AWDL reales de este equipo; no reensambla fragmentos |
| Descubrimiento pasivo | Peers de tramas válidas y DNS-SD `_airdrop._tcp` dentro de IPv6/UDP AWDL; verifica checksum UDP y limita caché | RX real AWDL; anuncios BLE y descubrimiento activo; consulta TLS `/Discover` con Apple |
| Motor AirDrop | TLS 1.2/1.3, `/Discover`, `/Ask`, `/Upload`, gzip/CPIO y DVZip mediante Owly; eventos de progreso y confirmación | Interoperabilidad Apple, integración de sesiones en la UI y DVZip con Apple |
| Archivos recibidos | Staging y validación de rutas Windows; prueba de recepción y colisión sin sobrescribir | Auditoría adicional de límites, reparse points y fallos durante commit de varios archivos |
| Cancelación | Captura y transporte; pruebas de cancelación previa y mientras espera al receptor | Probar cancelación durante subida y casos de entrega ya confirmada |
| Seguridad | Everyone: cifrado y consentimiento, sin afirmar identidad Apple | Contacts Only, autenticación Apple y cualquier mecanismo nuevo de emparejamiento |
| Historial y configuración | No se fabrican transferencias ni se guardan identidades observadas en disco | Historial persistente, ajustes de recepción y flujo de solicitudes cuando exista radio |
| Instalación | Instaladores históricos de `8523fea`; no se generan nuevos en esta continuación | No representan el código actual; distribución fuera del alcance de esta ejecución |

Los nombres, clases de dispositivo y anuncios mDNS son datos no autenticados.
Una dirección link-local calculada desde una MAC **no** implica que Windows
tenga una interfaz, ruta, ámbito ni vecino configurados para alcanzarla.
El botón de envío permanece deshabilitado. No se abre ningún listener de red al
arrancar. Las pruebas de transferencia TLS usan `::1` y directorios temporales;
las pruebas del ejecutor AWDL usan colas en memoria, nunca dispositivos en la UI.

## Continuación sobre 0.5.0, sin incrementar versión

- `discovery.rs` mantiene sesiones, contexto de iPhone declarado por el usuario,
  contadores en vivo, parámetros anunciados de sincronización y un registro
  acotado a 512 entradas. Conserva las evidencias parciales si falla la radio.
- La UI distingue falta de formato 802.11, ausencia de observaciones, actividad
  AWDL sin enlace, TX no implementado, enlace no establecido y transferencia no
  iniciada. No ofrece estados positivos de enlace o transferencia sin transporte.
- Cada sesión consulta Native Wi-Fi y Npcap. La presencia del símbolo
  `pcap_sendpacket` se informa como API de biblioteca, nunca como prueba de TX.
  [Limitaciones documentadas de inyección](https://npcap.com/guide/wpcap/pcap_inject.html).
- `awdl_runtime.rs` conecta el ejecutor de Owly con los contratos `Air`/`Netif`.
  Rechaza la apertura activa antes de llamar al backend si faltan TX crudo,
  RX, control del canal o puerto IPv6. Npcap pasivo no cumple ese contrato.
- Exportación JSON mediante diálogo Guardar de Windows, sin aceptar una ruta de
  escritura arbitraria por IPC. Se comprobó la creación y lectura de un archivo
  exportado: esquema 1, modo `passive_awdl_diagnostic`, sesión detenida, DLT 1,
  12 entradas y `transportReady=false`. Artefactos locales ignorados por Git.
- Se corrigieron un 404 de favicon y desbordamiento horizontal encontrados al
  probar el WebView real. La prueba de humo final pasa sin errores de consola.

La guía de prueba está integrada en la pantalla y en [IPHONE-TEST.md](IPHONE-TEST.md).

## Hardware observado

Windows 11, compilación 22631; Intel Wireless-AC 9462; controlador 23.160.0.4.
Se omiten SSID, MAC y GUID personales del informe guardado aquí.

| Consulta | Resultado |
| --- | --- |
| WlanHelper `modes` | Solo `managed` |
| Native Wi-Fi, modo actual | `4`, Extensible Station |
| Native Wi-Fi, canal durante la prueba | `64` |
| `pcap_can_set_rfmon` | No disponible |
| Opción instalada `Dot11Support` | `1`; confirmada en registro y diagnóstico de la app, sin modificarla |
| Captura pasiva real | 108 paquetes, 92044 bytes, 5009 ms |
| Enlace devuelto | DLT 1, Ethernet |
| AWDL observado | 0 tramas de acción, 0 paquetes IPv6 AWDL, 0 peers |
| AWDL TX / enlace IP / transferencia Apple | Sin verificar |

El contador de paquetes varía con el tráfico. Esta captura no demuestra que no
haya dispositivos Apple cerca: el backend no está entregando tramas 802.11.
El usuario aclara que no había ningún Apple con AirDrop activo durante la prueba
original. No se utiliza esa ausencia para declarar compatible o incompatible la
Intel. Tampoco se ha realizado una prueba física con iPhone en esta continuación.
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
npm run dev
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
| `cargo test --locked` | 24 pruebas correctas; ningún fallo ni prueba ignorada |
| `cargo fmt -- --check` | Correcto |
| `cargo clippy --locked --all-targets -- -D warnings` | Correcto |
| `npm run web:build` | TypeScript y Vite correctos |
| `npm run dev` | Ventana WinDrop abierta y operativa; prueba del WebView y diálogo de exportación correctos |
| Instaladores en esta ejecución | No se invoca `tauri build`, NSIS ni MSI |
| `windrop-diag` / `--npcap` / captura Intel | Ejecutados sobre el hardware descrito arriba |
| Prueba visual y de sesión real | Correcta; 865 ms, DLT 1, cero tramas AWDL, iPhone no confirmado; no es una prueba física Apple |
| Instalación interactiva / interoperabilidad Apple | No ejecutadas |

Artefactos históricos de `8523fea` (no regenerados; no representan los cambios actuales):

- `src-tauri/target/release/windrop.exe`
- `src-tauri/target/release/bundle/nsis/WinDrop_0.5.0_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/WinDrop_0.5.0_x64_en-US.msi`

La CI ahora comprueba Rust, pruebas de protocolo, TypeScript y compilación debug,
sin generar instaladores. `scripts/dev-smoke.mjs` permite repetir la comprobación
del WebView con un puerto CDP temporal en localhost; `npm run dev` no lo habilita.
