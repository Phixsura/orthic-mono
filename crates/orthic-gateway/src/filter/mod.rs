//! Content filtering - sensitive words, PII, injection detection, moderation, liability, disclaimer.

mod disclaimer;
mod injection;
mod liability;
mod moderation;
mod output_shield;
mod pii;
mod pii_redactor;
mod sensitive;
mod simple_pii;
mod validators;

pub use disclaimer::{inject_disclaimer, should_inject, DisclaimerTemplates};
pub use injection::InjectionDetector;
pub use liability::{LiabilityDetector, LiabilityMatch};
pub use moderation::{
    ModerationCategory, ModerationCheckResult, ModerationError, ModerationFlag, OpenAIModerator,
};
pub use output_shield::{OutputShield, ShieldFinding, ShieldResult, ShieldSeverity};
pub use pii::{PiiDetection, PiiDetector, PiiError, PiiMatch};
pub use pii_redactor::{PiiRedactor, RedactionMode, RedactionResult};
pub use sensitive::SensitiveWordFilter;
pub use simple_pii::SimplePiiDetector;
pub use validators::{IbanValidator, IdCardCnValidator, LuhnValidator, PiiValidator};
