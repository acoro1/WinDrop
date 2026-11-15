//! Binary-preserving streaming, hashes and destination validation shared by transports.
use sha2::{Digest, Sha256};
use std::{fs::File, io, path::Path};

pub const BLOCK_SIZE: usize = 4 * 1024 * 1024;
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
pub fn random_id() -> Result<String, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| "No hay generador aleatorio seguro")?;
    Ok(hex(&bytes))
}
pub fn valid_name(name: &str) -> Result<(), String> {
    // Reuse the existing AirDrop archive's Windows-safe path contract.
    owly_airdrop::proto::archive::extract::RelPath::file_name(name)
        .map_err(|_| "Nombre de destino no permitido".to_string())?;
    if name.len() > 240 || name.chars().any(char::is_control) {
        return Err("Nombre de destino demasiado largo o con controles".into());
    }
    Ok(())
}
pub fn open_shared(path: &Path) -> io::Result<File> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(io::Error::other("Archivo no regular"));
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("No se comparten reparse points"));
        }
        // Keep this handle open: deny writes/deletes while the source is offered.
        options.share_mode(1).custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() {
        return Err(io::Error::other("Archivo no regular"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if opened.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("Reparse point rechazado tras abrir"));
        }
    }
    Ok(file)
}
/// Reject reparse points in the selected destination and its ancestors.
pub fn validate_directory(path: &Path) -> io::Result<()> {
    for ancestor in path.ancestors() {
        let meta = std::fs::symlink_metadata(ancestor)?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err(io::Error::other("Destino enlazado o no regular"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(io::Error::other("Junction/reparse point en el destino"));
            }
        }
    }
    Ok(())
}
pub fn hash_file(file: &File) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut offset = 0;
    let mut buf = vec![0; 128 * 1024];
    loop {
        let n = read_at(file, &mut buf, offset)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        offset += n as u64;
    }
    Ok(hex(&hasher.finalize()))
}
pub fn read_at(file: &File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        file.seek_read(buf, offset)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.read_at(buf, offset)
    }
    #[cfg(not(any(windows, unix)))]
    {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = file.try_clone()?;
        f.seek(SeekFrom::Start(offset))?;
        f.read(buf)
    }
}
pub fn media_type(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" | "alac" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "aif" | "aiff" => "audio/aiff",
        "mid" | "midi" => "audio/midi",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_arbitrary_binary_types() {
        for bad in [
            "../a", "a/b", "a\\b", "C:x", "CON", "NUL.txt", "a:stream", "a\r\nb", "a.",
        ] {
            assert!(valid_name(bad).is_err(), "{bad}");
        }
        for name in [
            "audio.wav",
            "project.flp",
            "session.als",
            "binary.unknown",
            "noextension",
        ] {
            valid_name(name).unwrap();
        }
        assert_eq!(
            digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
