# Prueba posterior con iPhone desde VS Code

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
