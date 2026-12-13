use std::sync::Arc;

use tokio::sync::RwLock;

use crate::error::AppError;

#[derive(Clone)]
pub enum SecretStore {
    Keyring { service: String, account: String },
    InMemory(Arc<RwLock<Option<String>>>),
}

impl SecretStore {
    pub fn windows_keyring(service: impl Into<String>, account: impl Into<String>) -> Self {
        Self::Keyring {
            service: service.into(),
            account: account.into(),
        }
    }

    pub fn in_memory() -> Self {
        Self::InMemory(Arc::new(RwLock::new(None)))
    }

    pub async fn get_secret(&self) -> Result<Option<String>, AppError> {
        match self {
            Self::InMemory(lock) => Ok(lock.read().await.clone()),
            Self::Keyring { service, account } => {
                let service = service.clone();
                let account = account.clone();
                tokio::task::spawn_blocking(move || read_keyring_secret(&service, &account))
                    .await
                    .map_err(|err| {
                        AppError::Internal(format!("credential store worker failed: {err}"))
                    })?
            }
        }
    }

    pub async fn set_secret(&self, secret: &str) -> Result<(), AppError> {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation(
                "API key cannot be empty or whitespace only.".to_string(),
            ));
        }
        if trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
            return Err(AppError::Validation(
                "API key contains unsupported characters or exceeds length limit.".to_string(),
            ));
        }

        match self {
            Self::InMemory(lock) => {
                let mut guard = lock.write().await;
                *guard = Some(trimmed.to_string());
                Ok(())
            }
            Self::Keyring { service, account } => {
                let service = service.clone();
                let account = account.clone();
                let owned = trimmed.to_string();
                tokio::task::spawn_blocking(move || {
                    write_keyring_secret(&service, &account, &owned)
                })
                .await
                .map_err(|err| {
                    AppError::Internal(format!("credential store worker failed: {err}"))
                })?
            }
        }
    }

    pub async fn delete_secret(&self) -> Result<(), AppError> {
        match self {
            Self::InMemory(lock) => {
                let mut guard = lock.write().await;
                *guard = None;
                Ok(())
            }
            Self::Keyring { service, account } => {
                let service = service.clone();
                let account = account.clone();
                tokio::task::spawn_blocking(move || delete_keyring_secret(&service, &account))
                    .await
                    .map_err(|err| {
                        AppError::Internal(format!("credential store worker failed: {err}"))
                    })?
            }
        }
    }
}

pub fn mask_api_key(secret: &str) -> String {
    let trimmed = secret.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() < 12 {
        return "****".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}...{suffix}")
}

fn read_keyring_secret(service: &str, account: &str) -> Result<Option<String>, AppError> {
    let entry = keyring::Entry::new(service, account)
        .map_err(|err| AppError::Internal(format!("credential entry init failed: {err}")))?;
    match entry.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::External(format!(
            "failed to read API key from OS credential store: {err}"
        ))),
    }
}

fn write_keyring_secret(service: &str, account: &str, secret: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(service, account)
        .map_err(|err| AppError::Internal(format!("credential entry init failed: {err}")))?;
    entry.set_password(secret).map_err(|err| {
        AppError::External(format!(
            "failed to save API key in OS credential store: {err}"
        ))
    })
}

fn delete_keyring_secret(service: &str, account: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(service, account)
        .map_err(|err| AppError::Internal(format!("credential entry init failed: {err}")))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(AppError::External(format!(
            "failed to remove API key from OS credential store: {err}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn in_memory_secret_store_crud_and_masking_work() {
        let store = SecretStore::in_memory();
        assert_eq!(store.get_secret().await.expect("initial read"), None);

        store
            .set_secret("  sk-test-1234567890abcd  ")
            .await
            .expect("set secret");
        let loaded = store
            .get_secret()
            .await
            .expect("reload secret")
            .expect("present");
        assert_eq!(loaded, "sk-test-1234567890abcd");
        assert_eq!(mask_api_key(&loaded), "sk-t...abcd");
        assert_eq!(mask_api_key("short"), "****");

        let empty_err = store.set_secret("   ").await;
        assert!(matches!(empty_err, Err(AppError::Validation(_))));

        store.delete_secret().await.expect("delete secret");
        assert_eq!(store.get_secret().await.expect("after delete"), None);
    }
}
