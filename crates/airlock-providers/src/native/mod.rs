//! Native provider implementations.
//! Direct integration with provider-specific APIs (non-OpenAI compatible).

mod anthropic;

pub use anthropic::Anthropic;
