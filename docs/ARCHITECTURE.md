# Arquitectura de WinDrop 0.5.0

```
Interfaz (Tauri/TypeScript)
    ↓ IPC
Comandos Rust / estado de captura / workers bloqueantes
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

owly-awdl / Node
    └── construcción, sincronización, elección y secuencias sin I/O
          ↓
      Falta conectar acciones TX / temporizadores / IP a una radio AWDL
```

## Punto crítico

El motor portátil está compilado e integrado. La captura consume tramas reales,
pero la Intel probada entrega Ethernet en modo estación: no hay TX AWDL ni
interfaz IP AWDL operativa. La UI no llama al transporte de AirDrop y el comando
`send_files` devuelve un bloqueo explícito. No se instalan interfaces virtuales.

Detectar una tarjeta, monitor anunciado o paquetes no prueba inyección ni
control de canal/ACK. No se marca compatibilidad a partir de esos indicios.
Los detalles de hardware y las fuentes están en [STATUS.md](STATUS.md).

## Ciclo de captura

Un solo trabajo de captura por aplicación. Una concesión RAII conserva el
estado ocupado hasta publicar el resultado o devolver el error. Cancelación
mediante indicador atómico; `pcap_setnonblock` evita esperar indefinidamente
en `pcap_next_ex`. Límite de cinco segundos de lectura, 10 000 paquetes y
65 535 bytes por paquete. Los pasos de apertura/activación dependen del driver.
Los errores de lectura no se convierten en capturas vacías correctas.

El observador limita los peers a 128 y usa la caché acotada del navegador mDNS
de Owly. Solo conserva metadatos en memoria. No transmite las consultas mDNS
que el núcleo propone. Las identidades observadas y los anuncios son no
autenticados; tampoco prueban que `/Discover` responda.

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
