# Prueba posterior con iPhone desde VS Code

## WinDrop Direct: transferencia por navegador

El usuario ha confirmado una prueba física satisfactoria con iPhone: envío y
recepción de archivos en ambas direcciones. La revisión posterior de apariencia
conserva ese transporte; su nueva presentación móvil todavía debe revisarse en
Safari físico. Edge con viewport móvil no sustituye esa revisión. No requiere
activar AirDrop ni instalar una app en el iPhone.

### Revisión visual posterior

Claro, Oscuro y Automático están disponibles en Windows y en el navegador.
Historial y Ajustes de Windows permanecen cerrados al abrir la aplicación.
La carpeta se cambia desde Recibir, sin detener Direct: cada recepción ya
aceptada termina en su carpeta original y las siguientes usan la nueva.
Los archivos completados generan un único toast con acceso a su carpeta;
una descarga pendiente de comprobar en Safari conserva ese estado explícito.

Pruebas automatizadas: `npm run test:ui`, `npm run test:ui:integration`, suite
Rust y la integración Direct existente. La prueba WebView2 incluye consentimiento
HTTP, Escape, tema persistente y del sistema, varias resoluciones, cambio de carpeta
durante una transferencia real y caducidad real de una invitación de dos minutos.
Las capturas se conservan bajo `artifacts/ui-integration/`. Las pruebas del cliente
web mantienen la selección múltiple, subida, descarga a disco, verificación del
archivo guardado y decodificación de MP3. No se modificó el firewall en esta revisión.

### Diagnóstico realizado el 14 de noviembre de 2026

En este PC, Wi-Fi es Intel Wireless-AC 9462, IPv4 `192.168.1.130/24`, puerta
de enlace `192.168.1.1`, perfil **Private**. `192.168.56.1` pertenece a VirtualBox
y no debe usarse para el iPhone; las direcciones `169.254.*` tampoco representan
la Wi-Fi operativa. Al iniciar el diagnóstico no había WinDrop ni un listener
Direct activos, por lo que no pudo recuperarse el QR del intento original.
La versión de if-addrs utilizada devuelve nombres descriptivos en Windows;
no se demostró un fallo por nombres GUID en esta instalación.
La puerta de enlace respondió a ICMP. En Wi-Fi solo se observó una IPv6 link-local;
los DNS IPv4 configurados eran `100.100.1.1` y `100.90.1.1`. No se modificaron.
La URL HTTP numérica no depende de resolver un nombre DNS ni de IPv6.

El firewall está activo, con política `BlockInbound,AllowOutbound` y avisos de
aplicaciones deshabilitados. No se encontró una regla específica para WinDrop.
La lectura de algunos filtros devolvió acceso denegado; los candidatos amplios
que se pudieron leer incluyen restricciones por paquete de otras aplicaciones.
Esto justifica revisar el firewall, pero no demuestra un descarte del iPhone.
No se cambiaron reglas, perfil, certificados ni ajustes del router. Los registros
de descartes estaban deshabilitados; no se activaron sin autorización.

Fallos de código corregidos y cubiertos con pruebas: un nombre guardado para
TLS sustituía también la IP en HTTP; detener durante la preparación TLS podía
dejar arrancar un listener tardío. Además, la interfaz no actualizaba el registro
si no cambiaban dispositivos/transferencias. Estos defectos existen en el código
anterior; no prueban por sí solos la causa del intento de Safari no observado.
La prueba grande de esta sesión sí reprodujo otro fallo: HTTP 408 durante la
relectura SHA-256 final de 2.147.483.665 bytes. Se corrigió con un plazo específico
y acotado para verificación autenticada, estado visible y cancelación de la
relectura. Este fallo de finalización no explica una página inicial que no carga.
La repetición completa tras corregirlo pasó en ambas direcciones con ese tamaño,
SHA-256 y archivo recibido en disco. Las 35 pruebas Rust y la prueba del cliente
en Edge/WebView2 también pasaron. El listener quedó en
`http://192.168.1.130:29876/`, limitado a Wi-Fi, con invitación renovable desde
la ventana de `npm run dev`. No se verificó una conexión física desde el iPhone.

Actualización posterior: tras autorización explícita del propietario se creó y
verificó la regla `WinDrop.Direct.Dev.TCP.29876`, activa solo para Private,
TCP 29876, el ejecutable de desarrollo actual, Wi-Fi/IP `192.168.1.130` y remotos
`192.168.1.0/24`. El firewall permanece habilitado; no se cambió el perfil ni el
router. HTML y JavaScript responden HTTP 200 desde Windows. La confirmación de
Safari sigue pendiente del usuario. Véase [regla y retirada](DIRECT.md).

### Cómo separar los fallos desde el iPhone

