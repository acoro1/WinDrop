# WinDrop

**WinDrop** es un proyecto independiente para construir compatibilidad con el AirDrop real de Apple en Windows 10/11, sin hardware externo. No está afiliado a Apple Inc.

## Estado actual

**Código inicial de aplicación de escritorio; NO es todavía un cliente AirDrop operativo.** Incluye interfaz funcional para seleccionar archivos, diagnóstico básico de adaptadores Wi-Fi en Windows, comandos nativos preparados para descubrimiento y envío, y estados de error explícitos. No implementa aún captura/inyección AWDL ni transferencias reales. No se han probado compilaciones Windows en el entorno de creación.

## Ejecutar en Windows

Requisitos: Node.js LTS, Rust estable, Visual Studio C++ Build Tools con Windows SDK y WebView2 (instalado habitualmente en Windows 11).

```powershell
npm install
npm run dev
```

Para crear un instalador cuando el proyecto compile:

```powershell
npm run build
```

La compilación de Windows debe realizarse en Windows (o CI Windows). Comprobar el resultado con un dispositivo Apple real antes de publicar builds como funcionales.

## Estructura

- `src/`: interfaz y flujo de selección de archivos.
- `src-tauri/src/`: comandos Rust nativos, diagnóstico de adaptadores y puntos de integración AWDL.
- `docs/ARCHITECTURE.md`: contrato previsto y riesgos técnicos.
- `docs/ROADMAP.md`: tareas de implementación dentro de la aplicación completa.

## Referencias externas (NO incluidas en este código)

- https://github.com/ZyphrZero/omdrop-windows — cliente Windows + puente ESP32, referencia de transferencias; revisar LICENSE antes de reutilizar archivos.
- https://github.com/t4t5/omdrop-owl — backend Linux AWDL.
- https://github.com/seemoo-lab/owl — implementación AWDL.

## Marcas

WinDrop es independiente. Apple y AirDrop son marcas de Apple Inc. No se implica patrocinio ni afiliación.


## Actualización 0.2.0 — diagnóstico inalámbrico integrado

En la pantalla de WinDrop, pulsa **Examinar radio** para obtener la lista de adaptadores físicos, información del controlador Wi-Fi, presencia de Npcap y salida de `netsh wlan show drivers`. El botón **Copiar informe JSON** permite guardar los resultados. No se envían datos fuera del equipo.

**Nota:** comprobar Npcap y consultar las capacidades publicadas por Windows no verifica inyección 802.11 ni conectividad AWDL. El envío/recepción AirDrop permanece deshabilitado hasta disponer de un backend demostrado.

Para actualizar desde 0.1.0, cierra `npm run dev`, haz una copia de tu proyecto, sustituye los archivos del ZIP y ejecuta `npm install` y `npm run dev`. Los iconos Windows necesarios para la compilación se incluyen en esta versión.

## 0.3.0 — Inspección de interfaces WLAN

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

## 0.4.0 — Integración real de Npcap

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
