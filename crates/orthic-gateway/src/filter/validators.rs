//! PII validators for complex validation logic.
//!
//! These validators are referenced by `validator_name` in pii_rules table.
//!
//! ## False Positive Reduction (LOW-002)
//!
//! Validators implement several techniques to reduce false positives:
//!
//! 1. **Checksum validation**: Mathematical verification (Luhn, mod-97)
//! 2. **Format validation**: Length and character constraints
//! 3. **Context analysis**: Check for common false positive patterns
//! 4. **Confidence adjustment**: Lower confidence for edge cases
//!
//! ## Confidence Adjustment Rules
//!
//! - 1.0: High confidence (passes all checks)
//! - 0.8-0.9: Medium confidence (valid but suspicious patterns)
//! - 0.5-0.7: Low confidence (might be false positive)
//! - Below 0.5: Very likely false positive (validation still passes)

/// Trait for PII value validators.
pub trait PiiValidator: Send + Sync {
    /// Validate a matched value.
    fn validate(&self, value: &str) -> bool;

    /// Optional confidence adjustment based on validation.
    ///
    /// Returns a multiplier (0.0-1.0) to adjust the base confidence.
    /// Lower values indicate higher chance of false positive.
    fn confidence_adjustment(&self, _value: &str) -> f64 {
        1.0
    }
}

/// Luhn algorithm validator for credit/debit cards.
///
/// ## False Positive Reduction (LOW-002)
///
/// Credit card numbers can be confused with:
/// - Sequential numbers (123456789012345)
/// - Test numbers (0000000000000000)
/// - Dates with many digits
///
/// The validator applies confidence adjustments for suspicious patterns.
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

    /// Adjust confidence based on false positive indicators.
    ///
    /// LOW-002: Reduces false positives by detecting suspicious patterns.
    fn confidence_adjustment(&self, value: &str) -> f64 {
        let digits: Vec<char> = value.chars().filter(|c| c.is_ascii_digit()).collect();

        // Check for all zeros (test card or placeholder)
        if digits.iter().all(|&c| c == '0') {
            return 0.3; // Very low confidence
        }

        // Check for all same digit (unlikely real card)
        if !digits.is_empty() && digits.iter().all(|&c| c == digits[0]) {
            return 0.4;
        }

        // Check for sequential patterns (ascending or descending)
        let is_sequential = digits.windows(2).all(|w| {
            let a = w[0].to_digit(10).unwrap_or(0) as i32;
            let b = w[1].to_digit(10).unwrap_or(0) as i32;
            (b - a).abs() <= 1
        });
        if is_sequential && digits.len() > 8 {
            return 0.5;
        }

        // Check for repeating patterns like 1234123412341234
        if digits.len() >= 8 {
            let half = digits.len() / 2;
            let first_half: String = digits[..half].iter().collect();
            let second_half: String = digits[half..half * 2].iter().collect();
            if first_half == second_half {
                return 0.6;
            }
        }

        // Known test card prefixes (Stripe, etc.)
        let prefix: String = digits.iter().take(4).collect();
        if ["4242", "5555", "4000", "3782", "6011"].contains(&prefix.as_str()) {
            // Could be test card, but also valid prefix for real cards
            // Only slightly reduce confidence
            return 0.9;
        }

        // Valid card with no suspicious patterns
        1.0
    }
}

/// China ID card validator (18-digit with checksum).
///
/// ## False Positive Reduction (LOW-002)
///
/// Chinese ID card numbers can be confused with:
/// - Sequential 18-digit numbers
/// - Dates in YYYYMMDD format followed by random digits
/// - Test IDs with invalid region/date codes
///
/// The validator checks:
/// 1. Exact 18-character length
/// 2. Weighted checksum (GB 11643-1999 standard)
/// 3. Valid region code (first 2 digits)
/// 4. Valid birth date (positions 7-14)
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

    /// Adjust confidence based on false positive indicators.
    ///
    /// LOW-002: Additional validation beyond checksum to reduce false positives.
    fn confidence_adjustment(&self, value: &str) -> f64 {
        // Extract region code (first 2 digits)
        let region_code: String = value.chars().take(2).collect();

        // Valid Chinese province codes (11-65, excluding some gaps)
        // https://zh.wikipedia.org/wiki/中华人民共和国行政区划代码
        let valid_regions = [
            "11", "12", "13", "14", "15", // 华北
            "21", "22", "23", // 东北
            "31", "32", "33", "34", "35", "36", "37", // 华东
            "41", "42", "43", "44", "45", "46", // 中南
            "50", "51", "52", "53", "54", // 西南
            "61", "62", "63", "64", "65", // 西北
            "71", "81", "82", // 港澳台
        ];

        if !valid_regions.contains(&region_code.as_str()) {
            return 0.5; // Invalid region code, likely false positive
        }

        // Extract birth date (positions 7-14, 1-indexed becomes 6-14, 0-indexed)
        let year: String = value.chars().skip(6).take(4).collect();
        let month: String = value.chars().skip(10).take(2).collect();
        let day: String = value.chars().skip(12).take(2).collect();

        // Parse and validate date
        let year_num = year.parse::<u32>().unwrap_or(0);
        let month_num = month.parse::<u32>().unwrap_or(0);
        let day_num = day.parse::<u32>().unwrap_or(0);

        // Valid year range (1900-2025, accounting for elderly and newborns)
        if !(1900..=2030).contains(&year_num) {
            return 0.4;
        }

        // Valid month (1-12)
        if month_num == 0 || month_num > 12 {
            return 0.4;
        }

        // Valid day (1-31, simplified check)
        if day_num == 0 || day_num > 31 {
            return 0.4;
        }

        // Check for suspicious patterns (all same digit, sequential)
        let first_17: String = value.chars().take(17).collect();
        if first_17
            .chars()
            .all(|c| c == first_17.chars().next().unwrap_or('0'))
        {
            return 0.3;
        }

        // High confidence: valid checksum + valid region + valid date
        1.0
    }
}

