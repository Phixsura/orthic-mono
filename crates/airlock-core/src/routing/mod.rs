//! Routing, load balancing, and failover.

mod balancer;
mod failover;
mod router;

pub use balancer::{LoadBalancer, Strategy};
pub use failover::FailoverPolicy;
pub use router::Router;
