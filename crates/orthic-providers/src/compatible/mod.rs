//! OpenAI-compatible provider adapters.
//! For providers that implement OpenAI's API format.

mod adapter;
mod deepseek;
mod moonshot;
mod ollama;
mod qwen;
mod tgi;
mod vllm;
mod zhipu;

pub use adapter::CompatibleAdapter;
pub use deepseek::DeepSeek;
pub use moonshot::Moonshot;
pub use ollama::Ollama;
pub use qwen::Qwen;
pub use tgi::Tgi;
pub use vllm::Vllm;
pub use zhipu::Zhipu;
