# Prueba posterior con iPhone desde VS Code

## WinDrop Direct: transferencia por navegador

Esta es una prueba pendiente en un iPhone físico; Edge con viewport móvil no
valida Safari. No requiere activar AirDrop ni instalar una app en el iPhone.

1. Mantener una sola sesión `npm run dev`. Conectar PC/iPhone a la misma LAN
   privada sin aislamiento entre clientes. Elegir en Direct la IP Wi-Fi real.
2. Elegir carpeta de recepción. Configurar HTTPS con nombre/IP y certificado de
   confianza, o confirmar HTTP sin cifrado solo en una red privada de confianza.
   No saltarse advertencias TLS. Una CA propia requiere instalación y confianza
   manual explícitas en iOS; [detalles](DIRECT.md).
3. Iniciar Direct, escanear QR con Cámara y abrir Safari. Solicitar conexión,
   comparar los seis dígitos con Windows y aprobar allí.
4. Seleccionar/arrastrar en Windows un WAV 24 bits/96 kHz, MP3, un formato no
   reproducible por Safari, un proyecto FLP/ALS y un binario sin extensión.
5. En Safari, Preparar descarga y Descargar original. Guardar en Archivos.
   Seleccionar cada archivo guardado en Verificar para confirmar SHA-256. No
   interpretar «bytes enviados» como verificación del archivo guardado.
6. Enviar de vuelta desde el selector Archivos de Safari. Windows debe notificar
   la solicitud y pedir aceptación. Verificar SHA-256 y bytes en el destino,
   nombre/extensión y ausencia de sobrescritura. Fotos puede ofrecer una
   representación exportada por iOS; usar Archivos para probar originales.
7. Probar vista previa opcional, múltiples archivos y un archivo de varios GiB;
   pausar/reanudar subida, cortar/reponer Wi-Fi, rechazar, cancelar y revocar.
   Confirmar que no queda entrega parcial y que el prefijo se verifica al reanudar.
8. Detener Direct y comprobar que el móvil ya no accede. Native debe permanecer
   independiente y sin anunciar compatibilidad AWDL no demostrada.

## WinDrop Native: investigación AWDL

Mantén una sola sesión de `npm run dev` en el terminal del proyecto. Si ya está
abierta, reutilízala; los cambios se recargan automáticamente. No hace falta
instalar ni desinstalar WinDrop. Este procedimiento no cambia modos, canales,
firmware, controladores ni firewall.

1. Desbloquea el iPhone y activa Wi-Fi y Bluetooth. Pon AirDrop en **Todos durante
   10 minutos**. Acércalo al PC y abre Compartir → AirDrop sobre una foto.
2. En WinDrop, pulsa **Examinar radio** y revisa estado, controlador, opciones de
   Npcap y consultas Native Wi-Fi. La opción raw instalada no prueba RX ni TX.
3. Abre **Prueba con iPhone**. Selecciona la interfaz Wi-Fi física, no Bluetooth,
   loopback ni un adaptador virtual. Elige 60 segundos y marca la casilla de
   iPhone preparado solo si has realizado el paso 1.
4. Pulsa **Iniciar descubrimiento**. Consulta contadores y registro en vivo.
   **Detener descubrimiento** solicita la parada; espera a «Sesión detenida».
5. Pulsa **Exportar registro JSON** y selecciona un destino. El archivo contiene
   contexto, parámetros, errores y evidencias del backend. Puede incluir nombres,
   GUID, MAC y SSID si se adjuntó el diagnóstico: revísalos antes de compartirlo.
6. Para comparar, exporta antes de comenzar otra sesión. Repite sin preparar el
   iPhone y deja la casilla desmarcada; no confundas esa prueba con la anterior.

| Evidencia | Interpretación |
| --- | --- |
| DLT 1 / Ethernet u otro formato no 802.11 | No se puede comprobar AWDL con esta captura, aunque el iPhone esté presente |
| DLT 105/127 sin tramas AWDL | Sin observaciones durante esa ventana; no prueba incompatibilidad ni ausencia de Apple |
| Tramas AWDL o anuncios `_airdrop._tcp` | Actividad observada, identidad sin autenticar; no implica enlace |
| Master/canales/contador AW anunciados | Parámetros recibidos; no significa que el nodo local esté sincronizado |
| TX no implementado / enlace IPv6 no establecido | Bloqueo del backend actual; no intentar transferencia |
| Error de apertura o lectura | Conservar el mensaje exacto y exportar las evidencias parciales |

El PC puede no aparecer en AirDrop: el backend actual no transmite, no anuncia
un receptor y no crea un enlace IPv6 AWDL. No habrá progreso ni recepción de
archivos Apple hasta implementar y validar ese transporte. No se prueba envío
sobre Ethernet como sustituto de AWDL. Las transferencias TLS locales y los nodos
AWDL en memoria son pruebas automatizadas distintas de esta prueba física.

Para terminar el desarrollo pulsa Ctrl+C en el terminal de VS Code. Una sesión
de descubrimiento termina también por el plazo elegido o al cerrar la ventana.
