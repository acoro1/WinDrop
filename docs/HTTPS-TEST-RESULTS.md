# Validación HTTPS de WinDrop Direct

## Alcance e instalación

La candidata HTTPS se compila aparte desde `security/professional-distribution`. La instalación funcional rc.4 queda como referencia. Las pruebas usan el perfil temporal de WinDrop y un servidor de integración loopback compilado en Release que comparte el router y transporte Rust de Direct. La confianza de laboratorio del servidor de integración está limitada a `integration-harness`. El ejecutable de escritorio se compila con las características predeterminadas. No se instala una CA en Windows ni se necesita cambiar el firewall.

El ejecutable separado está en `artifacts/https-release/windrop.exe`. SHA-256 `fcf94ef6fff92e7c4249aea6dfbbdb92e3ceb37488f2e43add33673e84893764`.

## Evidencia

- El ejecutable de escritorio Release arrancó con WebView2 y datos aislados. Con la cadena de laboratorio configurada en el modo normal rechazó la CA desconocida, sin listener ni QR y sin fallback. Al retirar esa configuración, Direct volvió a iniciar en HTTP con consentimiento explícito.
- Pasaron 47 pruebas Rust con el módulo de integración habilitado y Clippy. Incluyen cadena y nombre incorrectos, vencimiento, certificado manipulado, clave que no corresponde, persistencia y manipulación DPAPI, retirada del QR por DNS/caducidad, expiración de sesión, cancelación y reanudación.
- Pasaron tres pruebas del broker con una CA y un adaptador DNS de laboratorio. Cubren HTTPS del control con rechazo de CA desconocida, autorización, CSR de nombre exacto, rechazo de nombres ajenos, wildcard o direcciones no privadas, persistencia de la cuota, cambio de dirección, renovación y desactivación de credencial.
- El servidor de integración Release negoció TLS 1.3 con validación de la cadena y del nombre. Rechazó el hostname incorrecto, HTTP en el mismo puerto, un Host ajeno por HTTPS y un QR ya consumido. En ambos sentidos pasaron los lotes 1/2/5/6/10/20 y un archivo de **2.147.483.665 bytes**. Se verificaron SHA-256, estados finales, cancelación, pérdida de una conexión TLS durante la subida, reanudación, archivo escrito y temporales. [Evidencia local](../artifacts/https-batch-integration.json).
- Firefox 159 rechazó inicialmente la raíz desconocida. Con la raíz importada solo en un perfil NSS temporal, cargó los recursos móviles, completó el emparejamiento, recibió una cookie `Secure` y `HttpOnly`, envió y recibió un archivo y verificó SHA-256. Las solicitudes de la página usaron el origen HTTPS. [Evidencia local](../artifacts/https-browser-result.json).
- RustSec no reportó vulnerabilidades en el grafo Windows predeterminado revisado. El aviso de `crypto-bigint` corresponde a Native experimental, fuera de esta distribución y de Direct HTTPS.

## Ejecución reproducible en Windows

Desde el repositorio, prepara un entorno Python aislado en `artifacts/https-tools/python` e instala allí `tools/https-broker/requirements.txt`. Elige una carpeta nueva e ignorada para el material de prueba. Estas claves son desechables.

```powershell
$env:PYTHONPATH = (Resolve-Path artifacts/https-tools/python).Path
$env:PYTHONDONTWRITEBYTECODE = '1'
$env:WINDROP_TEST_TLS_DIRECTORY = Join-Path (Get-Location) ('artifacts/https-test-' + [guid]::NewGuid())
python tools/https-broker/test_broker.py
python tools/https-broker/test_broker.py fixture $env:WINDROP_TEST_TLS_DIRECTORY
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib --features integration-harness
npm run build -- --ci --no-bundle --no-sign
$env:WINDROP_HTTPS_DESKTOP = (Resolve-Path src-tauri/target/release/windrop.exe).Path
node scripts/https-desktop-validation.mjs
cargo build --locked --release --manifest-path src-tauri/Cargo.toml --features integration-harness --bin windrop-direct-test-server
$env:WINDROP_TEST_SERVER = (Resolve-Path src-tauri/target/release/windrop-direct-test-server.exe).Path
$env:NODE_EXTRA_CA_CERTS = Join-Path $env:WINDROP_TEST_TLS_DIRECTORY 'ca.pem'
$env:WINDROP_TEST_TLS_LARGE = '1'
node scripts/batch-integration.mjs
```

Para Firefox, instala Playwright en `artifacts/https-tools` y descarga su Firefox dentro de `artifacts/https-tools/browsers`. Conserva `WINDROP_TEST_SERVER` y `WINDROP_TEST_TLS_DIRECTORY`. El script prueba primero el rechazo y luego carga la CA en la base NSS de un perfil nuevo descartable. El ayudante usa las bibliotecas NSS del Firefox descargado y no toca los almacenes de Windows:

```powershell
npm install --prefix artifacts/https-tools playwright@1.65.2
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path (Get-Location) 'artifacts/https-tools/browsers'
node artifacts/https-tools/node_modules/playwright/cli.js install firefox
node scripts/https-browser-integration.mjs
```

## Pendiente en dispositivos reales

Faltan un dominio, la delegación pública TXT y el primario A autorizados, el servicio de control con certificado público y un alta de piloto. La integración Certbot/RFC2136 está preparada y queda por ejecutar primero con staging y luego con la CA pública. Safari debe validar su propio DNS y la cadena sin excepciones. El ensayo físico incluye ambos sentidos, cambio de interfaz, expiración/renovación y captura TLS. La compatibilidad con Safari no queda demostrada por Firefox ni por el WebView de Windows. [Procedimiento del piloto](HTTPS-SETUP.md).
