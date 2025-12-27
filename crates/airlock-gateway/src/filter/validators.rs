//! PII validators for complex validation logic.
//!
//! These validators are referenced by `validator_name` in pii_rules table.

/// Trait for PII value validators.
pub trait PiiValidator: Send + Sync {
    /// Validate a matched value.
    fn validate(&self, value: &str) -> bool;

    /// Optional confidence adjustment based on validation.
    fn confidence_adjustment(&self, _value: &str) -> f64 {
        1.0
    }
}

/// Luhn algorithm validator for credit/debit cards.
pub struct LuhnValidator;

impl PiiValidator for LuhnValidator {
    fn validate(&self, value: &str) -> bool {
        let digits: Vec<u32> = value
            .chars()
            .filter(|c| c.is_ascii_digit())
            .filter_map(|c| c.to_digit(10))
            .collect();

        if digits.len() < 13 || digits.len() > 19 {
            return false;
        }

        let sum: u32 = digits
            .iter()
            .rev()
            .enumerate()
            .map(|(i, &d)| {
                if i % 2 == 1 {
                    let doubled = d * 2;
                    if doubled > 9 {
                        doubled - 9
                    } else {
                        doubled
                    }
                } else {
                    d
                }
            })
            .sum();

        sum.is_multiple_of(10)
    }
}

/// China ID card validator (18-digit with checksum).
pub struct IdCardCnValidator;

impl PiiValidator for IdCardCnValidator {
    fn validate(&self, value: &str) -> bool {
        if value.len() != 18 {
            return false;
        }

        let weights = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
        let check_codes = ['1', '0', 'X', '9', '8', '7', '6', '5', '4', '3', '2'];

        let sum: u32 = value
            .chars()
            .take(17)
            .zip(weights.iter())
            .filter_map(|(c, w)| c.to_digit(10).map(|d| d * w))
            .sum();

        // Safe bounds check: sum % 11 is always 0-10, matching check_codes length
        let index = (sum % 11) as usize;
        let expected = match check_codes.get(index) {
            Some(&c) => c,
            None => return false,
        };
        let actual = match value.chars().last() {
            Some(c) => c.to_ascii_uppercase(),
            None => return false,
        };

        expected == actual
    }
}

/// IBAN validator (mod 97).
pub struct IbanValidator;

impl PiiValidator for IbanValidator {
    fn validate(&self, value: &str) -> bool {
        let cleaned: String = value.chars().filter(|c| c.is_alphanumeric()).collect();

        if cleaned.len() < 15 || cleaned.len() > 34 {
            return false;
        }

        // Move first 4 chars to end (safe due to length check above)
        let rearranged = format!("{}{}", &cleaned[4..], &cleaned[..4]);

        // Convert letters to numbers (A=10, B=11, ...)
        let numeric: String = rearranged
            .chars()
            .map(|c| {
                if c.is_ascii_digit() {
                    c.to_string()
                } else {
                    ((c.to_ascii_uppercase() as u8) - b'A' + 10).to_string()
                }
            })
            .collect();

        // Calculate mod 97 using chunked approach for large numbers
        let mut remainder: u64 = 0;
        for chunk in numeric.as_bytes().chunks(9) {
            let s = match std::str::from_utf8(chunk) {
                Ok(s) => s,
                Err(_) => return false,
            };
            let combined = format!("{}{}", remainder, s);
            // Parse error means invalid IBAN - return false instead of treating as 0
            remainder = match combined.parse::<u64>() {
                Ok(n) => n % 97,
                Err(_) => return false,
            };
        }

        remainder == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_luhn_valid() {
        let validator = LuhnValidator;

        // Valid test card numbers
        assert!(validator.validate("4111111111111111")); // Visa test
        assert!(validator.validate("5500000000000004")); // Mastercard test
        assert!(validator.validate("340000000000009")); // Amex test

        // With separators
        assert!(validator.validate("4111 1111 1111 1111"));
        assert!(validator.validate("4111-1111-1111-1111"));
    }

    #[test]
    fn test_luhn_invalid() {
        let validator = LuhnValidator;

        assert!(!validator.validate("4111111111111112")); // Wrong checksum
        assert!(!validator.validate("1234567890")); // Too short
        assert!(!validator.validate("12345678901234567890")); // Too long
    }

    #[test]
    fn test_id_card_cn_valid() {
        let validator = IdCardCnValidator;

        // Valid test ID (checksum verified)
        // 11010519900307073 → sum=202, 202%11=4 → check='8'
        assert!(validator.validate("110105199003070738"));
        // 11010519900307451 → sum=222, 222%11=2 → check='X'
        assert!(validator.validate("11010519900307451X"));
    }

    #[test]
    fn test_id_card_cn_invalid() {
        let validator = IdCardCnValidator;

        // 110105199003070738 is valid, 110105199003070739 has wrong checksum
        assert!(!validator.validate("110105199003070739")); // Wrong checksum
        assert!(!validator.validate("11010519900307073")); // Too short (17 chars)
        assert!(!validator.validate("1101051990030707380")); // Too long (19 chars)
    }

    #[test]
    fn test_iban_valid() {
        let validator = IbanValidator;

        // Valid IBAN test numbers
        assert!(validator.validate("GB82WEST12345698765432"));
        assert!(validator.validate("DE89370400440532013000"));
    }

    #[test]
    fn test_iban_invalid() {
        let validator = IbanValidator;

        assert!(!validator.validate("GB82WEST12345698765433")); // Wrong checksum
        assert!(!validator.validate("INVALIDIBAN")); // Too short
    }
}
