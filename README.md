# WinDrop

**WinDrop** transfiere archivos originales por la red local desde Windows 10/11.
**Direct**, el modo principal, conecta navegadores mediante QR sin aplicaciones,
nube ni AWDL. **Native** conserva la investigación del AirDrop original como modo
experimental. No está afiliado a Apple Inc.

## Estado actual

**Versión 0.5.0: Direct integrado; Native todavía no es un cliente AirDrop operativo.**

Direct incluye emparejamiento temporal y aprobación en Windows, archivos en ambas
direcciones, SHA-256, streaming, reanudación de subidas verificadas, cancelación,
historial y vista previa de audio. No convierte ni filtra archivos por extensión.
HTTPS requiere un certificado de confianza configurado explícitamente. La
alternativa HTTP local funciona sin instalar certificados y requiere confirmar
que se acepta un canal sin cifrado en una red de confianza. Consulta
[uso, seguridad y límites de Direct](docs/DIRECT.md).

La compatibilidad web se ha diseñado para navegadores modernos; una prueba con
Edge no demuestra validación física de Safari/iPhone. El procedimiento posterior
está en [IPHONE-TEST.md](docs/IPHONE-TEST.md).

El resto de esta sección describe el transporte **Native** conservado:

Incluye captura pasiva Npcap con cancelación y lecturas no bloqueantes, análisis
802.11/Radiotap/AWDL, peers observados y anuncios mDNS `_airdrop._tcp`, consultas
directas a Native Wi-Fi y selección de archivos mediante diálogo o arrastre.
Integra los núcleos MIT `owly-awdl` y `owly-airdrop` en una revisión fija.

El motor Rust hace `/Discover`, `/Ask` y `/Upload` mediante TLS sobre IPv6,
con aceptación o rechazo, progreso, cancelación y extracción en staging.
Se prueba con sockets TLS y archivos reales **en el mismo PC**. La interfaz no
activa ese transporte con dispositivos Apple porque falta una radio AWDL
bidireccional y su enlace IPv6. No inventa dispositivos ni transferencias.

El equipo Intel Wireless-AC 9462 / 23.160.0.4 probado expone `managed`,
Npcap declara monitor no disponible y entrega Ethernet, no tramas 802.11.
Véase [estado y evidencia](docs/STATUS.md), incluida la matriz de pendientes.

La continuación de 0.5.0 añade el ejecutor portátil de Owly, sesiones de
descubrimiento pasivo de hasta 120 segundos, estados de RX/TX/sincronización/enlace
separados y exportación JSON. **Prueba con iPhone** incluye el procedimiento en
la propia interfaz; también está en [docs/IPHONE-TEST.md](docs/IPHONE-TEST.md).
Sin iPhone preparado, cero tramas no permite concluir incompatibilidad.

## Ejecutar en Windows

Requisitos: Node.js 22, Rust estable, Visual Studio C++ Build Tools con Windows SDK y WebView2. Owly requiere Rust 1.88 o posterior; esta sesión utiliza Rust 1.99.1. Npcap es opcional, debe instalarse por separado para capturar y no se redistribuye con WinDrop.

```powershell
npm ci
npm run dev
```

Para validar sin generar instaladores, desde el terminal de VS Code:

```powershell
npm run web:build
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run dev
```

Mantén una sola sesión de desarrollo en el puerto 1420. No se instala WinDrop
para ejecutar `npm run dev`. La CI también valida el ejecutable debug sin empaquetar.

Solo para una distribución solicitada explícitamente: `npm run build -- --ci`.
Sus artefactos se generan en `src-tauri/target/release/bundle/nsis/` y
`src-tauri/target/release/bundle/msi/`. Son compilaciones de investigación sin
firma, no una prueba de compatibilidad AirDrop. No instalan controladores.

Diagnóstico sin abrir la interfaz:

```powershell
cargo run --locked --manifest-path src-tauri/Cargo.toml --bin windrop-diag
cargo run --locked --manifest-path src-tauri/Cargo.toml --bin windrop-diag -- --npcap
```

Para capturar, usa `-- --capture '<nombre exacto enumerado por Npcap>'`.
La captura no cambia el modo ni el canal del adaptador. Los informes pueden
contener SSID, MAC y GUID: revisarlos antes de compartirlos.

## Estructura

