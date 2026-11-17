# WinDrop Direct

Direct es el modo principal de WinDrop 1.0.0-rc.2. Usa un servidor Rust integrado en
Tauri y un cliente web servido íntegramente por el PC. No utiliza AWDL, nube,
WebRTC, controladores especiales ni aplicaciones en el destinatario. Native
conserva Owly, Npcap y sus herramientas, con el bloqueo físico documentado en
[WINDOWS-AWDL.md](WINDOWS-AWDL.md).

`transport.rs` contiene `TransferTransport`, capacidades y el registro común de
progreso/historial/errores. `files.rs` centraliza binarios, SHA-256 y validación
de nombres reutilizando el contrato Windows de Owly. Las negociaciones HTTP y
Apple permanecen separadas. El adaptador Native devuelve indisponibilidad hasta
que haya radio operativa; sus motores y pruebas existentes se conservan.

## Uso

1. Instalar y abrir WinDrop; Direct aparece por defecto. Para desarrollar, usar `npm run dev`.
2. WinDrop recomienda automáticamente una red física privada. Wi-Fi y Ethernet
   son válidas; una interfaz virtual no se recomienda. No introduzcas IP ni puerto.
   La selección manual sigue en Ajustes avanzados para diagnóstico.
3. Configurar HTTPS, o confirmar expresamente HTTP en una red de confianza.
   Pulsar Activar conexión y escanear el QR. HTTP requiere confirmar el aviso
   completo en su diálogo. PC y teléfono deben poder comunicarse en la
   misma subred; el aislamiento de clientes de algunos routers impide hacerlo.
4. Introducir el nombre en el navegador y solicitar conexión. Comparar los seis
   dígitos en ambas pantallas y aprobar en Windows. El nombre no prueba identidad.
5. Windows → navegador: seleccionar o arrastrar archivos; en el navegador,
   Preparar descarga y Descargar original. Para audio hay vista previa opcional.
6. Navegador → Windows: seleccionar archivos y solicitar envío. Windows acepta
   cada archivo antes de que se cree su temporal. Se muestra progreso real por
   bloques y confirmación SHA-256 tras guardar sin sobrescribir.
7. Revocar un dispositivo cancela sus operaciones. Detener Direct revoca todas
   las sesiones, cierra el listener y libera temporales. Cerrar WinDrop también.

No se modifican reglas de firewall ni se configura UPnP/redirección de puertos.
Si Windows bloquea conexiones LAN, habrá que autorizar por separado una regla
limitada a la aplicación/interfaz/red privada. La app no la crea silenciosamente.

### Diagnóstico de conexión

La pantalla distingue preparación del servidor, listener activo y solicitudes
HTTP recibidas. Muestra IP:puerto de escucha, protocolo, origen, invitación
copiable y peticiones procedentes de otra IP. Estas últimas no identifican por
sí solas un iPhone ni demuestran una transferencia correcta en Safari.

**Comprobar desde Windows** descarga `/` y `/client.js` con un cliente Rust,
sin proxy ni redirecciones y con un plazo de cinco segundos por recurso.
Comprueba HTTP 200, tipos de contenido y cuerpos no vacíos. En HTTPS conserva
la validación TLS normal; un certificado autofirmado no se acepta implícitamente.
Esta prueba local no atraviesa el filtrado de entrada de otro equipo por Wi-Fi.

El registro se actualiza aunque no cambien las transferencias. Registra
dirección del cliente, método, plantilla de ruta y respuesta HTTP, incluidos
rechazos de Host/Origin/subred, sin cookies, tokens, consultas ni cuerpos.
Los fallos TLS anteriores a HTTP no aparecen como solicitudes HTTP: revisar
el error de Safari y la comprobación local. Las consultas periódicas correctas
se cuentan sin llenar el registro. El cliente limita las peticiones ordinarias
a 95 segundos, incluida la lectura de la respuesta; no acumula consultas de estado simultáneas
y vuelve a consultar al regresar al primer plano.

