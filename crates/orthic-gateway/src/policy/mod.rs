//! Policy engine for rule-based request/response processing.
//!
//! Evaluates YAML-defined policy rules with conditions and actions.

mod evaluator;
mod handler;

pub use evaluator::PolicyEvaluator;
pub use handler::PolicyHandler;
