-- PII Detection Rules
-- Stores PII detection rules with support for custom rules

-- ============================================================
-- Helper function for updated_at trigger
-- ============================================================
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- ============================================================
-- PII Rules Table
-- ============================================================
CREATE TABLE pii_rules (
    id              SERIAL PRIMARY KEY,

    -- Rule identification
    name            VARCHAR(64) NOT NULL UNIQUE,
    display_name    VARCHAR(128) NOT NULL,
    description     TEXT,

    -- Detection configuration
    pattern         TEXT NOT NULL,                      -- Regex pattern
    validator_name  VARCHAR(64),                        -- Optional: builtin validator name
    confidence      DECIMAL(3,2) NOT NULL DEFAULT 0.95, -- Confidence 0.00-1.00

    -- Masking configuration
    mask_mode       VARCHAR(16) NOT NULL DEFAULT 'partial',  -- partial/replace/hash/redact
    mask_pattern    VARCHAR(128),                       -- e.g., "{first3}****{last4}"

    -- Classification
    category        VARCHAR(32) NOT NULL,               -- contact/identity/financial/network/credential
    risk_level      VARCHAR(16) NOT NULL DEFAULT 'high', -- low/medium/high/critical

    -- State
    is_builtin      BOOLEAN NOT NULL DEFAULT FALSE,     -- Builtin rules cannot be deleted
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,
    priority        INT NOT NULL DEFAULT 100,           -- Lower = higher priority

    -- Audit
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes
CREATE INDEX idx_pii_rules_enabled ON pii_rules(is_enabled, priority) WHERE is_enabled = TRUE;
CREATE INDEX idx_pii_rules_category ON pii_rules(category);
CREATE INDEX idx_pii_rules_builtin ON pii_rules(is_builtin);

-- Updated_at trigger
CREATE TRIGGER update_pii_rules_updated_at
    BEFORE UPDATE ON pii_rules
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

-- ============================================================
-- Builtin PII Rules (16 rules)
-- ============================================================
INSERT INTO pii_rules (name, display_name, description, pattern, validator_name, confidence, mask_mode, mask_pattern, category, risk_level, is_builtin, priority) VALUES

-- ==================== Contact (联系方式) ====================

('email', 'Email Address', 'Email address',
 '[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}',
 NULL, 0.99, 'partial', '{first1}***@{domain}',
 'contact', 'medium', TRUE, 10),

('phone_cn', 'China Mobile', 'China mainland 11-digit mobile number',
 '(?<!\d)1[3-9]\d{9}(?!\d)',
 NULL, 0.99, 'partial', '{first3}****{last4}',
 'contact', 'high', TRUE, 11),

('phone_intl', 'International Phone', 'International format phone number',
 '\+[1-9]\d{0,2}[-.\s]?\(?\d{1,4}\)?[-.\s]?\d{1,4}[-.\s]?\d{1,9}',
 NULL, 0.90, 'partial', '{first4}****{last4}',
 'contact', 'high', TRUE, 12),

-- ==================== Identity (身份证件) ====================

('id_card_cn', 'China ID Card', 'China mainland 18-digit ID card number',
 '[1-9]\d{5}(?:18|19|20)\d{2}(?:0[1-9]|1[0-2])(?:0[1-9]|[12]\d|3[01])\d{3}[\dXx]',
 'id_card_cn', 0.99, 'partial', '{first4}**********{last4}',
 'identity', 'critical', TRUE, 20),

('passport_cn', 'China Passport', 'China passport number',
 '(?:E|K|D|S|P|H|G)\d{8}',
 NULL, 0.90, 'partial', '{first1}*******{last1}',
 'identity', 'high', TRUE, 21),

('ssn_us', 'US SSN', 'US Social Security Number',
 '(?!000|666|9\d{2})\d{3}-(?!00)\d{2}-(?!0000)\d{4}',
 NULL, 0.95, 'replace', '[SSN]',
 'identity', 'critical', TRUE, 22),

-- ==================== Financial (金融信息) ====================

('credit_card', 'Credit Card', 'Credit/debit card number (13-19 digits)',
 '(?<!\d)(?:\d[ -]*?){13,19}(?!\d)',
 'luhn', 0.99, 'partial', '{first4} **** **** {last4}',
 'financial', 'critical', TRUE, 30),

('bank_card_cn', 'China Bank Card', 'China bank card number (16-19 digits)',
 '(?<!\d)6[02]\d{14,17}(?!\d)',
 'luhn', 0.98, 'partial', '{first4} **** **** {last4}',
 'financial', 'critical', TRUE, 31),

('iban', 'IBAN', 'International Bank Account Number',
 '[A-Z]{2}\d{2}[A-Z0-9]{4}\d{7}(?:[A-Z0-9]?){0,16}',
 'iban', 0.95, 'partial', '{first4}************{last4}',
 'financial', 'high', TRUE, 32),

-- ==================== Network (网络标识) ====================

('ipv4', 'IPv4 Address', 'IPv4 network address',
 '(?<![0-9])(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?)(?![0-9])',
 NULL, 0.99, 'partial', '{first2}.***.***',
 'network', 'low', TRUE, 40),

('ipv6', 'IPv6 Address', 'IPv6 network address',
 '(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}|(?:[0-9a-fA-F]{1,4}:){1,7}:|::(?:[0-9a-fA-F]{1,4}:){0,6}[0-9a-fA-F]{1,4}',
 NULL, 0.95, 'replace', '[IPv6]',
 'network', 'low', TRUE, 41),

('mac_address', 'MAC Address', 'Network interface MAC address',
 '(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}',
 NULL, 0.99, 'partial', '{first2}:**:**:**:**:{last2}',
 'network', 'low', TRUE, 42),

-- ==================== Credential (凭证密钥) ====================

('aws_key', 'AWS Access Key', 'AWS access key ID',
 'AKIA[0-9A-Z]{16}',
 NULL, 0.99, 'replace', '[AWS_KEY]',
 'credential', 'critical', TRUE, 50),

('private_key', 'Private Key', 'RSA/EC private key header',
 '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----',
 NULL, 0.99, 'replace', '[PRIVATE_KEY]',
 'credential', 'critical', TRUE, 51),

('jwt_token', 'JWT Token', 'JSON Web Token',
 'eyJ[A-Za-z0-9_-]*\.eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*',
 NULL, 0.95, 'replace', '[JWT]',
 'credential', 'high', TRUE, 52),

-- ==================== Vehicle (车辆) ====================

('license_plate_cn', 'China License Plate', 'China mainland vehicle license plate',
 '[京津沪渝冀豫云辽黑湘皖鲁新苏浙赣鄂桂甘晋蒙陕吉闽贵粤青藏川宁琼使领][A-Z][A-HJ-NP-Z0-9]{4,5}[A-HJ-NP-Z0-9挂学警港澳]',
 NULL, 0.95, 'partial', '{first2}***{last1}',
 'identity', 'medium', TRUE, 60)

ON CONFLICT (name) DO NOTHING;