HTTP siempre publica la IPv4 elegida aunque quede guardado un nombre TLS.
En HTTPS, si se configura un nombre, su resolución en Windows debe contener
únicamente esa IPv4. Esto detecta nombres incorrectos o registros IPv6 dirigidos
a un listener inexistente; no garantiza que el DNS del iPhone sea idéntico.
Detener durante la preparación TLS/DNS cancela también el arranque pendiente.

Un listener limitado a `192.168.1.130` no tiene por qué responder en `127.0.0.1`.
Para probar loopback hay que detenerlo y seleccionar explícitamente `127.0.0.1`.
No se amplía la escucha a `0.0.0.0` solo para que ambas direcciones respondan.

Diagnóstico reproducible de solo lectura, sin cambios de sistema:

```powershell
./scripts/direct-network-diagnostics.ps1 -Address 192.168.1.130 -Port 29876
```

El JSON incluye listener/PID/ejecutable, interfaces, rutas, perfiles y reglas
candidatas, con sus restricciones de paquete/servicio. `InspectionErrors` indica
si Windows impidió leer parte de los filtros; un inventario parcial no demuestra
ausencia de reglas. No equivale a capturar paquetes descartados.

Si una prueba física confirma que hace falta una excepción, revisar primero:

```powershell
# Vista previa; exige que este windrop.exe ya escuche en esa IP y puerto.
./scripts/direct-firewall.ps1 -Address 192.168.1.130 -Port 29876
# SOLO tras autorización explícita del propietario, en PowerShell elevado:
./scripts/direct-firewall.ps1 -Address 192.168.1.130 -Port 29876 -Apply
```

La regla propuesta se limita al ejecutable `src-tauri/target/debug/windrop.exe`,
TCP/puerto elegido, IP e interfaz elegidas, perfil Private y subred IPv4 concreta,
con Edge Traversal bloqueado. El script se detiene ante reglas potencialmente
equivalentes o errores de inspección; no modifica reglas existentes. Es una
regla persistente de desarrollo: cuando deje de ser necesaria, su retirada
explícita es `Remove-NetFirewallRule -Name 'WinDrop.Direct.Dev.TCP.29876'`.
Cambiar de IP, puerto, interfaz o ruta del ejecutable requiere revisar la regla.
Ni la aplicación ni las pruebas ejecutan `-Apply` ni la retirada automáticamente.

## HTTPS en Safari y alternativa sin certificados instalados

