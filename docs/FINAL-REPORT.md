# WinDrop 1.0.0-rc.3 — informe verificable

Fecha: 2026-11-17. **Evaluación, no estable. El proyecto no se declara completamente terminado: Safari físico, acceso externo y actualizaciones de distribución siguen pendientes o bloqueados.** El informe rc.2 se conserva en [FINAL-REPORT-1.0.0-rc.2.md](FINAL-REPORT-1.0.0-rc.2.md).

## Estado de aceptación

| Categoría | Resultado |
| --- | --- |
| IMPLEMENTADO | Diagnóstico de permisos de producción, plan exacto, consentimiento/UAC, reparación sin duplicados, eliminación de reglas propias, limpieza opcional NSIS, estados de conexión veraces y errores bilingües. |
| VERIFICADO EN PRODUCCIÓN — local | Instalación registrada rc.3, ejecución sin administrador ni servidor de desarrollo, recursos móviles, LAN/QR desde este PC, permiso específico instalado, preferencias preservadas y transferencias entre procesos reales. |
| VERIFICADO — entorno controlado | Actualización oficial Tauri A → B entre dos instaladores firmados de un producto de prueba independiente, HTTPS, rechazo de manipulación y preferencias preservadas. No es el canal de producción. |
| PENDIENTE DE PRUEBA FÍSICA | Conexión desde otro dispositivo y Safari iPhone/iPad; no hubo evidencia de cliente remoto. Wi-Fi/Ethernet físicos alternados, Windows 10 y primer WebView2 requieren validación adicional. |
| PENDIENTE DE UAC | Eliminación/recreación real del permiso: la elevación no se completó dentro del plazo. La regla válida permanece intacta. No se contabiliza esa prueba como superada. |
| BLOQUEADO | Actualizador de producción: no existe fuente anónima autorizada ni custodia y recuperación demostradas de una clave de distribución. Controles desactivados, sin descarga insegura. |

## Instalación identificada y causa demostrada

Se partió de `master` limpio en `05ee50b`, coincidente con `origin/master`, versión 1.0.0-rc.2. El acceso directo del menú Inicio y el registro de desinstalación apuntaban a:

`C:\Users\amcor\Desktop\WinDrop\artifacts\install-smoke-f608c7d8f2d34b54935ec58b6f4e7ca6\windrop.exe`

El proceso inicial era PID **2436**, rc.2, sin elevación. No había proceso WinDrop debug falseando la prueba. Su servidor escuchaba en **192.168.1.130:29876**, adaptador físico **Wi-Fi**, perfil **Private**, subred **192.168.1.0/24**. Esta ruta es la instalación registrada real de este equipo, aunque esté dentro de artifacts; no se utilizó target/debug como sustituto.

La política activa tenía entrada bloqueada por defecto y solo una regla WinDrop para `src-tauri/target/debug/windrop.exe`: `WinDrop.Direct.Dev.TCP.29876`. **El ejecutable instalado carecía de permiso equivalente.** Es un defecto de configuración demostrado que diferencia desarrollo e instalación. No demuestra por sí solo la causa única de cada fallo observado en Safari ni registra un paquete físico del iPhone bloqueado.

Una regla de bloqueo general de otro usuario no se atribuye a WinDrop: el inspector comprueba SID/LocalUser y tipo de interfaz. Esa regla ajena permanece sin modificar. No se cambió el perfil de red ni se desactivó firewall/antivirus, no se instalaron raíces y no se abrieron puertos del router.

## Permiso de producción

Tras mostrar el alcance y solicitar elevación UAC, el ayudante terminó con código 0. La consulta posterior confirmó:

| Filtro | Valor verificado en este equipo |
| --- | --- |
| Nombre | `WinDrop.Consent.0F7D549FDB5B0BDD.TCP.29876` |
| Programa | Ejecutable instalado indicado arriba |
| Entrada | Allow, Enabled, TCP, puerto local 29876 |
| Perfil | Private exclusivamente |
| Dirección local | 192.168.1.130 |
| Direcciones remotas | 192.168.1.0/255.255.255.0 |
| Interfaz | Wi-Fi |
| Edge traversal | Block |
| Estado efectivo calculado | allowed; ninguna regla de bloqueo aplicable detectada |

