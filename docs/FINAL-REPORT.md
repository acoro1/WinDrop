# WinDrop 1.0.0-rc.5 — evaluación de seguridad y distribución

Fecha de revisión 2026-12-03. Rama local `security/professional-distribution` a partir de `b6327a7`. rc.5 es un candidato local. rc.4 sigue siendo la instalación de referencia. El [informe de rc.3](https://github.com/acoro1/WinDrop/blob/b6327a7093e791b2d45ad6eede2f0e444eece256/docs/FINAL-REPORT.md) conserva la evidencia anterior.

## Instalación de referencia y conectividad

- El registro de desinstalación identifica WinDrop 1.0.0-rc.4. Su `windrop.exe` está en la ruta registrada bajo `artifacts/install-smoke-f608c7d8f2d34b54935ec58b6f4e7ca6/`. SHA-256 del EXE `6d6e2d0c0b952d53e44332da54e808880beb2ac2d21357ff966b9d6d58b8fc9d`.
- Se preservaron el instalador rc.4 y los anteriores. El SHA-256 de `artifacts/WinDrop_1.0.0-rc.4_x64-setup.exe` es `85f21eaa04a8bdbeb603d7ac75617e940de056f3f5efbabf55ee1c9866b8d04f`. Los cambios de trabajo de rc.4 ya existían al comenzar y quedaron respaldados localmente en `artifacts/rc4-source-baseline.patch`.
- El propietario confirmó en iPhone/iPad el escaneo QR, envíos en ambas direcciones, varias transferencias, recepción y finalización del progreso en rc.4. No se aportaron versiones de iOS, tamaños ni hashes para esa confirmación. [Matriz física](IPHONE-TEST.md).
- El firewall Private estaba habilitado con bloqueo de entrada por defecto, reglas locales permitidas y notificación al escuchar deshabilitada. Había dos excepciones TCP 29876 habilitadas y distintas para el EXE debug y el instalado. Ambas estaban limitadas al perfil Private, Wi-Fi, dirección local y subred IPv4 de esa interfaz, con Edge Traversal bloqueado. Las consultas fueron de solo lectura.
- GitHub confirmó repositorio público, MIT, sin marca de fork, con prereleases públicas rc.1–rc.3. Una descarga anónima del instalador rc.3 coincidió con el SHA-256 público `66af5f840a17c3cf35eb3835241e76b08abb24ad3ce15b5690ee731c91bedbfe`. [GitHub Releases](https://github.com/acoro1/WinDrop/releases).

## Cambios de rc.5

| Área | Estado |
| --- | --- |
| TLS | Direct valida cadena pública, vigencia, identidad SAN y clave antes de abrir el listener HTTPS y mostrar el QR. TLS 1.3 y 1.2. HTTP sigue disponible con el consentimiento existente. El dominio, certificados, DNS y renovación automática para un producto público siguen pendientes. Safari aplica sus propias comprobaciones. [HTTPS](TLS.md) |
| Firewall | El NSIS interactivo explica el permiso LAN. El primer uso comprueba la política y solicita consentimiento en el asistente de WinDrop si hace falta una regla. Una regla válida se reutiliza sin elevación. Los permisos ya autorizados para otras redes se conservan. La regla nueva se limita al EXE instalado, TCP, perfil Private, interfaz, dirección local y subred remota. El usuario puede retirarla explícitamente. El ayudante transmite el alcance como datos y comprime la solicitud elevada para evitar el límite de longitud de Windows. [Instalación](INSTALLATION.md) |
| Authenticode | Existe un flujo opcional de SignPath, sin permisos para publicar releases, y la alternativa de firma durante el empaquetado con Tauri y SignTool. El ejecutable y el NSIS local son `NotSigned`. La prueba positiva de editor, cadena, marca de tiempo y manipulación requiere un proveedor real. SignPath e identidad pendientes de aprobación. SmartScreen puede avisar hasta adquirir reputación. [Firma](SIGNING.md) |
| Actualizaciones | La descarga pública anónima es viable. El actualizador permanece desactivado sin manifiesto firmado público ni custodia y recuperación de la clave de producción verificadas. Se conserva la firma obligatoria de Tauri y el bloqueo de instalación durante transferencias. El A → B anterior usó una identidad y un producto desechables en loopback. [Distribución](UPDATE-DISTRIBUTION.md) |

## Auditoría de distribución

- Se revisaron las rutas de archivos, cuotas, límites, escritura temporal sin sobrescritura, SHA-256, aislamiento de la sesión, QR de dos minutos y de un uso, validación Host/Origin/Subred y separación entre navegador LAN e IPC Tauri. La autenticación no aporta confidencialidad a HTTP.
- Las comprobaciones de credenciales revisan los archivos de trabajo publicables y los blobs de Git alcanzables. Las reglas de detección cubren formatos conocidos y no sustituyen una auditoría de todo posible secreto. Las bitácoras locales, el historial y los diagnósticos pueden contener IP, nombres o rutas. Los informes históricos publicados ya incluían rutas del entorno de prueba. Se conservó el historial de Git y se retiró la subida automática de registros de ejecución en bruto como artefactos de Actions.
- RustSec señaló `url` y `cookie` en la revisión inicial. Se actualizó a `url 2.5.9`, `cookie 0.18.3` y se retiró la versión yanked de `pin-project-lite` mediante el salto a 0.2.19. `npm audit` reportó cero vulnerabilidades y RustSec reportó cero vulnerabilidades en el grafo Windows de distribución predeterminado. Quedan avisos de mantenimiento en `chrono` y `rustls-pemfile`. El aviso de `crypto-bigint` permanece en el camino experimental excluido. El inventario tuvo 339 paquetes y no reportó textos de licencia ausentes. [RustSec url](https://rustsec.org/advisories/RUSTSEC-2026-0592.html) · [RustSec cookie](https://rustsec.org/advisories/RUSTSEC-2026-0594.html)
- El primer binario generado incluyó rutas absolutas del perfil de compilación. Se añadió el remapeo de rutas del compilador al build Release y el escaneo de los binarios para detectar rutas y patrones de credenciales antes de distribuirlos. El escaneo de un instalador comprimido complementa la revisión de su ejecutable extraído.
- Los flujos de CI fijan referencias de acciones, evitan credenciales persistentes de checkout y reservan secretos y permisos de escritura al trabajo que genera un borrador protegido. SignPath se limita a refs y artefactos revisados. La aprobación y custodia externas aún requieren configuración por el propietario.

## Resultados de pruebas locales

| Comprobación | Resultado |
| --- | --- |
| Rust y UI | 44 pruebas Rust predeterminadas, 50 con la opción experimental, 12 pruebas UI, Clippy y comprobación de cliente generado. Incluyen caducidad, aislamiento de origen, autenticación, verificación SHA-256, reintentos, cancelación y bloqueo de actualizaciones durante transferencias. El ensayo TLS en socket validó una cadena de laboratorio, rechazó nombre incorrecto, certificado caducado o clave distinta, y comprobó que la configuración normal rechaza un certificado no confiable antes de anunciar el QR. |
| Instalación final de rc.5 | NSIS silencioso desde una sesión sin elevar, con nombre y registro independientes para proteger rc.4. El SHA-256 del ejecutable instalado coincide byte a byte con el ejecutable final. Inicio real con WebView2 y Vite bloqueado, seis archivos de instalación y dos accesos directos. Desinstalación silenciosa, tres archivos de preferencias/historial y el archivo centinela preservados. |
| HTTP desde la compilación Release instalada | WebView2 y Edge en loopback. Caducidad real del QR a los dos minutos, persistencia de tema, cambio seguro de destino y conservación de la configuración. Transferencia de 2.147.483.665 bytes en cada sentido, con SHA-256 y comprobación de archivo en disco. |
| Lotes desde la compilación Release instalada | Entradas 1/2/5/6/10/20, solapamiento, respuestas atrasadas y perdidas, contadores finales, fallo de hash, cancelación individual y por lote, salida ZIP con 20 originales y verificación del ZIP guardado. |
| Matriz bidireccional del transporte | El servidor Rust de prueba y un cliente HTTP independiente completaron 105 comprobaciones, incluidos lotes 1/2/5/6/10/20 en ambos sentidos, SHA-256, reintento tras interrupción e integridad del prefijo de reanudación. Es una comprobación adicional a la de Edge instalado. |
| Firewall y firma | Pasaron las comprobaciones de alcance, propiedad y ciclo de vida sin cambiar reglas. El cargador comprimido se verificó con un proceso hijo de prueba y sin elevación. SignTool rechazó el NSIS local sin firma. |

## Artefactos locales de rc.5

| Archivo | SHA-256 |
| --- | --- |
| [Instalador NSIS x64](../artifacts/rc5/WinDrop_1.0.0-rc.5_x64-setup.exe) | `865c475798fa6b5c52e029540247103fa8e2830707f3cc84d9b4c6d1cdb8e7f6` |
| [Ejecutable de la distribución](../artifacts/rc5/windrop.exe) | `4fb4b0cdc629a34edf6b6a5cf5f77e9e68d7648611681e0cc1d32b5065442c55` |

La carpeta `artifacts/rc5/` conserva las sumas y los avisos de licencia. El
ejecutable y el instalador finales superaron la detección de rutas privadas del
entorno de compilación y patrones de credenciales. Son archivos de evaluación
local sin firma Authenticode. La instalación de referencia rc.4 permanece en
su ubicación anterior, con el mismo SHA-256 y sus reglas de firewall vigentes.
La suite Release se repitió sobre el ejecutable final de la tabla, instalado
por el NSIS de prueba. Los resultados locales están en
`artifacts/rc5/isolated-installation-result.json` y
`artifacts/rc5/installed-production-result.json`.

## Aceptación pendiente

- HTTPS físico con iPhone e iPad, cadena pública, validación en Safari y navegadores Windows, ausencia de alertas TLS, captura del cifrado en la LAN y repetición bidireccional de la matriz de transferencias bajo TLS.
- Instalación interactiva en Windows limpio, bootstrap inicial de WebView2, elevación real tras consentimiento, rechazo de UAC, retirada autorizada y reinicio posterior de la aplicación con el permiso existente. La instalación silenciosa de laboratorio no comprueba estas pantallas.
- Firma Authenticode real con editor y marca de tiempo válidos, cadena de confianza Windows y rechazo del binario manipulado. Prueba A → B instalada con manifiesto y paquetes públicos firmados. Validar pérdida de Internet y recuperación de la clave de producción antes de activar el canal.
