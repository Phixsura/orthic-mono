//! LLM provider abstraction with three modes:
//! - Compatible: OpenAI, DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM (OpenAI-compatible)
//! - Native: Anthropic (provider-specific APIs)
//! - Proxy: Passthrough, Transform (forwarding)

mod error;
mod registry;
mod traits;
mod types;

pub mod compatible;
pub mod native;
pub mod proxy;

pub use error::ProviderError;
pub use registry::ProviderRegistry;
pub use traits::{ChatStream, Provider, ProviderConfig, StreamItem};
pub use types::{ChatRequest, ChatResponse, Choice, Message, Role, StreamOptions, Usage};

// Re-export providers
pub use compatible::{CompatibleAdapter, DeepSeek, Moonshot, Ollama, Qwen, Tgi, Vllm, Zhipu};
pub use native::Anthropic;
pub use proxy::{Passthrough, Transform};