No existe confianza automática en una CA generada por este PC. iOS exige instalar
el certificado raíz y activar expresamente su confianza si se opta por CA propia.
WinDrop no instala perfiles ni ofrece saltarse advertencias TLS. Véanse
[Apple: confianza manual](https://support.apple.com/en-us/102390) y
[HTTPS and Test Servers](https://developer.apple.com/library/archive/qa/qa1948/_index.html).

La configuración acepta cadena de certificados PEM y clave PEM existentes. El
certificado debe ser vigente, incluir el nombre/IP utilizado y ser de confianza
para el navegador. Si se indica un nombre DNS local, el usuario debe tener su
resolución configurada. Una CA pública requiere un dominio y emisión apropiados;
WinDrop no proporciona dominios, certificados públicos ni un servicio externo.
La clave privada permanece en el PC y nunca se sirve al navegador.

La alternativa funcional sin instalar CA es **HTTP local explícito**. Los tokens
temporales y las confirmaciones limitan el acceso, pero **no cifran ni autentican
el canal de red**: un atacante en la LAN puede observar/alterar tráfico, robar una
sesión o modificar el JavaScript servido. SHA-256 en HTTP detecta corrupción
accidental, no proporciona autenticidad contra ese atacante. Usar una red privada
de confianza; para información sensible, configurar HTTPS de confianza. No se
presenta HTTP como equivalente de seguridad a HTTPS.

## Archivos, streaming e integridad

El bundle se genera para Safari 15 y posteriores. Usa `File.slice()` /
`arrayBuffer()`, `fetch` y `AbortController`; el SHA-256 es software incremental
de noble, sin depender de `crypto.subtle` ni de un contexto seguro para funcionar
en HTTP consentido. No pide cámara, no utiliza almacenamiento local para las
credenciales y no abre WebSockets. HTML y JavaScript se sirven desde el mismo
origen; las API, progreso por consulta periódica y enlaces de descarga usan rutas
relativas. No hay CORS abierto, redirección al localhost del PC ni recursos CDN.
La cookie de sesión es HttpOnly/SameSite=Strict, y lleva Secure solo en HTTPS.
La compatibilidad del motor y sus API no acredita una prueba física en iOS.

- Sin filtros de extensión/MIME para transferir; no hay conversión, archivo ZIP
  implícito ni compresión con pérdida. MIME solo determina la vista previa.
- Fuentes Windows abiertas sin compartir escritura/borrado mientras se ofrecen.
  Se calcula SHA-256 con lecturas de 128 KiB; el servidor transmite desde el handle
  mediante lecturas posicionadas y una cola acotada de cuatro bloques de 128 KiB.
- Subidas de hasta 4 MiB por petición, SHA-256 por bloque, offset estricto, SHA-256
  incremental del prefijo y relectura SHA-256 del archivo real antes de confirmar.
  El archivo se publica con `persist_noclobber`, nunca sobrescribiendo un destino.
- El navegador lee `File.slice()` por bloques. Pausar conserva el prefijo durante
  15 minutos sin actividad de esa transferencia. Reanudar comprueba el prefijo
  antes de continuar. Tras recargar la página, volver a seleccionar el mismo
  archivo y usar su botón de reanudación; no crear otra solicitud con Enviar.
- La confirmación final muestra **Verificando archivo en disco** mientras relee
  el temporal. Una prueba real de más de 2 GiB descubrió que esta operación podía
  superar el antiguo plazo global de 90 segundos y devolver HTTP 408. Ahora
  dispone de un máximo de 600 segundos en el servidor, exclusivamente para una
  sesión ya aprobada, y 615 segundos en el cliente. Las demás peticiones conservan
  90/95 segundos. Consultar el estado durante la verificación no espera al mutex
  del archivo; cancelar o detener interrumpe la relectura entre bloques de 128 KiB.
- Si se pierde la respuesta de un bloque, consultar el offset/prefijo antes de
  reintentar; nunca anexar el bloque a ciegas. Completar es idempotente si el
  mismo SHA-256 ya se confirmó. Cancelar borra el temporal; una entrega ya
  confirmada no se deshace. Tras reiniciar el PC no se reanudan sesiones.
- Las descargas usan el gestor nativo del navegador: no se acumulan en un Blob
  JavaScript. Soportan Range/ETag. Una desconexión se distingue de una entrega
  verificada. Para validar el archivo guardado, seleccionarlo en la sección
  de verificación: el cliente calcula SHA-256 por bloques y confirma la igualdad.
  El navegador no permite leer automáticamente su carpeta Descargas; hasta esta
  acción se muestra «pendiente de verificar», nunca éxito de integridad supuesto.
- La vista previa depende de los códecs del navegador. Que Safari no reproduzca
  FLAC/OGG/OPUS/MIDI u otro formato no impide descargar sus bytes originales.
  Usar el selector Archivos de iOS cuando se requiera el archivo original: el
  selector Fotos del sistema puede entregar una representación exportada por iOS.

No hay un límite Direct de 16 GiB: ese límite pertenece al motor Native existente.
La interfaz usa enteros JavaScript exactos (hasta 2^53−1 bytes), y los límites
efectivos son espacio libre, sistema de archivos, navegador y cuota configurada.
Se reserva un margen de disco de 128 MiB y se comprueba espacio para recepciones
concurrentes. FAT32, por ejemplo, no admite archivos de 4 GiB o más. No se garantiza
reanudación de descargas del gestor de Safari si este decide no reintentarlas.

## Seguridad y ciclo de vida

Escucha solo en una IPv4 local privada, link-local o loopback seleccionada, nunca
en `0.0.0.0` ni en una IP pública. Rechaza clientes fuera de esa subred, Host y
Origin distintos, y peticiones cross-site. No confía en X-Forwarded-For. No hay
CORS permisivo. Esto no sustituye al firewall si un router/proxy reexpone el PC.

Invitaciones aleatorias de 256 bits, un uso y dos minutos; el secreto viaja en el
fragmento del QR, se quita de la barra al abrir y no se incluye en peticiones GET.
La sesión usa cookie HttpOnly/SameSite=Strict y Secure en HTTPS, vinculada a IP y
con caducidad de una hora. Es necesaria aprobación en Windows antes de listar
archivos. El QR no contiene credenciales permanentes. Se limitan intentos de
emparejamiento, ocho dispositivos, 16 operaciones pendientes, cuatro flujos y
32 peticiones simultáneas. Las peticiones ordinarias tienen plazo de 90 segundos
(verificación final autenticada: 600); los bloques
permiten reintentar una conexión lenta sin reenviar todo el archivo.

Solo la interfaz de escritorio selecciona rutas fuente y destino. Las peticiones
remotas llevan IDs y nombres de archivo validados, nunca rutas de disco. Se
rechazan traversal, rutas absolutas, ADS, nombres reservados de Windows y controles.
Historial local acotado a 200 resultados; registro técnico a 128 eventos, sin
tokens, claves ni cuerpos. Configuración e historial se guardan en app_data de
Tauri. Ni sesiones ni fuentes compartidas se restauran al arrancar. El servidor
se cierra tras 15 minutos sin actividad autorizada. Un cierre forzado del proceso
o del sistema puede dejar temporales del SO; no se consideran entregas ni se
reanudan tras arrancar.

## Verificación

`direct/tests.rs` usa sockets HTTP/TLS y disco reales; prueba autenticación,
caducidad, rechazo/revocación, aislamiento por sesión/origen/servidor, nombres
Windows, colisiones concurrentes, bloques corruptos, reintento de bloque,
completar idempotente, cancelación, corte de socket, Range, streaming y TLS con
y sin confianza explícita. Los casos por extensión prueban preservación binaria,
no decodificación de todos los códecs.

`scripts/direct-integration.mjs` controla la aplicación Tauri real y actúa como
cliente HTTP en otro proceso. Decodifica el QR pintado, verifica transferencias
en disco y opcionalmente maneja Edge móvil y archivos de más de 2 GiB:

```powershell
# En la única sesión de desarrollo, para habilitar CDP local temporalmente:
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9223 --remote-debugging-address=127.0.0.1'
npm run dev
# En otro terminal; --browser requiere Edge de pruebas con CDP 9224:
npm run test:direct -- --browser --large --lan
```

Las pruebas usan perfiles y archivos bajo `artifacts/`, ignorados por Git. No
modifican certificados del sistema, firewall ni controladores. Edge con viewport
móvil no constituye una prueba de Safari/iOS. Windows 10, Safari físico y otros
sistemas requieren pruebas de dispositivo antes de anunciar validación específica.

Resultados anteriores a esta revisión: 33/33 pruebas Rust; check, Clippy sin warnings, formato y
compilación TypeScript/Vite correctos. Integración Node ↔ Tauri real correcta con
2.147.483.665 bytes en cada dirección, SHA-256 y memoria de archivo acotada. QR
visible decodificado. Edge a 390×844 sin desbordamiento ni excepciones JavaScript:
descarga a disco, subida desde selector, verificación del archivo guardado y
previsualización/decodificación de un MP3 de silencio. Se usó WAV PCM 24 bits/
96 kHz y MP3 generado para pruebas. Las conexiones a la IP LAN son entre
procesos del mismo PC, no una prueba con un segundo dispositivo físico.

### Resultados de esta revisión (14 de noviembre de 2026)

- `cargo test --manifest-path src-tauri/Cargo.toml`: **35/35**, más binarios y
  doc-tests sin fallos. Incluye sockets HTTP/TLS reales, originales MP3/WAV,
  invitaciones caducadas/usadas, aprobación, rechazo, cancelación, revocación,
  aislamiento, Range y cierre. La nueva prueba de verificación mantiene un
  temporal real ocupado para comprobar de forma determinista que consultar el
  estado y cancelar por HTTP no quedan bloqueados.
- Clippy con `--all-targets -- -D warnings`, `cargo fmt --check`, TypeScript,
  compilación Vite, sincronización del bundle Direct y sintaxis de los scripts:
  correctos. No se ejecutó `tauri build` ni se generaron instaladores.
- Node independiente contra Tauri abierto mediante `npm run dev`: correcto en
  loopback y en la IP Wi-Fi `192.168.1.130`. HTML/JavaScript completos, tipos y
  cabeceras correctos, QR visible decodificado igual al URL del listener,
  autenticación y transferencias con comparación SHA-256 y bytes en disco.
- Cliente real en una pestaña de pruebas del Edge/WebView2 existente, a 390×844:
  emparejamiento, selector, descarga a disco, subida, verificación del WAV guardado,
  decodificación de MP3 mediante `OfflineAudioContext`, sin desbordamiento ni
  excepciones JavaScript. La pestaña oculta no acredita reproducción audible;
  no se usó como sustituto de Safari. Para usar una pestaña de pruebas separada
  en ese motor, el script admite `WINDROP_BROWSER_CDP_PORT=9223`; por defecto
  espera un Edge de pruebas en 9224. No navegar la ventana principal de Tauri.
- Repetición tras corregir HTTP 408: **2.147.483.665 bytes en cada dirección**
  por la IP Wi-Fi, SHA-256 correcto y recepción releída desde disco antes de
  confirmar. El proceso independiente terminó con `result: passed`; los archivos
  grandes de prueba se retiraron al terminar.
- Comprobación final independiente con `curl.exe`: HTML y JavaScript de
  `http://192.168.1.130:29876/` idénticos por SHA-256 a los recursos del repositorio.
  El listener final pertenece al `windrop.exe` de este repositorio (PID 4340
  observado). Solo escucha en esa IPv4: `localhost:29876` no conectó, como se
  esperaba; loopback se validó en sesiones separadas, sin abrir `0.0.0.0`.
- Vista previa de `direct-firewall.ps1`: ejecutada, sin reglas equivalentes
  específicas detectadas ni cambios aplicados. La propuesta exacta es TCP 29876,
  ejecutable de desarrollo del repositorio, IP `192.168.1.130`, interfaz Wi-Fi,
  perfil Private y remoto `192.168.1.0/24`. El inventario general sigue indicando
  el error de lectura de algunos filtros. No hay captura de un descarte del iPhone.
- Los resultados JSON y capturas están bajo `artifacts/direct-integration/`;
  el inventario de red está en `artifacts/direct-diagnostics/network.json`.
  Los artefactos no se guardan en Git y no contienen cookies de sesión.

El CDP utilizado para estas pruebas escucha exclusivamente en `127.0.0.1:9223`,
habilitado mediante una variable solo en esta sesión de desarrollo. No se añadió
a la configuración de la aplicación; cerrar y arrancar `npm run dev` sin esa
variable elimina ese puerto de diagnóstico. La aplicación de desarrollo se
mantiene abierta. La prueba física de iPhone y la autorización de cualquier
regla de firewall permanecen separadas de estos resultados locales.

### Firewall aplicado tras autorización explícita (14 de noviembre de 2026)

El propietario autorizó después crear la excepción. Se volvió a comprobar que
Wi-Fi era Private y que `192.168.1.130:29876` pertenecía al ejecutable de desarrollo
actual del repositorio. Se inició una única sesión de `npm run dev` porque ya
no quedaba una instancia activa al retomar.

Se creó y verificó en ActiveStore la regla **WinDrop.Direct.Dev.TCP.29876**,
nombre visible **WinDrop Direct development TCP 29876 (Private LAN)**:

- Activa, entrada Allow, exclusivamente TCP local 29876 y perfil Private.
- Ejecutable `C:\Users\amcor\Desktop\WinDrop\src-tauri\target\debug\windrop.exe`.
- IP local `192.168.1.130`, interfaz Wi-Fi, remoto `192.168.1.0/24`.
- Edge Traversal bloqueado y estado de la regla OK. Windows representa la
  subred como `192.168.1.0/255.255.255.0`, equivalente al CIDR autorizado.

No se modificaron reglas ajenas, perfiles de red, router ni otras configuraciones
de seguridad. El firewall sigue habilitado. HTML y `/client.js` devolvieron HTTP
200 desde Windows después de aplicar la regla; esto **no confirma Safari físico**.
El informe de verificación está en
`artifacts/direct-diagnostics/firewall-apply-result.json`.

Para retirar únicamente esta regla, en PowerShell elevado:

```powershell
Remove-NetFirewallRule -Name 'WinDrop.Direct.Dev.TCP.29876'
```

La retirada no se ejecutó. La aplicación permanece abierta y la URL de prueba es
`http://192.168.1.130:29876/`; para emparejar se necesita el QR/invitación vigente.

## Interfaz y recepción sin reinicio

La revisión de UI conserva el protocolo Direct que el usuario confirmó físicamente
con iPhone en ambas direcciones. La pantalla principal contiene Conectar, Enviar
y Recibir; solo muestra actividad cuando hay operaciones pendientes o un resultado
recién finalizado. Historial y Ajustes son diálogos cerrados inicialmente, con foco
modal y cierre mediante Escape. Native/AWDL permanece en su vista experimental.

Claro, Oscuro y Automático comparten estilos neutros entre escritorio y navegador.
La preferencia se guarda localmente por origen; Automático responde a cambios del
sistema. Si Safari bloquea el almacenamiento, el tema funciona durante la sesión.
No hay fuentes CDN, librerías visuales nuevas ni recursos externos. Los controles
tienen foco visible y las animaciones respetan reducción de movimiento.

Cambiar carpeta abre el selector nativo y guarda el cambio con confirmación visual.
No reinicia Direct ni revoca dispositivos. Cada recepción fija su archivo de destino
al aceptarse en Windows, en el mismo directorio que su temporal. Cambiar la carpeta
durante escritura, pausa o verificación no modifica ese destino; las siguientes
aceptaciones usan la nueva carpeta. Se mantienen `persist_noclobber`, validación
de nombres y SHA-256 del archivo real. No se sobrescriben archivos existentes.

`direct-receipts.json` conserva dispositivo y carpeta para el historial, separado
del registro común de Native. Solo la interfaz Tauri accede a esos metadatos;
no se sirven rutas locales al navegador. Abrir carpeta de una recepción finalizada
usa su carpeta histórica, aunque la configuración actual sea otra. Los registros
antiguos sin esos metadatos siguen visibles, sin inventar dispositivos ni destinos.

Los toasts anuncian una sola vez el resultado de cada transferencia observada;
no reproducen todo el historial al abrir. Una operación completada sale de actividad
tras un intervalo breve y permanece en Historial. Una descarga pendiente de comprobar
en el navegador continúa como «Enviado · falta verificar», sin presentarse como
completada ni animarse indefinidamente. La verificación real nunca se oculta.

La información HTTP sigue disponible junto al estado y en su diálogo; activar HTTP
requiere consentimiento explícito y no lo presenta como cifrado. En desarrollo los
avisos son internos: las notificaciones nativas de Windows tienen limitaciones para
aplicaciones no instaladas según la [documentación de Tauri](https://v2.tauri.app/plugin/notification/).
No se instaló ni registró una aplicación para sortear esta limitación.

Pruebas de esta revisión: `npm run test:ui` (estados, aviso único, tema y QR),
`npm run test:ui:integration` (WebView2, historial oculto, temas y persistencia,
carpeta durante transferencia real, toast único y caducidad real de 120 segundos),
además de las pruebas existentes Rust y Direct. Las capturas y resultados se
guardan en `artifacts/ui-integration/`, ignorado por Git. La nueva apariencia móvil
se inspecciona en Chromium; una nueva comprobación visual en Safari físico sigue
siendo distinta de la confirmación previa del transporte por parte del usuario.

Resultado final de esta revisión: **37 pruebas Rust y 5 pruebas de UI superadas**;
Clippy sin advertencias, formato, TypeScript, Vite y bundle Direct correctos.
WebView2 pasó las comprobaciones de tema persistente/automático, consentimiento
HTTP, Escape, historial contraído, resoluciones 760×570 y 1280×800, Native,
cambio de carpeta con recepción activa, aviso único y QR realmente caducado.
Las apariencias de escritorio clara/oscura, ajustes, historial y avisos fueron
inspeccionadas en capturas reales; también las dos apariencias móviles a 390×844.

La integración de navegador pasó selección simultánea de WAV y MP3, aceptación
del WAV, rechazo del MP3, descarga guardada y verificada, cancelación sin quedarse
en Pausada, decodificación MP3 y ausencia de desbordamiento o excepciones JS.
Los avisos se limitan al más reciente en pantallas compactas. Se verificó además
que Abrir carpeta usa el Explorador real y el destino histórico correcto después
de cambiar la carpeta actual; solo se cerró la ventana de esa prueba.

La regresión grande también pasó: **2.147.483.665 bytes en ambas direcciones**,
con SHA-256 y relectura del archivo recibido, sin acumularlo entero en memoria.
Cambiar la carpeta persiste primero un único JSON de configuración de forma
atómica; una prueba de error de escritura confirma que la memoria y la
configuración anterior no se sustituyen en caso de fallo.

La IP y puerto finales se conservan en `192.168.1.130:29876`. No se modificaron
reglas del firewall, controladores ni opciones del router durante este rediseño.
Tras las pruebas se deja una sola sesión `npm run dev` abierta, con los paneles
cerrados y la conexión preparada en esa IP/puerto. Direct queda detenido hasta
pulsar Activar conexión y confirmar el aviso HTTP en la propia ventana.

## rc.2: conexión e idioma

La autorización HTTP se recuerda para la identidad de red privada, dirección y adaptador actuales; la conexión automática se puede desactivar. Se comprueban cambios de red cada diez segundos. Si quedan transferencias sin terminar, se oculta el QR anterior y se muestra un aviso; el listener se detiene y cambia solo cuando ya no quedan operaciones pendientes. Una invitación caducada se reemplaza por otra aleatoria; no se amplía la validez del token anterior.

El idioma Automático sigue Windows o el navegador; Español y English se guardan por separado en cada cliente. Las traducciones están centralizadas en shared/i18n.ts y shared/en.json, con claves de texto fuente reutilizables y parámetros. No se traducen nombres, rutas, hashes ni registros técnicos literales. Las notas de publicación mantienen el idioma del distribuidor.

La ventana de Actualizaciones tiene navegación propia. Ajustes generales contiene idioma, apariencia, carpeta, conexión automática y notificaciones. Interfaz, puerto, concurrencia, cuota, HTTPS y registros permanecen bajo Ajustes avanzados.

Autor: Álvaro C. Gualda · GitHub: [acoro1](https://github.com/acoro1). Se conservan las licencias y créditos de terceros.