- `src/`: interfaz y flujo de selección de archivos.
- `src-tauri/src/awdl.rs`: integración del núcleo portátil, validación Radiotap/FCS, peers y mDNS pasivo.
- `src-tauri/src/awdl_runtime.rs`: ejecutor de Owly y contrato de radio/puerto IPv6.
- `src-tauri/src/discovery.rs`: sesiones, evidencias y registro técnico acotado.
- `src-tauri/src/radio.rs`, `npcap.rs`, `wlan.rs`: abstracción de captura y backend Windows.
- `src-tauri/src/airdrop.rs`: transporte, validación de archivos y pruebas TLS sobre IPv6 local.
- `docs/ARCHITECTURE.md`: arquitectura y límites de integración.
- `docs/ROADMAP.md`: tareas de implementación dentro de la aplicación completa.

## Dependencias y referencias

- [Owly](https://github.com/t4t5/owly), antes `omdrop-owl`: núcleos Rust MIT integrados, sin backend Linux.
- [OWL](https://github.com/seemoo-lab/owl): referencia GPLv3, sin copiar su código.
- [Wayline](https://github.com/ZyphrZero/Wayline), antes `omdrop-windows`: referencia con puente ESP32, sin copiar su código.

Véase [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). El código propio se distribuye bajo [MIT](LICENSE).

## Marcas

WinDrop es independiente. Apple y AirDrop son marcas de Apple Inc. No se implica patrocinio ni afiliación.


## Historial anterior a 0.5.0

Las notas siguientes describen versiones antiguas y sus limitaciones de entonces.

### Actualización 0.2.0 — diagnóstico inalámbrico integrado

En la pantalla de WinDrop, pulsa **Examinar radio** para obtener la lista de adaptadores físicos, información del controlador Wi-Fi, presencia de Npcap y salida de `netsh wlan show drivers`. El botón **Copiar informe JSON** permite guardar los resultados. No se envían datos fuera del equipo.

**Nota:** comprobar Npcap y consultar las capacidades publicadas por Windows no verifica inyección 802.11 ni conectividad AWDL. El envío/recepción AirDrop permanece deshabilitado hasta disponer de un backend demostrado.

Para actualizar desde 0.1.0, cierra `npm run dev`, haz una copia de tu proyecto, sustituye los archivos del ZIP y ejecuta `npm install` y `npm run dev`. Los iconos Windows necesarios para la compilación se incluyen en esta versión.

### 0.3.0 — Inspección de interfaces WLAN

El diagnóstico integrado consulta `netsh wlan show interfaces` (información de WLAN
expuesta por Windows) y `WlanHelper.exe <adaptador> modes` para cada adaptador
físico detectado. No cambia la configuración del adaptador, no requiere privilegios
para modificar el modo Wi-Fi y no captura ni inyecta tráfico 802.11.

- `managed` significa modo estación; no permite deducir compatibilidad AWDL.
- La presencia de `monitor` tampoco demostraría capacidad de inyección AWDL.
- La consulta basada en `netsh` es un primer punto de integración con las
  interfaces WLAN de Windows; **no** es un controlador WiFiCx ni un backend AWDL.
- Las transferencias siguen bloqueadas hasta implementar y validar AWDL.

Esta versión está preparada para compilarse en Windows, pero no se ha
compilado ni ejecutado en hardware Windows desde este entorno.

### 0.4.0 — Integración real de Npcap

- Enumeración directa con `pcap_findalldevs`; consulta de `pcap_can_set_rfmon` por interfaz.
- Captura **pasiva** durante hasta 5 segundos mediante `pcap_create`, `pcap_activate`, `pcap_datalink` y `pcap_next_ex`.
- Cuenta solamente paquetes y bytes; no guarda ni exporta contenidos capturados ni cambia el modo de la tarjeta.
- Detecta el tipo de enlace (Ethernet, IEEE 802.11 y Radiotap). No se etiqueta como AWDL ningún paquete recibido.
- DLL cargada de la ubicación fija del sistema (`System32\Npcap\wpcap.dll`).
- Captura Wi-Fi cruda e inyección AWDL siguen sin implementar o sin soporte de hardware verificado. No hay transferencias AirDrop.

**Limitación de verificación:** código preparado para compilar en Windows 10/11; no se ha podido compilar el backend Rust de Windows ni probarlo con un adaptador físico en este entorno.

### Actualizar

1. Guarda una copia de tu carpeta WinDrop y detén Tauri con Ctrl+C.
2. Extrae este ZIP en una carpeta nueva.
3. En PowerShell, desde la carpeta extraída: `npm install`, `npm run dev`.
4. En Diagnóstico pulsa **Consultar Npcap**, elige la interfaz física y pulsa **Capturar 5 segundos**.

Esta herramienta no pretende eludir restricciones del firmware ni instalar controladores modificados.