La regla debug se conserva sin tocar. El código final obtiene la ruta mediante `current_exe`, usa el listener real y descubre perfil, interfaz y subred en cada ordenador; no contiene estas rutas personales ni IP fija. Muestra el alcance exacto, exige consentimiento y plan vigente, y eleva solo un script fijo. Reconoce permisos propios antiguos y nuevos. Las nuevas reglas usan `WinDrop.Managed.*`/grupo propio y se verifican antes de retirar reglas propias obsoletas del mismo ejecutable. Una ruta de instalación nueva exige un permiso nuevo y revisado; reglas de otros ejecutables se detectan pero no se reutilizan ni eliminan a ciegas.

Se verificaron desde la aplicación instalada: rechazo sin consentimiento, rechazo de plan alterado y reutilización idempotente sin duplicados. La retirada elevada no se aprobó/completó durante el plazo de prueba: no se declara verificada ni se supone una decisión del usuario. Se añadió una comprobación de vida/PID/ruta del solicitante para impedir que un aviso retrasado modifique reglas tras cerrar la aplicación que lo pidió. Pruebas puras comprueban este límite y la pertenencia de reglas.

La desinstalación interactiva ofrece retirar exclusivamente permisos propios tras confirmación y UAC; actualizaciones y desinstalación silenciosa los conservan. Esta integración está compilada, pero el recorrido interactivo completo de retirada queda pendiente.

## Release instalada, QR y cliente web

El instalador final rc.3 se aplicó a la instalación registrada. Se respaldaron sus binarios y se conservaron los hashes de tres JSON personales de configuración/historial. El servidor inicial se detuvo mediante la acción normal de la interfaz, que rechaza transferencias pendientes, antes de cerrar la aplicación para actualizarla.

Se verificaron arranque normal, versión rc.3, seis recursos del paquete, cliente servido desde Rust con Vite aislado, idiomas y persistencia. La comparación entre el ejecutable compilado y el instalado solo normaliza los tres bytes conocidos del marcador de tipo de bundle NSIS; el resto coincide byte por byte.

La selección automática eligió la interfaz física privada; sin consentimiento HTTP recordado no arrancó automáticamente. Tras consentimiento por red arrancó, HTTP por su IP LAN devolvió 200 para HTML/JS y el QR coincidió con el origen, IP, puerto e invitación temporal del servidor. La prueba ejercitó emparejamiento/aprobación, renovación con token nuevo y caducidad real. El servidor sigue enlazado a una IPv4 específica, no a todas las interfaces.

**HTTP 200 desde este PC no prueba entrada desde la LAN.** Las pruebas no observaron un cliente físico externo y no usaron un iPhone/iPad. Las peticiones de Node/Edge son clientes independientes en este Windows, no dispositivos remotos. No se declara solucionada la conectividad externa. Los mensajes distinguen servidor detenido/iniciándose, permiso necesario, política bloqueada, esperando y dispositivo aprobado; un servidor iniciado no se presenta como acceso móvil demostrado.

## Transferencias y experiencia

La batería completa se ejecutó contra el **ejecutable instalado final**, usando un perfil de validación aislado y clientes Node/Edge separados. No se escribieron archivos personales:

- Envío/recepción HTTP reales, QR, aprobación, recursos y SHA-256: superados.
- Archivo de **2.147.483.665 bytes**: descarga, bloques de subida y verificación del archivo recibido en disco superados, memoria acotada.
- Navegador real Edge: 20 archivos entrantes, ZIP de 20 originales, hashes de disco/ZIP guardado, progreso agregado y cancelación individual y de lote de 5: superados.
- WAV generado 24-bit/96 kHz y MP3 generado, bytes originales; sin conversión. Otros formatos/lotes se cubren como binarios en la integración de servidor Release.
- Tema claro/oscuro/automático, español/inglés/automático, cambio en vivo, persistencia, Ajustes generales/avanzados, Actualizaciones separadas, destino seguro, historial oculto, aviso único y expiración real del QR: superados.

