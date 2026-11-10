# WinDrop Direct

Direct es el modo principal de WinDrop 0.5.0. Usa un servidor Rust integrado en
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

1. Ejecutar una sola instancia de `npm run dev`. Direct aparece por defecto.
2. Elegir la IP de la Wi-Fi/Ethernet privada y el puerto (0 asigna uno libre).
   No elegir loopback para conectar un teléfono ni una interfaz de VirtualBox.
3. Configurar HTTPS, o confirmar expresamente HTTP en una red de confianza.
   Iniciar Direct y escanear el QR. PC y teléfono deben poder comunicarse en la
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
32 peticiones simultáneas. Cada petición tiene plazo de 90 segundos; los bloques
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

Resultados locales: 33/33 pruebas Rust; check, Clippy sin warnings, formato y
compilación TypeScript/Vite correctos. Integración Node ↔ Tauri real correcta con
2.147.483.665 bytes en cada dirección, SHA-256 y memoria de archivo acotada. QR
visible decodificado. Edge a 390×844 sin desbordamiento ni excepciones JavaScript:
descarga a disco, subida desde selector, verificación del archivo guardado y
previsualización/decodificación de un MP3 de silencio. Se usó WAV PCM 24 bits/
96 kHz y MP3 generado para pruebas. Las conexiones a la IP LAN son entre
procesos del mismo PC, no una prueba con un segundo dispositivo físico.
