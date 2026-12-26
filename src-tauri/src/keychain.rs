use security_framework::passwords::{get_generic_password, set_generic_password};

const KEYCHAIN_SERVICE: &str = "com.saw.app";
const KEYCHAIN_ACCOUNT: &str = "anthropic-api-key";
const KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

#[tauri::command]
pub(crate) fn get_api_key() -> Result<Option<String>, String> {
    api_key_read(get_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT))
}

fn api_key_read(read: Result<Vec<u8>, security_framework::base::Error>) -> Result<Option<String>, String> {
    match read {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "the stored API key is not text".to_string()),
        Err(e) if e.code() == KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(e) => Err(format!("could not read the API key from the Keychain: {e}")),
    }
}

#[tauri::command]
pub(crate) fn set_api_key(key: String) -> Result<(), String> {
    let key = api_key_to_save(&key)?;
    set_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, key.as_bytes())
        .map_err(|e| format!("could not save the API key to the Keychain: {e}"))
}

fn api_key_to_save(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("the API key is empty".to_string());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stored_api_key_is_the_text_the_keychain_holds() {
        assert_eq!(api_key_read(Ok(b"sk-ant-1".to_vec())), Ok(Some("sk-ant-1".to_string())));
        assert_eq!(api_key_read(Ok(vec![0xff, 0xfe])), Err("the stored API key is not text".to_string()));
    }

    #[test]
    fn no_api_key_saved_yet_is_not_an_error() {
        assert_eq!(KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND, -25300);
        assert_eq!(api_key_read(Err(security_framework::base::Error::from_code(KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND))), Ok(None));
    }

    #[test]
    fn a_keychain_that_cannot_be_read_says_why() {
        let denied = security_framework::base::Error::from_code(-25293);
        assert_eq!(api_key_read(Err(denied)), Err(format!("could not read the API key from the Keychain: {denied}")));
    }

    #[test]
    fn an_api_key_is_saved_trimmed_and_never_empty() {
        assert_eq!(api_key_to_save("  sk-ant-1\n"), Ok("sk-ant-1"));
        assert_eq!(api_key_to_save(" \t\n"), Err("the API key is empty".to_string()));
        assert_eq!((KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT), ("com.saw.app", "anthropic-api-key"));
    }
}