Los lotes 2/5/10/20 en ambos sentidos pasaron además mediante el servidor de integración Rust compilado en Release con sockets y cliente Node reales: **90 comprobaciones**, SHA-256, archivo vacío, reanudación por prefijo, bloque duplicado rechazado, prevención de sobrescritura, limpieza temporal y cancelación sin afectar a otros archivos. Host malicioso/cross-origin recibieron 403; acceso sin sesión/sesión falsificada, 401. Ese servidor complementa las pruebas instaladas, no las sustituye. No se afirma Safari por usar un viewport móvil de Chromium. Las capturas actualizadas son reales de WebView2/Edge y ocultan el destino personal.

## Actualizador y claves

Se usa el plugin oficial Tauri, HTTPS obligatorio incluso en redirecciones y firmas vinculadas a la versión. La comprobación automática es asíncrona y la instalación exige consentimiento, rechaza transferencias no terminales y conserva ajustes. Se distinguen errores de firma, descarga y transferencia activa.

**A → B realmente superado:** A `1.0.0-rc.3.test.1`, B `1.0.0-rc.3.test.2`, producto/identificador/ejecutable e instalación independientes. Se generó una identidad desechable mediante el firmador oficial, fuera del repositorio en una carpeta con ACL restringida; contraseña aleatoria protegida con DPAPI. No es una clave de distribución recuperable. HTTPS de loopback utilizó una CA de prueba fijada únicamente al binario de validación, sin instalar certificados raíz en Windows. El build predeterminado de producción no contiene esa excepción.

Eventos observados: A detectó B; una transferencia pendiente impidió instalar antes de descargar; paquete manipulado, firma inválida y versión firmada distinta fueron rechazados manteniendo A; B válido se descargó, verificó e instaló; versión B, preferencias y Direct se comprobaron después. La instalación principal no se modificó durante esta prueba. Evidencia local: `artifacts/updater-validation/result.json`.

**Producción BLOQUEADA:** el repositorio `acoro1/WinDrop` permanece privado; una petición anónima al instalador privado devuelve 404. No se incrusta PAT ni otra credencial. La propuesta de repositorio público separado de binarios requiere autorización expresa y no se ha publicado. No se ha establecido respaldo externo/vault recuperable de la clave de producción, por lo que no se generó/activó esa identidad. La configuración base mantiene clave pública/endpoints vacíos y artifacts de actualización desactivados. La interfaz informa la indisponibilidad y no ofrece botones falsamente operativos. Véanse [UPDATE-DISTRIBUTION.md](UPDATE-DISTRIBUTION.md) y [UPDATES.md](UPDATES.md).

## Pruebas y auditoría

- Cargo check, fmt --check, clippy --all-targets con -D warnings: superados.
- Cargo test predeterminado: **42** superados. Variante Native experimental: **48** superados; Native sigue experimental y Direct no necesita Npcap.
- TypeScript, compilación frontend, recursos móviles generados y compilación Tauri Release/NSIS: superados.
- Pruebas unitarias UI: **10** superadas. Política firewall sin mutaciones: **14** superadas.
- UI/integración/seguridad Release e instalada: resultados anteriores; no se usa npm run dev como aceptación.
- npm audit: **0 vulnerabilidades**. Auditoría Rust: ninguna vulnerabilidad en dependencias de producción enviadas; aviso crypto-bigint pertenece a ruta no enviada. chrono/rustls-pemfile conservan avisos de falta de mantenimiento; glib/proc-macro-error no enviados.
- Inventario: **339 paquetes, 599 textos de licencia, ninguna licencia ausente**; se conservan LICENSE/créditos obligatorios. Revisión de secretos/ficheros grandes e historial sin coincidencias conocidas; no sustituye una auditoría completa.

## Entregables y publicación

