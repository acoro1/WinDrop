# Arquitectura objetivo

```
Interfaz (Tauri/TypeScript)
    ↓ IPC
Servicio/Comandos Rust
    ├── Transferencias AirDrop (TLS, HTTP, formatos de archivo y confirmación)
    ├── Descubrimiento (BLE, mDNS, AWDL)
    └── RadioBackend (interface desacoplada)
           ├── WindowsNativeBackend [PENDIENTE]
           └── CapabilityDiagnostics [PARCIAL]
                ↓
      Adaptador Wi-Fi/firmware existente
```

## Punto crítico

El hecho de detectar una tarjeta Wi-Fi o poder capturar paquetes no demuestra inyección AWDL ni control de canal/ACK. Npcap, Native Wi-Fi API, WiFiCx y WDI no proporcionan una garantía pública universal de estas funciones. No marcar ninguna tarjeta como compatible sin demostrar recepción y transmisión bidireccional reales.

## Seguridad

Nunca ejecutar comandos PowerShell construidos con nombres o rutas provenientes del usuario. Evitar elevar la interfaz gráfica. Un servicio privilegiado, de ser necesario, debe usar IPC autenticado y autorizar operaciones. Validar archivos recibidos y rutas de extracción contra traversal. Pedir aceptación de transferencias entrantes; no publicitar el equipo sin elección del usuario.

## Reutilización

Antes de copiar código de terceros, auditar licencias GPL y compatibilidad del conjunto; mantener copyright, avisos y código fuente exigidos. Esta distribución inicial contiene solo código nuevo y referencias externas.
