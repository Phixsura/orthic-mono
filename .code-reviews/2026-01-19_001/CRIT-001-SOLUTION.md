# CRIT-001: Negative Token Injection Fix

## Problem
`set_tokens()` accepts signed integers without validation, allowing negative token injection that results in refunds instead of charges.

## Solution
Add non-negative validation in `set_tokens()` and related methods.

## Changes

### File: `crates/orthic-gateway/src/pipeline/dag/context.rs`

```rust
// Before
pub fn set_tokens(&self, input: i32, output: i32) {
    self.input_tokens.store(input, Ordering::Relaxed);
    self.output_tokens.store(output, Ordering::Relaxed);
}

// After
pub fn set_tokens(&self, input: i32, output: i32) {
    // Prevent negative token injection - clamp to 0 minimum
    self.input_tokens.store(input.max(0), Ordering::Relaxed);
    self.output_tokens.store(output.max(0), Ordering::Relaxed);
}
```

Also add validation to `add_tokens()`:

```rust
// Before
pub fn add_tokens(&self, input: i32, output: i32) {
    self.input_tokens.fetch_add(input, Ordering::Relaxed);
    self.output_tokens.fetch_add(output, Ordering::Relaxed);
}

// After
pub fn add_tokens(&self, input: i32, output: i32) {
    // Prevent negative token injection
    if input > 0 {
        self.input_tokens.fetch_add(input, Ordering::Relaxed);
    }
    if output > 0 {
        self.output_tokens.fetch_add(output, Ordering::Relaxed);
    }
}
```

## Testing
- Unit test with negative values should result in 0
- Verify billing calculations remain correct with clamped values