1. Con Direct iniciado en Wi-Fi, abrir **exactamente**
   `http://192.168.1.130:29876/` si se ha consentido HTTP. Esta URL sin fragmento
   comprueba que carga la página; para emparejar hace falta el QR/invitación
   completo y vigente. No sustituir `http` por `https` si el servidor es HTTP.
2. Si no carga ni el texto HTML, revisar el contador y registro de Windows.
   Sin solicitudes: investigar firewall, IP incorrecta, Wi-Fi de invitados,
   aislamiento de clientes, VPN o ruta. Que Windows abra su propia IP no
   descarta ninguno de esos bloqueos de entrada. No cambiar el router a ciegas.
3. Si aparece «HTML recibido» pero no la interfaz, comprobar `/client.js`.
   Una respuesta 403 indica rechazo de Host/Origin/subred; una 401 al emparejar
   indica invitación caducada/usada, no un puerto inaccesible.
4. Escanear un QR recién renovado (dos minutos, un uso), solicitar conexión,
   comparar el código y aprobar manualmente en Windows. Una petición de otra
   IP solo acredita tráfico observado; anotar IP del iPhone y confirmar su UI.
5. Completar la matriz de transferencias que sigue. Guardar modelo y versión de
   iOS/Safari, resultado de ambas direcciones y hashes reales. Hasta entonces
   **Safari/iPhone físico permanece pendiente**.

### Regresión de lotes en la Release instalada 1.0.0-rc.4

El propietario confirmó en iPhone/iPad el escaneo del QR, los envíos en ambas
direcciones, varias transferencias y la finalización correcta del progreso en
rc.4. No reportó tamaños, hashes individuales ni versiones de iOS en esta
confirmación. La matriz siguiente documenta las pruebas detalladas que se
pueden repetir y la aceptación física de HTTPS en rc.5 sigue pendiente.

1. Cierra WinDrop e instala la prerelease de prueba en la misma ruta de rc.3
   para conservar el permiso de red de ese ejecutable. Abre WinDrop, comprueba
   la versión en la barra lateral y elige una carpeta de recepción vacía.
   Conecta Windows y el iPhone a la misma red privada.
2. Abre Direct, escanea un QR nuevo con Cámara y abre la página en Safari.
   Compara el código de emparejamiento y aprueba el dispositivo en Windows.
3. Desde **Archivos** en Safari, envía lotes de 1, 2, 5, 6, 10 y 20 archivos
   con nombres únicos. Incluye un archivo vacío, un WAV o MP3 y un archivo
   de varios GiB. En Windows, pulsa **Aceptar pendientes**. Repite varios
   lotes en el mismo emparejamiento e inicia dos lotes antes de aceptarlos.
4. Comprueba en Safari que cada lote muestre **Verificando integridad** durante
   la comprobación, los contadores finales correctos y una sola notificación
   **Lote finalizado** con las notificaciones activadas. Comprueba que sus
   filas salgan de la actividad y aparezcan en el historial. Inicia el
   siguiente lote en cuanto termine el anterior.
5. Cancela un archivo de un lote mientras los demás siguen. Rechaza otro
   desde Windows. Comprueba que el lote indique cero pendientes y conserve los
   resultados de los demás archivos. Corta y repón la Wi-Fi durante otro
   envío, reanúdalo y comprueba que el prefijo se valida antes de continuar.
6. Repite de Windows a Safari con originales y un ZIP. Guarda las descargas
   en **Archivos** y vuelve a seleccionarlas desde **Verificar archivo
   descargado**. El envío debe quedar pendiente de verificación hasta que
   Safari calcule el SHA-256 y Windows confirme la recepción del resultado.
7. Compara el SHA-256 de cada original con el de la copia recibida. En Windows
   puedes usar `Get-FileHash -Algorithm SHA256 -LiteralPath 'C:\ruta\archivo.wav'`.
   Anota la versión de iOS, los tamaños, los contadores finales, los hashes
   y cualquier error concreto.

### Matriz física de desarrollo

1. Mantener una sola sesión `npm run dev`. Conectar PC/iPhone a la misma LAN
   privada sin aislamiento entre clientes. Elegir en Direct la IP Wi-Fi real.
2. Elegir carpeta de recepción. Configurar HTTPS con un nombre y una cadena
   pública válida o confirmar HTTP sin cifrado en la red privada de confianza.
   Para aceptar HTTPS, comprobar que el nombre exacto resuelve a WinDrop en
   ambos dispositivos y que Safari y un navegador Windows abren la URL del QR
   sin avisos de certificado. Usar archivos sintéticos para confirmar en una
   captura de la conexión autorizada que los datos de aplicación viajan como
   registros TLS, y registrar solo resultado, versión TLS y hashes de prueba.
   [Requisitos y aprovisionamiento](TLS.md).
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
