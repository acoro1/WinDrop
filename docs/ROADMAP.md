# Trabajo pendiente para completar WinDrop

Estas tareas pertenecen a una sola aplicación, no a prototipos independientes.

- [x] Crear app Windows con interfaz, selección de archivos y comandos Rust.
- [x] Diagnóstico básico de adaptadores mediante PowerShell, sin privilegios.
- [x] Impedir que la interfaz simule envíos o dispositivos inexistentes.
- [x] Conservar el estado original en Git antes de modificarlo.
- [x] Compilar y consultar Native Wi-Fi directamente en Windows.
- [x] Corregir captura Npcap inactiva: lectura no bloqueante, errores y cancelación.
- [x] Integrar el núcleo portátil AWDL de Owly fijado por SHA.
- [x] Analizar Radiotap/FCS, AWDL/TLV, IPv6 y mDNS en captura pasiva.
- [x] Integrar motor TLS/HTTP y formatos de archivo de Owly, independiente de radio.
- [x] Probar envío/recepción con sockets TLS IPv6 locales y consentimiento explícito.
- [x] Probar rechazo, cancelación y colisiones de nombre sin sobrescritura.
- [x] Selección por arrastre con validación de archivos y metadatos nativos.
- [x] Ejecutar y comprobar WinDrop mediante `npm run dev`, sin generar instaladores.
- [x] Integrar ejecutor portátil `Air`/`Netif` y probar descubrimiento e IPv6 entre nodos en memoria.
- [x] Sesiones pasivas con inicio/parada, estados separados y exportación JSON nativa comprobada.
- [x] Procedimiento de prueba con iPhone integrado, sin inferir incompatibilidad por ausencia de actividad.
- [ ] Integrar backend AWDL real con transferencia de tramas 802.11 bidireccional usando controladores Windows.
- [ ] Determinar capacidad por controlador (captura, inyección, canales, ACK, BLE) con pruebas en hardware.
- [ ] Conectar el nodo AWDL, sus acciones y temporizadores a una radio TX/RX real.
- [ ] Habilitar un enlace IPv6 AWDL y descubrimiento mDNS/BLE activo en Windows.
- [ ] Conectar el motor AirDrop a ese enlace y verificarlo con Apple.
- [ ] Manejar desde la UI solicitudes, progreso, cancelación, historial y configuración persistentes.
- [ ] Verificar Contacts Only y autenticación de identidad compatible; no prometerlo por usar TLS.
- [ ] Pruebas Windows + iPhone/iPad/Mac y matriz pública de compatibilidad.
- [ ] Instalador firmado, actualizaciones, traducciones, auditoría de seguridad.

**Bloqueador principal:** falta una vía validada para transmitir/recibir AWDL con adaptadores Wi-Fi comerciales en Windows sin hardware adicional.

La evidencia de la Intel 9462, los límites de la integración y las pruebas
reproducibles se mantienen en [STATUS.md](STATUS.md).
