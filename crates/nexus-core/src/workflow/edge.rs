//! Workflow edge definition.

/// Edge condition.
#[derive(Debug, Clone)]
pub enum EdgeCondition {
    Always,
    Expression(String),
}

/// Workflow edge.
#[derive(Debug, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub condition: EdgeCondition,
}

impl Edge {
    pub fn new(from: String, to: String) -> Self {
        Self {
            from,
            to,
            condition: EdgeCondition::Always,
        }
    }

    pub fn with_condition(mut self, expr: String) -> Self {
        self.condition = EdgeCondition::Expression(expr);
        self
    }
}
