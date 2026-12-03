# Aprovisionar un piloto HTTPS

## DNS e infraestructura

1. Asigna un dominio del proyecto que puedas administrar. En este ejemplo, `example.net` representa ese dominio. Delega `devices.example.net` a un DNS autoritativo con actualizaciones RFC2136. El control usa `enroll.example.net` con su propio certificado público y HTTPS en 443.
2. Crea dos claves TSIG y limita sus ACL a la zona del piloto. La clave A puede escribir solo A de dispositivos; la de Certbot puede escribir solo TXT de validación. Configura límites de zona o nombres en el servidor DNS. Guarda ambas en archivos de solo lectura para la cuenta de servicio. Nada de ello va al cliente Windows. El certificado de cada dispositivo se valida con el TXT de `_acme-challenge.<id>.devices.example.net`.
3. Usa el A público RFC1918 únicamente donde los resolvers lo permiten. En una red administrada, configura una zona interna para devolver el mismo A desde el DNS de la LAN. En ese caso apunta el actualizador A al primario interno y el TXT al primario público. Comprueba desde Windows e iPhone que el nombre sale por el resolver previsto y que la red permite tráfico entre clientes. El servicio no publica AAAA. Conserva el firewall del equipo y el puerto habitual de Direct.
4. Prepara una cuenta de servicio de servidor con Python, Certbot y el plugin `certbot-dns-rfc2136`, y `nsupdate`. Instala las dependencias de `tools/https-broker/requirements.txt` en un entorno dedicado. Protege la base, configuración ACME, registros de Certbot y directorios de trabajo. Configura un solo proceso broker detrás del proxy HTTPS. El proxy debe limitar concurrencia/tasa, permitir solo `POST /v1/direct`, acotar el cuerpo a 8 KiB, reenviar Content-Length y Authorization sin registrarlos y tolerar hasta 145 s de emisión. El backend escucha solo en `127.0.0.1:8787`.

Ejemplo de ubicación Nginx dentro del host TLS dedicado. Declara
`limit_req_zone $binary_remote_addr zone=windrop_enroll:10m rate=12r/m;` en el contexto `http`.

```nginx
location = /v1/direct {
    limit_except POST { deny all; }
    limit_req zone=windrop_enroll burst=4 nodelay;
    client_max_body_size 8k;
    access_log off;
    proxy_request_buffering on;
    proxy_http_version 1.0;
    proxy_read_timeout 140s;
    proxy_pass http://127.0.0.1:8787;
}
location / { return 404; }
```

## Servicio y alta

Define estas variables **en el servidor**. Usa rutas absolutas y credenciales reales solo en los archivos reservados.

| Variable | Valor |
| --- | --- |
| `WINDROP_DEVICE_ZONE` | `devices.example.net` sin punto final |
| `WINDROP_A_DNS_SERVER`, `WINDROP_NSUPDATE`, `WINDROP_A_TSIG` | IPv4/IPv6 del primario que recibe los A, ruta a nsupdate, ruta al archivo TSIG para A |
| `WINDROP_TXT_CREDENTIALS` | Archivo del plugin RFC2136 de Certbot, con primario público y TSIG TXT |
| `WINDROP_CERTBOT`, `WINDROP_ACME_EMAIL` | Ruta al Certbot instalado y correo del operador ACME |
| `WINDROP_ACME_CONFIG`, `WINDROP_ACME_WORK`, `WINDROP_ACME_LOGS` | Tres directorios privados preparados para Certbot |
| `WINDROP_ACME_DIRECTORY` | Primero `https://acme-staging-v02.api.letsencrypt.org/directory` para comprobar TXT, CSRs y emisión del servidor. Después `https://acme-v02.api.letsencrypt.org/directory` en la instancia o base del piloto público |
| `WINDROP_DNS_PROPAGATION` | Espera de propagación TXT, 30 segundos si se omite |

```sh
umask 077
python tools/https-broker/broker.py --db /var/lib/windrop/issuer.sqlite --adapter '["/srv/windrop/venv/bin/python","/srv/windrop/tools/https-broker/certbot_adapter.py"]' serve --port 8787
python tools/https-broker/broker.py --db /var/lib/windrop/issuer.sqlite register https://enroll.example.net/v1/direct devices.example.net /var/lib/windrop/one-device.json
```

Certbot staging emite cadenas de ensayo fuera de la confianza pública, que Windows WinDrop y Safari deben rechazar. Usa una instalación de ensayo y una base distinta al cambiar a producción. Para un piloto reproducible, registra una identidad nueva en producción y entrega el JSON por un canal administrativo seguro a la cuenta Windows que ejecutará WinDrop. Suprime las copias temporales tras confirmar el alta. El JSON contiene una credencial y requiere la misma protección que un secreto. La clave TLS se genera después en Windows.

```powershell
Start-Process -FilePath 'C:\path\to\winDrop-https\windrop.exe' -WindowStyle Hidden -ArgumentList '--enroll-https "C:\secure\one-device.json"' -PassThru -Wait
```

Ejecuta el alta con WinDrop cerrado, en el perfil Windows de la instalación piloto. Al volver a abrirlo, Direct empieza automáticamente en una red privada si está habilitada la conexión automática. El usuario final no introduce nombre, IP, puerto ni certificados. La distribución pública todavía necesita un canal de alta autenticado para ejecutar esta entrega sin intervención del operador por PC. Para borrar credenciales y certificados locales usa `windrop.exe --forget-https` con WinDrop cerrado. Para retirar el DNS y desactivar la credencial, ejecuta `broker.py` con el mismo `--db` y `--adapter`, seguido de `revoke <hostname>`, con el servicio detenido brevemente para excluir una operación en curso. Revoca también en la CA si hay compromiso y limita el acceso a copias de seguridad antiguas.

## Comprobación en iPhone/iPad

- En el PC, confirma que el DNS devuelve solo la IPv4 elegida. Prueba con `curl.exe --fail https://<nombre>:<puerto>/client.js` y conserva la validación normal.
- Con un iPhone o iPad conectado a la misma LAN, escanea el QR, confirma el nombre y verifica que Safari carga la página sin avisos. Aprueba la sesión y ejecuta la matriz en ambos sentidos con archivos sintéticos. Prueba desconectar Wi-Fi, pasar a otra red privada y renovar un certificado mientras se conserva una sesión activa.
- Usa una captura de diagnóstico de la LAN autorizada para confirmar TLS en el puerto de Direct y ausencia de HTTP de archivos. Guarda métricas, hashes y código de error sin tokens, URL completa del QR ni contenido personal.

[Certbot con CSR](https://eff-certbot.readthedocs.io/en/stable/using.html) · [Plugin Certbot RFC2136](https://certbot-dns-rfc2136.readthedocs.io/en/stable/)
