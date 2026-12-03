//! Device enrollment and certificate lifecycle for the LAN HTTPS listener.
use super::{now, tls, PAIR_TTL};
use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    io::Write,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::Duration,
};
use zeroize::Zeroizing;

const ENROLLMENT: &str = "direct-enrollment.dpapi";
const CERTIFICATES: &str = "direct-certificates.dpapi";
const MAX_RESPONSE: usize = 32 * 1024;
const RENEW_BEFORE: u64 = 14 * 86400;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Enrollment {
    endpoint: String,
    hostname: String,
    token: Zeroizing<String>,
}

#[derive(Default, Deserialize, Serialize)]
struct Certificates {
    active: Option<Installed>,
    pending: Option<Pending>,
}

#[derive(Deserialize, Serialize)]
struct Installed {
    certificate: String,
    key: Zeroizing<String>,
}

#[derive(Deserialize, Serialize)]
struct Pending {
    csr: String,
    key: Zeroizing<String>,
}

#[derive(Deserialize)]
struct Reply {
    certificate: Option<String>,
}

pub(super) struct Managed {
    directory: PathBuf,
    enrollment: Enrollment,
}

impl Enrollment {
    fn validate(&self) -> Result<(), String> {
        let u = reqwest::Url::parse(&self.endpoint).map_err(|_| "URL de emisión no válida")?;
        if u.scheme() != "https"
            || u.host_str().is_none()
            || !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
            || u.path() != "/v1/direct"
        {
            return Err("La emisión requiere un endpoint HTTPS /v1/direct sin credenciales".into());
        }
        let name = &self.hostname;
        if name.len() > 253
            || !name.contains('.')
            || name.parse::<Ipv4Addr>().is_ok()
            || name.split('.').any(|p| {
                p.is_empty()
                    || p.len() > 63
                    || p.starts_with('-')
                    || p.ends_with('-')
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
            || self.token.len() != 64
            || !self.token.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Nombre HTTPS o credencial de instalación no válidos".into());
        }
        Ok(())
    }
}

pub(super) fn enrolled(directory: &Path) -> bool {
    directory.join(ENROLLMENT).exists()
}

pub(crate) fn enroll(directory: &Path, source: &Path) -> Result<(), String> {
    let bytes = Zeroizing::new(std::fs::read(source).map_err(|e| e.to_string())?);
    if bytes.len() > 4096 {
        return Err("El archivo de alta es demasiado grande".into());
    }
    let enrollment: Enrollment =
        serde_json::from_slice(&bytes).map_err(|_| "Alta HTTPS no válida")?;
    enrollment.validate()?;
    let _lock = lock(directory)?;
    if enrolled(directory) {
        return Err("HTTPS ya está registrado en este perfil".into());
    }
    save(directory, ENROLLMENT, &enrollment)
}

pub(crate) fn forget(directory: &Path) -> Result<(), String> {
    let _lock = lock(directory)?;
    for file in [CERTIFICATES, ENROLLMENT] {
        match std::fs::remove_file(directory.join(file)) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

fn lock(directory: &Path) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("direct-https.lock"))
        .map_err(|e| e.to_string())?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| "Ya hay una operación TLS en este perfil")?;
    Ok(lock)
}

impl Managed {
    pub fn open(directory: &Path) -> Result<Self, String> {
        let enrollment: Enrollment = load(directory, ENROLLMENT)?.ok_or("Falta el alta HTTPS")?;
        enrollment.validate()?;
        Ok(Self {
            directory: directory.to_owned(),
            enrollment,
        })
    }

    pub fn hostname(&self) -> &str {
        &self.enrollment.hostname
    }

    fn cached(&self, cache: &Certificates) -> Option<tls::Identity> {
        let installed = cache.active.as_ref()?;
        tls::public_identity(
            installed.certificate.as_bytes(),
            installed.key.as_bytes(),
            self.hostname(),
        )
        .ok()
        .filter(|identity| identity.not_after > now() + PAIR_TTL)
    }

