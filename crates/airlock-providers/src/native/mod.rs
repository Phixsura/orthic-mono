//! Native provider implementations.
//! Direct integration with provider-specific APIs (non-OpenAI compatible).

mod anthropic;
mod openai;

pub use anthropic::Anthropic;
pub use openai::OpenAI;
