use color_eyre::eyre::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Dados necessários pra abrir uma conexão.
/// Salvo em ~/.config/lazydbm/config.toml.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConnectionProfile {
    pub name: String,
    pub url: String, // ex: "postgres://user:pass@localhost/mydb"
    pub database: String,
}

/// Estrutura do arquivo de configuração TOML
#[derive(Debug, Serialize, Deserialize)]
struct ConfigFile {
    connections: Vec<ConnectionProfile>,
}

/// Resolve o caminho do arquivo de configuração.
/// Se `dirs::config_dir()` falhar, usa o diretório atual como fallback.
fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("lazydbm")
        .join("config.toml")
}

/// Função interna que lê perfis de um path específico.
/// Útil para testabilidade no futuro.
fn load_profiles_from(path: &Path) -> Result<Vec<ConnectionProfile>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(path)?;
    let config: ConfigFile = toml::from_str(&content)?;
    Ok(config.connections)
}

/// Carrega perfis de conexão do arquivo TOML padrão.
/// Se o arquivo não existir, retorna um vetor vazio.
pub fn load_profiles() -> Result<Vec<ConnectionProfile>> {
    load_profiles_from(&config_path())
}

/// Salva uma lista completa de perfis no arquivo TOML.
/// Cria o diretório pai se não existir.
pub fn save_profiles(path: &Path, profiles: &[ConnectionProfile]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let config = ConfigFile {
        connections: profiles.to_vec(),
    };
    let content = toml::to_string_pretty(&config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Salva um perfil individual (upsert): se já existir um com o mesmo
/// `name`, substitui; senão, adiciona ao final.
pub fn save_profile(profile: &ConnectionProfile) -> Result<()> {
    let path = config_path();
    let mut profiles = load_profiles_from(&path)?;

    // Upsert: remove existente com mesmo name, adiciona o novo
    profiles.retain(|p| p.name != profile.name);
    profiles.push(profile.clone());

    save_profiles(&path, &profiles)
}