| Elemento | Resultado |
| --- | --- |
| Versión | 1.0.0-rc.3 coherente en npm/Cargo/Tauri y aplicación instalada |
| Instalador local | `C:\Users\amcor\Desktop\Windrop\artifacts\WinDrop_1.0.0-rc.3_x64-setup.exe` |
| Salida NSIS | `src-tauri/target/release/bundle/nsis/WinDrop_1.0.0-rc.3_x64-setup.exe` |
| SHA-256 | `66AF5F840A17C3CF35EB3835241E76B08ABB24AD3CE15B5690EE731C91BEDBFE` |
| Authenticode | NotSigned; no certificado de editor válido, no se presenta como firmado |
| Firma actualizador producción | No activada; firmas A/B solo para validación independiente |
| Código validado | `bf6db6759a1cf624372a16314f376262aa33fd61`, push normal a master y tag anotado `v1.0.0-rc.3` |
| CI Windows | [44130424185](https://github.com/acoro1/WinDrop/actions/runs/44130424185): SUCCESS, Windows Server 2022, 14 min 28 s; incluye NSIS y pruebas reales de producción |
| GitHub Release | [Prerelease privada v1.0.0-rc.3](https://github.com/acoro1/WinDrop/releases/tag/v1.0.0-rc.3), publicada 2026-11-17 20:50:45 UTC; cinco archivos, no estable |
| Commit del informe | Resolver con `git log -1 --format=%H -- docs/FINAL-REPORT.md`; un commit no puede incluir literalmente su propio hash |
| Autor | Álvaro C. Gualda · [acoro1](https://github.com/acoro1) |

Los cinco archivos se descargaron de nuevo con acceso autorizado tanto del borrador como de la prerelease publicada y sus SHA-256 coincidieron con los entregables locales. La API confirma que el repositorio sigue PRIVATE y la Release es prerelease, no borrador. El producto independiente de validación del actualizador se desinstaló después de guardar su resultado, sin alterar la instalación principal, datos personales ni firewall.

Al finalizar las pruebas locales se reabrió la instalación habitual sin opciones de depuración: PID **17268**, versión **1.0.0-rc.3**, listener **192.168.1.130:29876**, HTTP/JS **200** y cliente empaquetado de **66.379 bytes**. Se deja abierta para la prueba física. Esto sigue siendo una comprobación desde el propio Windows.

Evidencias locales ignoradas por Git: `artifacts/rc3-diagnostics/`, `artifacts/installed-validation-1.0.0-rc.3.json`, `artifacts/rc2-validation-40296ee52a1f4a68b83838fa280a4601/result.json`, `artifacts/updater-validation/result.json`. Sus nombres históricos no cambian el ejecutable instalado rc.3 efectivamente comprobado. No se publican tokens QR, cookies, claves ni configuración personal.

## Intervención pendiente y riesgos residuales

1. Abrir la instalación normal, comprobar que Direct está iniciado, revisar permiso de red, escanear un QR vigente desde Safari físico en la misma LAN, comparar/aprobar y transferir en ambos sentidos. Registrar IP remota, respuesta y hash sin publicar secretos. Si no llega TCP, revisar aislamiento Wi-Fi/router o política efectiva sin debilitar protecciones.
2. Completar prueba UAC de retirar/recrear exclusivamente el permiso mostrado. No es necesario retirar una regla válida para usar Direct.
3. Autorizar o elegir distribución anónima de artefactos y acordar vault/respaldo protegido; generar y recuperar una clave de producción mediante herramientas oficiales; verificar fuente sin credenciales y repetir A → B con la identidad/canal reales antes de anunciar autoactualizaciones operativas.
4. HTTP local sigue sin cifrar y requiere consentimiento; emparejamiento y hashes no impiden un intermediario HTTP activo. HTTPS necesita certificado ya confiable para el nombre/IP. Instalador unsigned y primer bootstrap WebView2 siguen con límites documentados.

No se apagó, reinició, suspendió ni cerró el equipo o VS Code; no se cambió la visibilidad del repositorio ni seguridad general de Windows.