    pub async fn initial(&self, ip: Ipv4Addr) -> Result<tls::Identity, String> {
        let cache = load(&self.directory, CERTIFICATES)?.unwrap_or_default();
        if let Some(identity) = self.cached(&cache) {
            if tls::resolves_to(self.hostname(), ip).await.is_ok() {
                return Ok(identity);
            }
        }
        self.refresh(ip, true)
            .await?
            .ok_or_else(|| "La emisión HTTPS todavía no está disponible".into())
    }

    pub async fn refresh(
        &self,
        ip: Ipv4Addr,
        update_address: bool,
    ) -> Result<Option<tls::Identity>, String> {
        if !ip.is_private() {
            return Err("El HTTPS administrado requiere una IPv4 privada".into());
        }
        let _lock = lock(&self.directory)?;
        let mut cache: Certificates = load(&self.directory, CERTIFICATES)?.unwrap_or_default();
        let cached = self.cached(&cache);
        let renew = cached
            .as_ref()
            .is_none_or(|cert| cert.not_after <= now() + RENEW_BEFORE);
        if !renew && !update_address {
            return Ok(None);
        }
        if renew && cache.pending.is_none() {
            let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|e| e.to_string())?;
            let mut params = CertificateParams::new(vec![self.hostname().to_owned()])
                .map_err(|e| e.to_string())?;
            params.distinguished_name = rcgen::DistinguishedName::new();
            let csr = params
                .serialize_request(&key)
                .map_err(|e| e.to_string())?
                .pem()
                .map_err(|e| e.to_string())?;
            cache.pending = Some(Pending {
                csr,
                key: Zeroizing::new(key.serialize_pem()),
            });
            save(&self.directory, CERTIFICATES, &cache)?;
        }

