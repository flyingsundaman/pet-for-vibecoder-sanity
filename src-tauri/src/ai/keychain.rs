use crate::models::AiProvider;

const SERVICE_NAME: &str = "dev.flyingsundaman.vibepet";

fn provider_account(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::OpenaiCompatible => "api_key_openai_compatible",
        AiProvider::Anthropic => "api_key_anthropic",
        AiProvider::Gemini => "api_key_gemini",
        AiProvider::Ollama => "api_key_ollama",
    }
}

pub fn set_api_key(provider: AiProvider, key: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE_NAME, provider_account(provider))
        .map_err(|e| format!("Keychain init failed: {e}"))?;
    if key.trim().is_empty() {
        let _ = entry.delete_credential();
        return Ok(());
    }
    entry
        .set_password(key.trim())
        .map_err(|e| format!("Failed saving key to OS Credential Manager: {e}"))
}

pub fn get_api_key(provider: AiProvider) -> Option<String> {
    let entry = keyring::Entry::new(SERVICE_NAME, provider_account(provider)).ok()?;
    entry.get_password().ok().filter(|s| !s.trim().is_empty())
}

pub fn has_api_key(provider: AiProvider) -> bool {
    get_api_key(provider).is_some()
}
