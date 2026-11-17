# WinDrop 1.0.0-rc.3 — evaluación / evaluation

## Español

Se demostró que la regla anterior permitía el ejecutable debug y no el programa
instalado. Se creó y verificó una regla específica para la instalación real:
solo Private, ejecutable exacto, TCP 29876, dirección e interfaz locales y subred
privada. La aplicación ofrece revisar y autorizar el permiso mediante UAC,
detectar reglas incorrectas y retirar sus propios permisos. No cambia perfiles
ni desactiva protecciones. La retirada/recreación elevada aún requiere completar
su prueba UAC.

El instalador y el ejecutable instalado pasaron pruebas de recursos empaquetados,
QR/LAN local, idiomas, preferencias, archivos >2 GiB, lotes, ZIP, SHA-256 y
cancelación. **Falta evidencia desde otro dispositivo y Safari físico**; no se
declara resuelto el acceso externo ni se publica una versión estable.

Una actualización Tauri firmada A → B pasó realmente en una instalación
independiente, con rechazo de paquetes/firmas/versiones manipulados. El
actualizador de producción sigue **deshabilitado**: faltan una fuente anónima
autorizada y custodia recuperable de la clave. El repositorio permanece privado.
Este instalador no tiene firma Authenticode. Consulte FINAL-REPORT.md y el
SHA-256 adjunto; no desactive SmartScreen ni Windows Defender.

Uso: instalar → abrir → autorizar HTTP local si corresponde → revisar/autorizar
el permiso de red → escanear QR → comparar código y aprobar → transferir.
HTTP no cifra los archivos; use HTTPS confiable para material sensible.

## English

The previous rule allowed only the debug executable. The installed application
now has a verified exact-path permission restricted to Private, TCP 29876,
local address/interface and private subnet. WinDrop shows the precise scope,
requires consent/UAC, detects mismatched permissions and offers owned-rule
removal. Elevated removal/recreation still needs its UAC test completed.

The actual installed NSIS payload passed embedded-resource, local LAN/QR,
language/preferences, >2 GiB, batch, ZIP, SHA-256 and cancellation checks.
**External-device and physical Safari acceptance remain pending.** This is an
evaluation prerelease and does not claim the phone connection is resolved.

A real signed Tauri A → B upgrade passed in a separate test installation,
including package/signature/version-tamper rejection. Production updating stays
**disabled** pending approved anonymous distribution and recoverable signing-key
custody. Source remains private. This installer has no Authenticode signature.
Use the attached SHA-256 and final report; keep Windows protections enabled.

Usage: install → open → consent to local HTTP when applicable → review/authorize
network permission → scan QR → compare and approve → transfer. HTTP is not
encrypted; sensitive files require already-trusted HTTPS.

Author: Álvaro C. Gualda · [acoro1](https://github.com/acoro1).
