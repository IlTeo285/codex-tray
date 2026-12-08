use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    ptr,
};
use toml_edit::{Array, DocumentMut, Item, Table, value};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub const PROVIDER: &str = "ambienti-proxy";

pub fn data_dir() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or("Cartella dati non disponibile")?
        .join("AmbientiCodex"))
}

pub fn codex_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()) {
        return Ok(path.into());
    }
    Ok(dirs::home_dir()
        .ok_or("Cartella utente non disponibile")?
        .join(".codex"))
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("Percorso file non valido")?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct Settings {
    pub url: String,
    pub token: String,
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        let endpoint =
            url::Url::parse(&self.url).map_err(|_| "Inserisci un URL HTTP o HTTPS completo.")?;
        if !matches!(endpoint.scheme(), "https" | "http")
            || endpoint.host().is_none()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || self.url.chars().any(char::is_whitespace)
        {
            return Err(
                "Usa un URL base HTTP o HTTPS senza credenziali, query o frammenti.".into(),
            );
        }
        if self.token.is_empty() || !self.token.bytes().all(|c| c.is_ascii_graphic()) {
            return Err("Inserisci un token valido, senza spazi o a capo.".into());
        }
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Option<Self>> {
        let Some(cipher) = read_optional(&dir.join("settings.dat"))? else {
            return Ok(None);
        };
        let bytes = protect(&cipher, false)?;
        let settings: Self =
            toml::from_str(std::str::from_utf8(&bytes)?).map_err(|_| "Impostazioni illeggibili")?;
        settings.validate()?;
        Ok(Some(settings))
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        self.validate()?;
        replace(
            &dir.join("settings.dat"),
            &protect(toml::to_string(self)?.as_bytes(), true)?,
        )
    }
}

fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}

fn document(bytes: &[u8]) -> Result<DocumentMut> {
    std::str::from_utf8(bytes)?
        .trim_start_matches('\u{feff}')
        .parse()
        .map_err(|_| "Configurazione TOML non valida. Controlla config.toml.".into())
}

pub fn activate(codex: &Path, data: &Path, settings: &Settings, exe: &Path) -> Result<()> {
    settings.validate()?;
    let config = std::path::absolute(codex.join("config.toml"))?;
    let backup = data.join("previous.toml");
    let mut doc = document(&read_optional(&config)?.unwrap_or_default())?;
    let mut previous = DocumentMut::new();
    let path = config
        .to_str()
        .ok_or("Percorso configurazione non Unicode")?;
    if let Some(saved) = read_optional(&backup)? {
        if document(&saved)?.get("config_path").and_then(Item::as_str) != Some(path) {
            return Err(
                "Ripristina il profilo Codex precedente prima di cambiare CODEX_HOME.".into(),
            );
        }
    }
    previous["config_path"] = value(path);
    previous["provider_only"] = value(true);
    if let Some(provider) = doc.get("model_provider") {
        previous["model_provider"] = provider.clone();
    }
    let current = doc.get("model_provider").and_then(Item::as_str);
    let mut provider = Table::new();
    provider["name"] = value("Ambienti Codex");
    provider["wire_api"] = value("responses");
    provider["base_url"] = value(&settings.url);
    let mut auth = Table::new();
    auth["command"] = value(exe.to_str().ok_or("Percorso eseguibile non Unicode")?);
    auth["args"] = value(Array::from_iter(["--auth-token", &settings.url]));
    provider["auth"] = Item::Table(auth);
    let active = current == Some(PROVIDER);
    let providers = doc
        .entry("model_providers")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or("model_providers non valido")?;
    if providers.contains_key(PROVIDER) && !backup.is_file() {
        return Err("Il nome ambienti-proxy è già presente in config.toml.".into());
    }
    if active && !backup.is_file() {
        return Err("Manca il file di ripristino del profilo precedente.".into());
    }
    providers.insert(PROVIDER, Item::Table(provider));
    doc["model_provider"] = value(PROVIDER);
    if !active {
        replace(&backup, previous.to_string().as_bytes())?;
    }
    replace(&config, doc.to_string().as_bytes())
}

pub fn restore(data: &Path) -> Result<()> {
    let backup = data.join("previous.toml");
    let Some(saved) = read_optional(&backup)? else {
        return Ok(());
    };
    let previous = document(&saved)?;
    let config = Path::new(
        previous
            .get("config_path")
            .and_then(Item::as_str)
            .ok_or("Percorso di ripristino mancante")?,
    );
    if let Some(bytes) = read_optional(&config)? {
        let mut doc = document(&bytes)?;
        if doc.get("model_provider").and_then(Item::as_str) == Some(PROVIDER) {
            // Version 0.2.0 also managed the model, even when originally absent.
            let keys: &[&str] =
                if previous.get("provider_only").and_then(Item::as_bool) == Some(true) {
                    &["model_provider"]
                } else {
                    &["model_provider", "model"]
                };
            for &key in keys {
                match previous.get(key) {
                    Some(v) => doc[key] = v.clone(),
                    None => {
                        doc.remove(key);
                    }
                }
            }
        }
        if let Some(providers) = doc
            .get_mut("model_providers")
            .and_then(Item::as_table_like_mut)
        {
            providers.remove(PROVIDER);
            if providers.is_empty() {
                doc.remove("model_providers");
            }
        }
        replace(&config, doc.to_string().as_bytes())?;
    }
    fs::remove_file(backup)?;
    Ok(())
}