        let csr = cache.pending.as_ref().filter(|_| renew).map(|p| &p.csr);
        let client = reqwest::Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(145))
            .build()
            .map_err(|_| "No se pudo preparar el cliente HTTPS de emisión")?;
        let mut response = client
            .post(&self.enrollment.endpoint)
            .bearer_auth(self.enrollment.token.as_str())
            .json(&serde_json::json!({"hostname":self.hostname(),"address":ip,"csr":csr}))
            .send()
            .await
            .map_err(|_| "El servicio de emisión HTTPS no está disponible")?;
        if !response.status().is_success() {
            return Err(format!(
                "El servicio de emisión HTTPS respondió {}",
                response.status().as_u16()
            ));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "Respuesta TLS incompleta")?
        {
            if bytes.len() + chunk.len() > MAX_RESPONSE {
                return Err("Respuesta de emisión demasiado grande".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        let reply: Reply =
            serde_json::from_slice(&bytes).map_err(|_| "Respuesta de emisión no válida")?;
        if let Some(certificate) = reply.certificate {
            let pending = cache
                .pending
                .take()
                .filter(|_| renew)
                .ok_or("Certificado recibido sin solicitud pendiente")?;
            let identity = tls::public_identity(
                certificate.as_bytes(),
                pending.key.as_bytes(),
                self.hostname(),
            )?;
            if identity.not_after <= now() + PAIR_TTL
                || cached
                    .as_ref()
                    .is_some_and(|cert| identity.not_after <= cert.not_after)
            {
                return Err("El certificado recibido no amplía la vigencia HTTPS".into());
            }
            cache.active = Some(Installed {
                certificate,
                key: pending.key,
            });
            save(&self.directory, CERTIFICATES, &cache)?;
            Ok(Some(identity))
        } else {
            Ok(cached)
        }
    }
}

fn load<T: DeserializeOwned>(directory: &Path, name: &str) -> Result<Option<T>, String> {
    match std::fs::read(directory.join(name)) {
        Ok(bytes) if bytes.len() <= 2 * MAX_RESPONSE => {
            let plaintext = Zeroizing::new(dpapi(&bytes, false)?);
            serde_json::from_slice(&plaintext)
                .map(Some)
                .map_err(|_| "Datos HTTPS locales no válidos".into())
        }
        Ok(_) => Err("Datos HTTPS locales demasiado grandes".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn save(directory: &Path, name: &str, data: &impl Serialize) -> Result<(), String> {
    let plaintext =
        Zeroizing::new(serde_json::to_vec(data).map_err(|_| "No se pueden guardar datos TLS")?);
    let ciphertext = dpapi(&plaintext, true)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
    temporary
        .write_all(&ciphertext)
        .map_err(|e| e.to_string())?;
    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
    temporary
        .persist(directory.join(name))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn dpapi(input: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let source = CRYPT_INTEGER_BLOB {
        cbData: input
            .len()
            .try_into()
            .map_err(|_| "Datos TLS demasiado grandes")?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    use std::ptr::{null, null_mut};
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &source,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &source,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err("Windows DPAPI no pudo proteger o abrir los datos HTTPS".into());
    }
    // DPAPI owns the allocated output until LocalFree.
    unsafe {
        let result = if output.cbData == 0 {
            Vec::new()
        } else {
            let buffer = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
            let result = buffer.to_vec();
            use zeroize::Zeroize;
            buffer.zeroize();
            result
        };
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

#[cfg(not(windows))]
fn dpapi(_: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Err("El almacén HTTPS administrado requiere Windows DPAPI".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn enroll_persist_atomically_reopen_and_forget() {
        let directory = tempfile::tempdir().unwrap();
        let profile = directory.path().join("profile");
        let source = directory.path().join("enroll.json");
        let token = "12".repeat(32);
        std::fs::write(
            &source,
            serde_json::json!({
                "endpoint": "https://issuer.example.com/v1/direct",
                "hostname": "installation.devices.example.com",
                "token": token,
            })
            .to_string(),
        )
        .unwrap();
        enroll(&profile, &source).unwrap();
        assert!(enroll(&profile, &source).is_err());
        assert_eq!(
            Managed::open(&profile).unwrap().hostname(),
            "installation.devices.example.com"
        );
        let mut protected = std::fs::read(profile.join(ENROLLMENT)).unwrap();
        assert!(!protected
            .windows(token.len())
            .any(|part| part == token.as_bytes()));
        let middle = protected.len() / 2;
        protected[middle] ^= 1;
        assert!(dpapi(&protected, false).is_err());
        let cache = Certificates {
            active: None,
            pending: Some(Pending {
                csr: "request".into(),
                key: Zeroizing::new("locally generated test key".into()),
            }),
        };
        save(&profile, CERTIFICATES, &cache).unwrap();
        let restored: Certificates = load(&profile, CERTIFICATES).unwrap().unwrap();
        assert_eq!(
            restored.pending.unwrap().key.as_str(),
            "locally generated test key"
        );
        save(&profile, CERTIFICATES, &Certificates::default()).unwrap();
        let replaced: Certificates = load(&profile, CERTIFICATES).unwrap().unwrap();
        assert!(replaced.pending.is_none());
        forget(&profile).unwrap();
        assert!(!enrolled(&profile));
        assert!(!profile.join(CERTIFICATES).exists());
    }

    #[test]
    fn enrollment_rejects_plaintext_redirect_targets_and_non_dns_names() {
        let mut enrollment = Enrollment {
            endpoint: "https://issuer.example.com/v1/direct".into(),
            hostname: "installation.devices.example.com".into(),
            token: Zeroizing::new("12".repeat(32)),
        };
        assert!(enrollment.validate().is_ok());
        for endpoint in [
            "http://issuer.example.com/v1/direct",
            "https://name:secret@issuer.example.com/v1/direct",
            "https://issuer.example.com/v1/direct?other=1",
        ] {
            enrollment.endpoint = endpoint.into();
            assert!(enrollment.validate().is_err());
        }
        enrollment.endpoint = "https://issuer.example.com/v1/direct".into();
        for hostname in [
            "127.0.0.1",
            "*.example.com",
            "x..example.com",
            "example.com.",
        ] {
            enrollment.hostname = hostname.into();
            assert!(enrollment.validate().is_err());
        }
    }
}
