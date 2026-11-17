# WinDrop 1.0.0-rc.2 — informe de ingeniería

Fecha: 2026-11-17. **Versión de evaluación, no estable. La conectividad física con Safari sigue pendiente y no se declara resuelto el fallo observado en iPhone/iPad.**

## Identidad y entregables

| Elemento | Resultado |
| --- | --- |
| Estado inicial | master limpio en d124f94, coincidente con origin/master; repositorio existente conservado |
| Versión | 1.0.0-rc.2 en npm/lock, Cargo/lock, Tauri e interfaz |
| Autor | Álvaro C. Gualda · [acoro1](https://github.com/acoro1) |
| Repositorio | https://github.com/acoro1/WinDrop; PRIVATE confirmado por API autenticada; no se cambia visibilidad |
| Commit final | Resolver con `git log -1 --format=%H -- docs/FINAL-REPORT.md`; el hash de un commit no puede incluirse literalmente en el propio contenido que determina ese hash. El tag de publicación identifica el código entregado y el recibo posterior documenta la publicación sin reescribir el tag. |
| Código validado | 027c3b1d2d44c3430425a456b13d680a800d4d3f; push normal a origin/master, sin force push |
| CI Windows | [Ejecución 44100223725](https://github.com/acoro1/WinDrop/actions/runs/44100223725): SUCCESS; trabajo desktop completado en 13 min 3 s sobre Windows Server 2022 |
| Instalador | C:\Users\amcor\Desktop\Windrop\artifacts\WinDrop_1.0.0-rc.2_x64-setup.exe |
| Salida NSIS | src-tauri/target/release/bundle/nsis/WinDrop_1.0.0-rc.2_x64-setup.exe |
| SHA-256 | 71708C91CE39C2E216F186A12D2C22C39C611CAAD7AE8F3DE29364B30FDC97B6 |
| Authenticode | NotSigned; no se presenta como firmado |
| Actualizador | Deshabilitado: clave pública y endpoints vacíos; no se inventan claves ni firmas |
| Publicación | [Prerelease privada v1.0.0-rc.2](https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.2), publicada el 2026-11-17 a las 14:58:36 UTC; no es estable |

El informe anterior se conserva en [FINAL-REPORT-1.0.0-rc.1.md](FINAL-REPORT-1.0.0-rc.1.md). No se modifican LICENSE ni los avisos obligatorios de terceros. El inventario vuelve a encontrar 339 paquetes, 599 textos de licencia y ninguna licencia ausente. No se añaden dependencias de producción, certificados raíz, drivers ni Npcap obligatorio para Direct.

## Investigación de conectividad instalada

La instalación registrada de rc.1 se encontró en `artifacts/install-smoke-f608c7d8f2d34b54935ec58b6f4e7ca6/windrop.exe`, dentro del repositorio, no en target/debug. Su proceso estaba abierto sin un listener Direct activo. Una segunda instancia de diagnóstico de ese mismo ejecutable instalado permitió probar el servidor sin cerrar la instancia existente.

Resultados de rc.1 realmente ejecutados:

- Arranque del servidor en la IPv4 LAN física y puerto 29876: correcto.
- HTTP por la IP LAN desde este PC: 200 para HTML y /client.js; cliente web embebido presente, 21.866 bytes de JavaScript.
- QR correspondiente al origen y puerto realmente escuchados: correcto.
- Localhost: no escuchaba, coherente con el bind a una sola IPv4; no es un error ni se cambia a 0.0.0.0.
- La lista antigua colocaba primero una «Ethernet» de VirtualBox, luego la Wi-Fi física y loopback. No diferenciaba automáticamente una LAN apropiada.
- Dos peticiones del propio PC y ninguna petición de una IP externa en esa prueba. No hubo cliente Safari físico disponible durante la validación automatizada.
- Configuración existente: carpeta persistente, concurrencia 2, cuota 0, sin certificado ni nombre TLS. No se detecta pérdida de recursos del instalador en esta prueba.

**No hay una causa única demostrada del fallo físico de Safari.** Queda corregida la falta de recomendación automática y se facilita el permiso del ejecutable instalado. No se afirma que hubiera una regla debug antigua: la consulta no devolvió reglas WinDrop específicas, pero parte de la inspección de filtros denegó acceso. Las reglas de paquetes de Windows con Program=Any no prueban permiso para WinDrop. El filtrado efectivo de entrada, posibles políticas, aislamiento del router, permisos del cliente y Safari necesitan una prueba desde otro dispositivo.

Evidencia local sin publicar secretos: artifacts/rc1-connection-baseline.json y artifacts/rc1-network-diagnostics.json. Los tokens, cookies y fragmentos QR no se imprimen en esos informes.

## Cambios de conexión y seguridad

- Inventario de Windows con adaptadores activos, condición física, Wi-Fi/Ethernet, perfil Private, ruta predeterminada e identidad de red. Se recomiendan IPv4 RFC1918 físicas y privadas; VPN, virtuales, Bluetooth y loopback quedan fuera de la recomendación. Las interfaces de diagnóstico siguen seleccionables manualmente en avanzado.
- El usuario normal no introduce IP, máscara ni puerto. El botón espera a que termine la detección. Los controles avanzados y el puerto elegido se conservan.
- HTTP sigue exigiendo consentimiento informado, sin llamarlo cifrado. Se explica que la conexión automática recuerda la autorización para la identidad/dirección/adaptador privados actuales. Puede desactivarse en Ajustes. HTTPS mantiene validación de certificados y DNS.
- Revisión de cambios de red cada diez segundos. Se oculta un QR obsoleto y se muestra un aviso. Las operaciones sin terminar posponen la migración; el servidor no se reinicia silenciosamente durante una transferencia pendiente. Las transiciones se prueban con fixtures; no se desconectaron adaptadores físicos del PC.
- Las invitaciones caducadas se reemplazan con tokens nuevos. Se mantienen TTL de 120 segundos, consumo único, códigos de comparación, aprobación Windows, sesiones autenticadas y revocación.
- «Solucionar conexión» explica misma LAN, Ethernet/Wi-Fi, invitados, VPN, QR nuevo y permiso de Windows. La prueba desde Windows no se presenta como conectividad desde Safari.

El permiso de red es una operación separada: casilla explícita y UAC. El backend deriva el ejecutable de current_exe y la dirección/puerto del listener. Código fijo embebido comprueba otra vez propiedad del listener, perfil Private y subred RFC1918; crea una regla TCP para ejecutable, dirección/interfaz, puerto y subred exactos, con edge traversal bloqueado. No sobrescribe reglas existentes ni cambia perfiles, router o estado del firewall. La aplicación normal sigue sin elevación. Se probó el rechazo sin consentimiento; **no se ejecutó la concesión real ni se modificó el firewall**. Referencia de parámetros: [Microsoft New-NetFirewallRule](https://learn.microsoft.com/en-us/powershell/module/netsecurity/new-netfirewallrule).

Se conservan CSP/permisos Tauri, aislamiento de origen/Host/subred, límites, rate limiting, validación de solicitudes y rutas, temporales, prevención de sobrescritura, cancelación y SHA-256. Los diagnósticos técnicos literales conservan sus datos y nombres originales.

## Interfaz, idiomas y actualizaciones

- Pantalla principal centrada en conectar, enviar, recibir y transferencias activas. Historial y Ajustes tienen accesos propios; Actualizaciones tiene una vista lateral independiente con icono discreto.
- Ajustes generales: idioma, apariencia, carpeta actual, conexión automática y notificaciones. Avanzados cerrado inicialmente: interfaz manual, puerto, concurrencia, cuota, HTTPS, diagnóstico y registro, con explicaciones breves.
- Español, English y Automático centralizados en shared/i18n.ts y shared/en.json. Las claves reutilizables usan texto fuente y parámetros. No se duplican componentes. Cambio en vivo y almacenamiento por cliente; Automático sigue Windows/navegador. Nombres de archivo, rutas, hashes y registros técnicos no se traducen. Las notas de publicación conservan el idioma del distribuidor.
- Temas claro, oscuro y automático conservados; estados accesibles, teclado, Escape, foco y diseños compactos/responsive. La cabecera móvil permite ajuste de línea para los dos selectores. No se afirma una auditoría WCAG completa ni validación de lectores de pantalla.
- Pie «WinDrop · versión / by acoro1», enlace al autor y Acerca de con Álvaro C. Gualda. README y guía bilingüe actualizados, avisos de terceros intactos.
- Actualizaciones muestra versión, estado, notas y progreso cuando está configurado. Preferencia persistente de búsqueda automática, no bloqueante, intervalo de seis horas y throttling backend de quince minutos. Desactivarla evita la comprobación remota automática. Sin firmas configuradas se explica la indisponibilidad y se deshabilitan controles.
- Instalación de actualizaciones sigue exigiendo consentimiento, firma válida, HTTPS y ninguna operación pendiente/activa. No se ejecutan paquetes sin verificar. No se crea una clave ni se promete una actualización integrada funcional en esta entrega.

## Pruebas

Superadas sobre las fuentes actuales:

- cargo check; cargo test (39 pruebas por defecto y 45 con native-experimental); cargo clippy --all-targets -- -D warnings; cargo fmt --check.
- TypeScript, compilación frontend Vite y cliente móvil reproducible.
- 9 pruebas UI unitarias: lotes, progreso, temas, avisos, expiración, idiomas/preferencias y política de cambios de red.
- Integración independiente debug y Release: lotes 2/5/10/20 en ambos sentidos, 90 comprobaciones, SHA-256, archivo vacío, cancelación concurrente, reanudación, no-clobber y limpieza de temporales.
- Release WebView2: interfaz embebida con Vite bloqueado, versión consistente, actualizador deshabilitado y rechazo de instalación.
- Release experiencia: recomendación física privada real, idiomas en vivo/persistencia, Ajustes avanzados cerrado, Actualizaciones separado y permiso sin consentimiento rechazado.
- Release conexión automática: HTTP y JavaScript 200 desde la LAN del propio PC, QR de la IP de escucha, consentimiento HTTP exigido, autorización recordada para reconectar y token nuevo al reiniciar la conexión.
- Release UI real: temas, teclado/Escape, tamaños 760×570 y 1280×800, cambio seguro de carpeta, una notificación, historial, Native conservado y caducidad real de 120 segundos con rechazo del token anterior y sustitución automática.
- npm audit completo: cero vulnerabilidades. RustSec: crypto-bigint vulnerable fuera del grafo distribuido; advertencias de mantenimiento en chrono/rustls-pemfile y advertencias no distribuidas registradas en artifacts/audit-production.json. No se interpretan como garantía de invulnerabilidad.
- Revisión de patrones de secretos/tamaño: sin hallazgos, incluidos 304 blobs históricos; alcance limitado, no escaneo exhaustivo.

También superadas:

- Transferencias reales de **2.147.483.665 bytes** en ambos sentidos, SHA-256 y verificación del archivo recibido en disco; memoria acotada. Cliente móvil real en Edge: carga, descarga, vista previa, cancelación, temas e idiomas en vivo.
- Veinte subidas desde el navegador, ZIP con veinte originales, hashes de disco, verificación del ZIP guardado, progreso global, cancelación individual y cancelación global de cinco solicitudes.
- La batería detectó una referencia de red antigua que detenía un listener posterior de diagnóstico. Se corrigió la asociación con la dirección gestionada, se añadió una regresión y después pasó la batería de archivos grandes y navegador completa.
- Instalación NSIS rc.1 → rc.2 en la ruta registrada existente, después de cerrar normalmente la instancia sin listener activo. Binarios rc.1 guardados en C:/Users/amcor/Desktop/Windrop/artifacts/installed-rc1-backup-3c95aea670e145ab8cce55e2f4517c58. Seis recursos requeridos comprobados y herramienta de diagnóstico conservada. Tamaño del instalador: **4.493.910 bytes**.
- Ejecutable instalado comprobado contra Release: igualdad de todos los bytes excepto los tres del marcador esperado de Tauri BUNDLE_TYPE_VAR_UNK → NSS. El CLI restaura UNK en target/release tras empaquetar NSS; no se ignoran otras diferencias. El verificador inicial que exigía el mismo hash se corrigió para esta diferencia documentada, sin repetir ni forzar la instalación.
- Arranque instalado con el perfil WebView habitual y sin Vite; versión correcta, actualizador bloqueado, pruebas de idiomas/Ajustes, y Direct sirviendo HTML/JS por la LAN con consentimiento HTTP y reconexión automática. Estas últimas transferencias/QR son pruebas desde este PC, no desde Safari.
- Tres JSON personales conservaron sus hashes durante los procesos de validación. Las pruebas de transferencias utilizan perfil backend temporal. La comprobación instalada se repitió después de la recompilación final de textos de diagnóstico; el motor de transferencia ya validado no cambió.

Evidencia local: artifacts/rc2-validation-e208b772f7a949bb8737af966f8024a1/result.json, artifacts/direct-integration/result-large-loopback.json, artifacts/browser-batch-integration.json, artifacts/rc2-installation-upgrade.json, artifacts/rc2-installed-smoke.json y artifacts/rc2-auto-connection.json. Capturas actualizadas desde WebView2/Edge reales; no son capturas físicas de Safari.

Los procesos lanzados con --isolated-validation utilizan un perfil backend temporal y el mismo binario Release sin bypass de autenticación. Los hashes de los JSON personales se comparan al finalizar; no se restauran sobrescribiendo datos de una sesión del usuario.

## Pendientes y riesgos residuales

1. Safari físico en iPhone e iPad: abrir QR, comparar/aprobar, archivo individual y lotes/ZIP, guardar en Archivos, verificar hashes, suspender/reanudar y probar archivos grandes.
2. Permiso real con UAC: concesión, cancelación, política corporativa y acceso externo. No se autoriza ni se ejecuta durante esta tarea.
3. Cambio físico entre Wi-Fi y Ethernet y redes diferentes durante transferencias. Se prueba la política con fixtures, no una desconexión real del sistema.
4. Actualizador con claves válidas y actualización firmada real entre versiones; Authenticode; instalación inicial de WebView2 sin runtime previo; aceptación interactiva completa del asistente y Windows 10.
5. La recomendación de una interfaz física privada y el éxito HTTP local no demuestran que el móvil pueda llegar: VPN, aislamiento de clientes, segmentación y políticas pueden impedirlo. HTTP sigue siendo vulnerable a observación/manipulación en la LAN.

Para la aceptación manual: usar el instalador indicado, abrir WinDrop normalmente, autorizar HTTP solo en una red privada de confianza o configurar HTTPS confiable, revisar el permiso de red si hace falta, escanear desde Safari y registrar los resultados. No desactivar firewall ni abrir puertos del router. No se apaga ni reinicia Windows.

## Recibo de entrega

Instalación y validación local completadas. Código publicado mediante push normal en **027c3b1d2d44c3430425a456b13d680a800d4d3f**. El tag anotado **v1.0.0-rc.2** apunta a ese commit; no se ha movido ni reescrito. Este recibo posterior actualiza únicamente documentación.

CI **44100223725** terminó con SUCCESS para ese SHA: comprobaciones frontend/UI, formato/check/Clippy, Rust por defecto y Native experimental, lotes Release, auditorías, licencias, compilación NSIS, instalación/desinstalación y flujos reales de WebView2/Edge. El entorno alojado valida loopback y no constituye una prueba física de Wi-Fi, Ethernet ni Safari.

La [prerelease](https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.2) está publicada con isDraft=false e isPrerelease=true. Visibilidad PRIVATE confirmada de nuevo después de publicar. Se descargaron otra vez los cinco assets autenticados (instalador, SHA256SUMS.txt, inventario, avisos y licencias) y todos coinciden byte a byte con los locales. El instalador descargado conserva **4.493.910 bytes** y SHA-256 **71708C91CE39C2E216F186A12D2C22C39C611CAAD7AE8F3DE29364B30FDC97B6**. Recibos locales: artifacts/rc2-published-release.json y artifacts/rc2-release-verification.json.

No se ha publicado latest.json ni firma de actualizador, no se ha presentado Authenticode como válido y no se declara solucionada/verificada la conectividad física con Safari. No se modificaron reglas del firewall ni perfiles de red. Windows no se apagó ni reinició.
