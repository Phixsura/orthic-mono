//! Configuration loading.

use figment::{
    providers::{Env, Format, Toml},
    Figment,
};
use serde::{de::DeserializeOwned, Deserialize};

/// Basic config structure.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_env")]
    pub env: String,
}

fn default_env() -> String {
    "development".into()
}

impl Default for Config {
    fn default() -> Self {
        Self { env: default_env() }
    }
}

/// Configuration error type.
pub type ConfigError = Box<figment::Error>;

/// Load config from file + env.
pub fn load<T: DeserializeOwned>(path: &str, prefix: &str) -> Result<T, ConfigError> {
    Figment::new()
        .merge(Toml::file(path))
        .merge(Env::prefixed(prefix).split("__"))
        .extract()
        .map_err(Box::new)
}

/// Load with environment override.
pub fn load_with_env<T: DeserializeOwned>(
    base_path: &str,
    env_var: &str,
    prefix: &str,
) -> Result<T, ConfigError> {
    let env = std::env::var(env_var).unwrap_or_else(|_| "development".into());
    let env_path = base_path.replace(".toml", &format!(".{}.toml", env));

    Figment::new()
        .merge(Toml::file(base_path))
        .merge(Toml::file(&env_path))
        .merge(Env::prefixed(prefix).split("__"))
        .extract()
        .map_err(Box::new)
}
