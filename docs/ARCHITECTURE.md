# Arquitectura de WinDrop 0.5.0

```
Interfaz (Tauri/TypeScript)
    ↓ IPC
Comandos Rust / discovery.rs / estado de captura / workers bloqueantes
    ├── wlan.rs → Native Wi-Fi API (consultas directas)
    ├── radio_probe.ps1 → diagnóstico complementario de Windows
    └── npcap.rs → RadioCapture → radio.rs
          ↓                          ↓
      Npcap instalado         awdl.rs / Observer
          ↓                   ├── Radiotap, FCS y 802.11
      Radio existente         ├── owly-awdl: frame/TLV/IPv6
                              └── owly-airdrop: mDNS pasivo
                                     ↓
                              Observaciones → UI (caducidad 30 s)

airdrop.rs / AirDropEngine
    └── owly-airdrop: TLS + HTTP + plist + gzip/CPIO/DVZip + staging
          ↓
      Sockets IPv6 con ámbito (solo loopback probado)

awdl_runtime.rs / owly-awdl::driver / Node
    └── construcción, sincronización, elección y secuencias sin I/O
          ↓
      Air + Netif: contrato validado antes de abrir el backend
          ↓
      Falta proveedor Windows con TX, canal controlado y puerto IPv6 real
```

## Punto crítico

El núcleo y el ejecutor portátil están compilados e integrados. La captura consume tramas reales,
pero la Intel probada entrega Ethernet en modo estación: no hay TX AWDL ni
interfaz IP AWDL operativa. La UI no llama al transporte de AirDrop y el comando
`send_files` devuelve un bloqueo explícito. No se instalan interfaces virtuales.

Detectar una tarjeta, monitor anunciado o paquetes no prueba inyección ni
control de canal/ACK. No se marca compatibilidad a partir de esos indicios.
Los detalles de hardware y las fuentes están en [STATUS.md](STATUS.md).

## Ciclo de captura

Un solo trabajo de captura o descubrimiento por aplicación. Una concesión RAII conserva el
estado ocupado hasta publicar el resultado o devolver el error. Cancelación
mediante indicador atómico; `pcap_setnonblock` evita esperar indefinidamente
en `pcap_next_ex`. La captura breve mantiene cinco segundos / 10 000 paquetes;
el descubrimiento permite 1–120 segundos, hasta 100 000 paquetes en sesiones
largas. Límite de 65 535 bytes por paquete. La apertura/activación depende del driver.
Los errores de lectura no se convierten en capturas vacías correctas.

El observador limita los peers a 128 y usa la caché acotada del navegador mDNS
de Owly. Solo conserva metadatos en memoria. No transmite las consultas mDNS
que el núcleo propone. Las identidades observadas y los anuncios son no
autenticados; tampoco prueban que `/Discover` responda. Durante el descubrimiento
se publican resúmenes cada 250 ms; el registro conserva hasta 512 eventos y 16
errores de análisis distintos. Los contadores y errores parciales se publican
también si se interrumpe la lectura. El resultado detenido queda como evidencia
de esa sesión, no como una lista permanentemente actualizada de dispositivos.

## Ejecutor portátil y bloqueo de transporte

`AwdlRuntime` arranca el ejecutor de Owly con las implementaciones de radio `Air`
y puerto IP `Netif` suministradas por un backend. Verifica RX/TX 802.11,
rate/ACK, coincidencia de canal fijo y disponibilidad del puerto IP antes de
llamar a la fábrica. El backend Npcap pasivo declara que faltan TX y puerto IP;
ni el formato Radiotap ni `pcap_sendpacket` levantan ese bloqueo.

La prueba de dos nodos verifica paso de tramas, descubrimiento de peers y entrega
IPv6 mediante colas de prueba. No usa radio ni configura rutas de Windows.
La UI consume exclusivamente la sesión Npcap real; no consume esas colas.
`send_files` consulta el bloqueo del transporte y no crea transferencias falsas.

## Seguridad

Los scripts PowerShell son fijos y no interpolan entrada del usuario. La DLL
Npcap y sus dependencias se buscan en directorios de sistema explícitos. La UI
tiene CSP y representa los metadatos con `textContent`.

La recepción exige confirmación por solicitud. El transporte usa TLS 1.2/1.3
con certificados autofirmados, comprobando las firmas del handshake pero sin
cadena de confianza Apple: soporta la base de Everyone, no Contacts Only.
La recepción usa staging, límites y validación de rutas de Owly, incluidos
nombres reservados de Windows. No hay listener ni publicidad al iniciar la app.
Un receptor futuro deberá enlazarse solo a la interfaz AWDL validada y conectar
los eventos al consentimiento explícito de la UI.

## Reutilización

`owly-awdl` y `owly-airdrop` se fijan por revisión Git y sus versiones
transitivas por `Cargo.lock`. Se conserva su aviso MIT. No se integra el
backend Linux ni código GPL de OWL o Wayline. Npcap es externo y opcional.
# Release candidate additions (1.0.0-rc.1)

Direct now offers a browser upload queue with configurable 1–4 stream admission,
64 pending operations, aggregate progress and bulk desktop acceptance/cancellation.
The stored ZIP64 endpoint snapshots explicitly selected shared IDs, streams through
a bounded channel, handles duplicate names and emits per-original SHA256SUMS.txt.
Saved ZIP bytes can be verified through the ordinary download confirmation API.
No multi-download browser permission is assumed. Safari physical validation remains
pending; Edge and independent-process socket evidence are recorded in FINAL-REPORT.

The official Tauri updater is owned by Rust commands, with serialized checks,
consent, mandatory signed packages, signed-version binding and an atomic Direct
admission gate during installation. Distribution configuration is deliberately
disabled pending a real key and verified existing GitHub repository.

Native's TLS driver is preserved behind the native-experimental Cargo feature
because of an upstream crypto-bigint timing advisory. Passive diagnostics and
protocol cores remain in normal builds. Default Windows builds exclude that
vulnerable crypto dependency. See SECURITY-AUDIT.md for evidence and limitations.
