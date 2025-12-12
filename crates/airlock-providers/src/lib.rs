//! LLM provider abstraction with three modes:
//! - Native: OpenAI, Anthropic (original SDK APIs)
//! - Compatible: DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM (OpenAI-compatible)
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
pub use types::{ChatRequest, ChatResponse, Choice, Message, Role, Usage};

// Re-export providers
pub use compatible::{CompatibleAdapter, DeepSeek, Moonshot, Ollama, Qwen, Tgi, Vllm, Zhipu};
pub use native::{Anthropic, OpenAI};
pub use proxy::{Passthrough, Transform};