/// IBAN validator (mod 97).
///
/// ## False Positive Reduction (LOW-002)
///
/// IBAN can be confused with:
/// - Random alphanumeric strings
/// - Serial numbers or product codes
/// - Test/example IBANs
///
/// The validator checks:
/// 1. Length constraints (15-34 characters)
/// 2. Country code validity (first 2 letters)
/// 3. Check digits (positions 3-4)
/// 4. MOD-97 checksum (ISO 7064)
///
/// ## Edge Cases (LOW-004)
///
/// - Very long IBANs (some countries use up to 34 chars)
/// - Mixed case handling (normalized to uppercase)
/// - Spaces and dashes in formatted IBANs
pub struct IbanValidator;

/// Known IBAN country codes with their expected lengths.
/// Source: https://www.iban.com/structure
const IBAN_COUNTRY_LENGTHS: &[(&str, usize)] = &[
    ("AD", 24), // Andorra
    ("AE", 23), // UAE
    ("AT", 20), // Austria
    ("BE", 16), // Belgium
    ("BG", 22), // Bulgaria
    ("CH", 21), // Switzerland
    ("CY", 28), // Cyprus
    ("CZ", 24), // Czech Republic
    ("DE", 22), // Germany
    ("DK", 18), // Denmark
    ("EE", 20), // Estonia
    ("ES", 24), // Spain
    ("FI", 18), // Finland
    ("FR", 27), // France
    ("GB", 22), // United Kingdom
    ("GR", 27), // Greece
    ("HR", 21), // Croatia
    ("HU", 28), // Hungary
    ("IE", 22), // Ireland
    ("IT", 27), // Italy
    ("LI", 21), // Liechtenstein
    ("LT", 20), // Lithuania
    ("LU", 20), // Luxembourg
    ("LV", 21), // Latvia
    ("MT", 31), // Malta
    ("NL", 18), // Netherlands
    ("NO", 15), // Norway
    ("PL", 28), // Poland
    ("PT", 25), // Portugal
    ("RO", 24), // Romania
    ("SE", 24), // Sweden
    ("SI", 19), // Slovenia
    ("SK", 24), // Slovakia
];

impl PiiValidator for IbanValidator {
    fn validate(&self, value: &str) -> bool {
        let cleaned: String = value
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_uppercase();

        if cleaned.len() < 15 || cleaned.len() > 34 {
            return false;
        }

        // First two characters must be letters (country code)
        let country_code: String = cleaned.chars().take(2).collect();
        if !country_code.chars().all(|c| c.is_ascii_uppercase()) {
            return false;
        }

        // Characters 3-4 must be digits (check digits)
        let check_digits: String = cleaned.chars().skip(2).take(2).collect();
        if !check_digits.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }

        // Check digit cannot be 00 or 01 (would make mod-97 impossible)
        if check_digits == "00" || check_digits == "01" {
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
                    ((c as u8) - b'A' + 10).to_string()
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

    /// Adjust confidence based on false positive indicators.
    ///
    /// LOW-002/LOW-004: Additional validation to reduce false positives.
    fn confidence_adjustment(&self, value: &str) -> f64 {
        let cleaned: String = value
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_uppercase();

        // Extract country code
        let country_code: String = cleaned.chars().take(2).collect();

        // Check if country code is in known list
        let known_country = IBAN_COUNTRY_LENGTHS
            .iter()
            .find(|(code, _)| *code == country_code);

        match known_country {
            Some((_, expected_len)) => {
                // Known country - verify length matches expected
                if cleaned.len() != *expected_len {
                    return 0.6; // Length mismatch for known country
                }
                1.0 // High confidence
            }
            None => {
                // Unknown country code - might be valid (we don't have all countries)
                // but lower confidence
                0.8
            }
        }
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
