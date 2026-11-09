# Trabajo pendiente para completar WinDrop

Estas tareas pertenecen a una sola aplicación, no a prototipos independientes.

- [x] Crear app Windows con interfaz, selección de archivos y comandos Rust.
- [x] Diagnóstico básico de adaptadores mediante PowerShell, sin privilegios.
- [x] Impedir que la interfaz simule envíos o dispositivos inexistentes.
- [ ] Integrar backend AWDL real con transferencia de tramas 802.11 bidireccional usando controladores Windows.
- [ ] Determinar capacidad por controlador (captura, inyección, canales, ACK, BLE) con pruebas en hardware.
- [ ] Integrar IPv6 AWDL y descubrimiento mDNS/BLE.
- [ ] Integrar protocolo AirDrop, confirmación de recepción, seguridad TLS y formatos de archivo.
- [ ] Manejar envíos/recepciones reales, progreso, cancelación y limpieza.
- [ ] Pruebas Windows + iPhone/iPad/Mac y matriz pública de compatibilidad.
- [ ] Instalador firmado, actualizaciones, traducciones, auditoría de seguridad.

**Bloqueador principal:** falta una vía validada para transmitir/recibir AWDL con adaptadores Wi-Fi comerciales en Windows sin hardware adicional.
