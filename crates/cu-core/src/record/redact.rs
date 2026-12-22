// SPDX-License-Identifier: LicenseRef-Proprietary

//! The recording redactor (RT80).
//!
//! [`Redactor`] implements the 13 ordered English-script rules recovered from
//! the U-41 fixture (`redactor.json`): bearer tokens, AWS access keys, API key
//! prefixes, GitHub tokens and PATs, Slack tokens, Google API keys, Stripe
//! keys, JWTs, the English key-value secret rule, Chinese national IDs,
//! phone numbers and credit cards. The source's one CJK key-value rule is
//! excluded by the English-only product decision, and no fallback redactor
//! ships.
//!
//! The Swift `Redactor.redact(String)`, `redact(String?)` and
//! `redactLines(String)` entry points map to [`Redactor::redact`],
//! [`Redactor::redact_opt`] and [`Redactor::redact_lines`].
//! `Redactor.isValidChineseID` maps to [`is_valid_chinese_id`] and
//! `passesLuhn` maps to [`passes_luhn`]. Rules run in fixture order and
//! earlier rules win over overlapping later rules. Redaction runs only on the
//! recording write path (`EventProjector::project`), never on read.
//!
//! The fixture patterns use look-behind and look-ahead assertions that the
//! canonical `regex` crate does not support, so each rule is a small
//! byte-scanner with the same character classes and boundaries. The pattern
//! strings stay in [`RULES`] so the fixture comparison stays byte-exact.

/// The bearer-token replacement token from the fixture.
const BEARER_TOKEN: &str = " [REDACTED_BEARER_TOKEN]";

/// The AWS access-key replacement token from the fixture.
const AWS_TOKEN: &str = "[REDACTED_AWS_ACCESS_KEY]";

/// The API-key family replacement token from the fixture.
const API_KEY_TOKEN: &str = "[REDACTED_API_KEY]";

/// The key-value secret replacement token from the fixture.
const SECRET_TOKEN: &str = "[REDACTED_SECRET]";

/// The national-ID replacement token from the fixture.
const ID_NUMBER_TOKEN: &str = "[REDACTED_ID_NUMBER]";

/// The phone-number replacement token from the fixture.
const PHONE_TOKEN: &str = "[REDACTED_PHONE]";

/// The credit-card replacement token from the fixture.
const CREDIT_CARD_TOKEN: &str = "[REDACTED_CREDIT_CARD]";

/// The prose replacement description the fixture records for the key-value rule.
const KEY_VALUE_REPLACEMENT: &str =
    "replacement built from the matched key/separator and [REDACTED_SECRET]";

/// The seven replacement tokens recovered from the U-41 fixture.
pub const REPLACEMENT_TOKENS: [&str; 7] = [
    BEARER_TOKEN,
    AWS_TOKEN,
    API_KEY_TOKEN,
    SECRET_TOKEN,
    ID_NUMBER_TOKEN,
    PHONE_TOKEN,
    CREDIT_CARD_TOKEN,
];

/// One ordered redaction rule recovered from the U-41 fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactionRule {
    /// The fixture rule id.
    pub id: &'static str,
    /// The fixture pattern text.
    pub pattern: &'static str,
    /// The fixture replacement text or description.
    pub replacement: &'static str,
    /// The fixture validator name, when the rule is validator-gated.
    pub validator: Option<&'static str>,
}

/// The 13 ordered English-script rules recovered from the U-41 fixture.
pub const RULES: [RedactionRule; 13] = [
    RedactionRule {
        id: "bearer",
        pattern: r"(?i)\b(bearer)[ \t]+[A-Za-z0-9\-._~+/]{8,}=*",
        replacement: BEARER_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "aws_access_key",
        pattern: r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
        replacement: AWS_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "api_key_prefix",
        pattern: r"\bsk-(?:ant-|proj-|live-|test-)?[A-Za-z0-9_\-]{20,}",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "github_token",
        pattern: r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{30,}\b",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "github_pat",
        pattern: r"\bgithub_pat_[A-Za-z0-9_]{22,}",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "slack_token",
        pattern: r"\bxox[abprs]-[A-Za-z0-9\-]{10,}",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "google_api_key",
        pattern: r"\bAIza[0-9A-Za-z\-_]{35}\b",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "stripe_key",
        pattern: r"\b(?:sk|rk|pk)_(?:live|test)_[A-Za-z0-9]{16,}",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "jwt",
        pattern: r"\beyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}",
        replacement: API_KEY_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "key_value_secret_en",
        pattern: r#"(?i)\b(password|passwd|pwd|passcode|secret|client[_\-]?secret|api[_\-]?key|access[_\-]?key|access[_\-]?token|auth[_\-]?token|refresh[_\-]?token|private[_\-]?key|token)([ \t]*[:=][ \t]*)("[^"\n]*"|'[^'\n]*'|[^\s,;&"']+)"#,
        replacement: KEY_VALUE_REPLACEMENT,
        validator: None,
    },
    RedactionRule {
        id: "national_id",
        pattern: r"(?<![0-9A-Za-z])[1-9][0-9]{16}[0-9Xx](?![0-9A-Za-z])",
        replacement: ID_NUMBER_TOKEN,
        validator: Some("isValidChineseID"),
    },
    RedactionRule {
        id: "phone",
        pattern: r"(?<![0-9])(?:\+?86[ \-]?)?1[3-9][0-9]{9}(?![0-9])",
        replacement: PHONE_TOKEN,
        validator: None,
    },
    RedactionRule {
        id: "credit_card",
        pattern: r"(?<![0-9])[0-9](?:[ \-]?[0-9]){12,18}(?![0-9])",
        replacement: CREDIT_CARD_TOKEN,
        validator: Some("passesLuhn"),
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuleKind {
    Bearer,
    AwsAccessKey,
    ApiKeyPrefix,
    GithubToken,
    GithubPat,
    SlackToken,
    GoogleApiKey,
    StripeKey,
    Jwt,
    KeyValueSecretEn,
    NationalId,
    Phone,
    CreditCard,
}

const RULE_KINDS: [RuleKind; 13] = [
    RuleKind::Bearer,
    RuleKind::AwsAccessKey,
    RuleKind::ApiKeyPrefix,
    RuleKind::GithubToken,
    RuleKind::GithubPat,
    RuleKind::SlackToken,
    RuleKind::GoogleApiKey,
    RuleKind::StripeKey,
    RuleKind::Jwt,
    RuleKind::KeyValueSecretEn,
    RuleKind::NationalId,
    RuleKind::Phone,
    RuleKind::CreditCard,
];

/// The record redactor over the ordered fixture rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Redactor;

impl Redactor {
    /// Create the stateless redactor.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Return the 13 ordered English-script rules from U-41.
    #[must_use]
    pub const fn rules() -> &'static [RedactionRule] {
        &RULES
    }

    /// Return the seven replacement tokens from U-41.
    #[must_use]
    pub const fn replacement_tokens() -> &'static [&'static str] {
        &REPLACEMENT_TOKENS
    }

    /// Redact one string through the 13 ordered rules.
    #[must_use]
    pub fn redact(&self, input: &str) -> String {
        let mut accepted: Vec<MatchSpan> = Vec::new();
        for (_, kind) in RULES.iter().zip(RULE_KINDS) {
            for candidate in rule_matches(kind, input) {
                let overlaps = accepted.iter().any(|existing| {
                    candidate.start < existing.end && existing.start < candidate.end
                });
                if !overlaps {
                    accepted.push(candidate);
                }
            }
        }
        accepted.sort_by_key(|span| span.start);
        let mut output = String::with_capacity(input.len());
        let mut cursor = 0_usize;
        for span in accepted {
            output.push_str(input.get(cursor..span.start).unwrap_or(""));
            output.push_str(&span.replacement);
            cursor = span.end;
        }
        output.push_str(input.get(cursor..).unwrap_or(""));
        output
    }

    /// Redact an optional string, preserving `None`.
    #[must_use]
    pub fn redact_opt(&self, input: Option<String>) -> Option<String> {
        input.map(|text| self.redact(&text))
    }

    /// Redact each `\n`-separated line through [`Redactor::redact`].
    #[must_use]
    pub fn redact_lines(&self, input: &str) -> String {
        input
            .split('\n')
            .map(|line| self.redact(line))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Validate a Chinese resident identity number checksum (`isValidChineseID`).
#[must_use]
pub fn is_valid_chinese_id(value: &str) -> bool {
    const WEIGHTS: [u32; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
    const CHECK: [u8; 11] = *b"10X98765432";
    let bytes = value.as_bytes();
    let Some((last, prefix)) = bytes.split_last() else {
        return false;
    };
    if prefix.len() != 17 {
        return false;
    }
    if !(last.is_ascii_digit() || matches!(last, b'X' | b'x')) {
        return false;
    }
    let mut sum = 0_u32;
    for (digit, weight) in prefix.iter().zip(WEIGHTS) {
        if !digit.is_ascii_digit() {
            return false;
        }
        let contribution = u32::from(digit - b'0').saturating_mul(weight);
        sum = sum.saturating_add(contribution);
    }
    let index = usize::try_from(sum % 11).unwrap_or(0_usize);
    CHECK
        .get(index)
        .is_some_and(|check| last.to_ascii_uppercase() == *check)
}

/// Validate a digit string with the Luhn checksum (`passesLuhn`).
///
/// Spaces and hyphens are ignored; any other non-digit character fails.
#[must_use]
pub fn passes_luhn(value: &str) -> bool {
    let mut sum = 0_u32;
    let mut double = false;
    let mut digits = 0_usize;
    for byte in value.bytes().rev() {
        match byte {
            b' ' | b'-' => {}
            b'0'..=b'9' => {
                let mut digit = u32::from(byte - b'0');
                if double {
                    digit = digit.saturating_mul(2);
                    if digit > 9 {
                        digit -= 9;
                    }
                }
                sum = sum.saturating_add(digit);
                double = !double;
                digits = digits.saturating_add(1);
            }
            _ => return false,
        }
    }
    digits > 0 && sum % 10 == 0
}

struct MatchSpan {
    start: usize,
    end: usize,
    replacement: String,
}

impl MatchSpan {
    fn new(start: usize, end: usize, replacement: &str) -> Self {
        Self {
            start,
            end,
            replacement: replacement.to_owned(),
        }
    }
}

enum RuleHit {
    Match(MatchSpan),
    Skip(usize),
    Miss,
}

fn from_option(span: Option<MatchSpan>) -> RuleHit {
    span.map_or(RuleHit::Miss, RuleHit::Match)
}

fn rule_matches(kind: RuleKind, input: &str) -> Vec<MatchSpan> {
    let mut matches = Vec::new();
    let mut index = 0_usize;
    while let Some(ch) = char_at(input, index) {
        match match_rule(kind, input, index) {
            RuleHit::Match(span) => {
                index = span.end;
                matches.push(span);
            }
            RuleHit::Skip(end) => index = end,
            RuleHit::Miss => index = index.saturating_add(ch.len_utf8()),
        }
    }
    matches
}

fn match_rule(kind: RuleKind, text: &str, index: usize) -> RuleHit {
    match kind {
        RuleKind::Bearer => from_option(match_bearer(text, index)),
        RuleKind::AwsAccessKey => from_option(match_aws_access_key(text, index)),
        RuleKind::ApiKeyPrefix => from_option(match_api_key_prefix(text, index)),
        RuleKind::GithubToken => from_option(match_github_token(text, index)),
        RuleKind::GithubPat => from_option(match_github_pat(text, index)),
        RuleKind::SlackToken => from_option(match_slack_token(text, index)),
        RuleKind::GoogleApiKey => from_option(match_google_api_key(text, index)),
        RuleKind::StripeKey => from_option(match_stripe_key(text, index)),
        RuleKind::Jwt => from_option(match_jwt(text, index)),
        RuleKind::KeyValueSecretEn => from_option(match_key_value(text, index)),
        RuleKind::NationalId => match_national_id(text, index),
        RuleKind::Phone => from_option(match_phone(text, index)),
        RuleKind::CreditCard => match_credit_card(text, index),
    }
}

fn byte_at(text: &str, index: usize) -> u8 {
    text.as_bytes().get(index).copied().unwrap_or_default()
}

fn char_at(text: &str, index: usize) -> Option<char> {
    text.get(index..).and_then(|rest| rest.chars().next())
}

fn char_before(text: &str, index: usize) -> Option<char> {
    text.get(..index).and_then(|head| head.chars().next_back())
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_word_boundary(text: &str, index: usize) -> bool {
    let before = char_before(text, index).is_some_and(is_word_char);
    let after = char_at(text, index).is_some_and(is_word_char);
    before != after
}

fn preceded_by_ascii_alnum(text: &str, index: usize) -> bool {
    char_before(text, index).is_some_and(|ch| ch.is_ascii_alphanumeric())
}

fn followed_by_ascii_alnum(text: &str, index: usize) -> bool {
    char_at(text, index).is_some_and(|ch| ch.is_ascii_alphanumeric())
}

fn preceded_by_ascii_digit(text: &str, index: usize) -> bool {
    char_before(text, index).is_some_and(|ch| ch.is_ascii_digit())
}

fn followed_by_ascii_digit(text: &str, index: usize) -> bool {
    char_at(text, index).is_some_and(|ch| ch.is_ascii_digit())
}

fn starts_with(text: &str, index: usize, literal: &str) -> bool {
    let end = index.saturating_add(literal.len());
    text.get(index..end).is_some_and(|part| part == literal)
}

fn starts_with_ignore_ascii_case(text: &str, index: usize, literal: &str) -> bool {
    let end = index.saturating_add(literal.len());
    text.get(index..end)
        .is_some_and(|part| part.eq_ignore_ascii_case(literal))
}

fn matching_prefix(text: &str, index: usize, prefixes: &[&str]) -> Option<usize> {
    prefixes
        .iter()
        .find(|prefix| starts_with(text, index, prefix))
        .map(|prefix| prefix.len())
}

fn scan_while(text: &str, start: usize, predicate: impl Fn(u8) -> bool) -> usize {
    let bytes = text.as_bytes();
    let mut index = start;
    while let Some(&byte) = bytes.get(index) {
        if !predicate(byte) {
            break;
        }
        index = index.saturating_add(1);
    }
    index
}

fn is_bearer_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'+' | b'/')
}

fn is_api_key_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

fn is_jwt_segment_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

fn match_bearer(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) || !starts_with_ignore_ascii_case(text, index, "bearer") {
        return None;
    }
    let after = index.saturating_add("bearer".len());
    let token_start = scan_while(text, after, |byte| byte == b' ' || byte == b'\t');
    if token_start == after {
        return None;
    }
    let token_end = scan_while(text, token_start, is_bearer_token_byte);
    if token_end < token_start.saturating_add(8) {
        return None;
    }
    let end = scan_while(text, token_end, |byte| byte == b'=');
    Some(MatchSpan::new(index, end, BEARER_TOKEN))
}

fn match_aws_access_key(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) {
        return None;
    }
    let prefix_len = matching_prefix(text, index, &["AKIA", "ASIA"])?;
    let start = index.saturating_add(prefix_len);
    let end = start.saturating_add(16);
    let body = text.get(start..end)?;
    let valid = body
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    if !valid || !is_word_boundary(text, end) {
        return None;
    }
    Some(MatchSpan::new(index, end, AWS_TOKEN))
}

fn match_api_key_prefix(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) || !starts_with(text, index, "sk-") {
        return None;
    }
    let token_start = index.saturating_add("sk-".len());
    let end = scan_while(text, token_start, is_api_key_byte);
    if end < token_start.saturating_add(20) {
        return None;
    }
    Some(MatchSpan::new(index, end, API_KEY_TOKEN))
}

fn match_github_token(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) {
        return None;
    }
    let prefix_len = matching_prefix(text, index, &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"])?;
    let token_start = index.saturating_add(prefix_len);
    let end = scan_while(text, token_start, |byte| byte.is_ascii_alphanumeric());
    let long_enough = end >= token_start.saturating_add(30);
    if !long_enough || !is_word_boundary(text, end) {
        return None;
    }
    Some(MatchSpan::new(index, end, API_KEY_TOKEN))
}

fn match_github_pat(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) || !starts_with(text, index, "github_pat_") {
        return None;
    }
    let token_start = index.saturating_add("github_pat_".len());
    let end = scan_while(text, token_start, |byte| {
        byte.is_ascii_alphanumeric() || byte == b'_'
    });
    if end < token_start.saturating_add(22) {
        return None;
    }
    Some(MatchSpan::new(index, end, API_KEY_TOKEN))
}

fn match_slack_token(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) || !starts_with(text, index, "xox") {
        return None;
    }
    let variant = byte_at(text, index.saturating_add(3));
    if !matches!(variant, b'a' | b'b' | b'p' | b'r' | b's') {
        return None;
    }
    let dash = byte_at(text, index.saturating_add(4));
    if dash != b'-' {
        return None;
    }
    let token_start = index.saturating_add(5);
    let end = scan_while(text, token_start, |byte| {
        byte.is_ascii_alphanumeric() || byte == b'-'
    });
    if end < token_start.saturating_add(10) {
        return None;
    }
    Some(MatchSpan::new(index, end, API_KEY_TOKEN))
}

fn match_google_api_key(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) || !starts_with(text, index, "AIza") {
        return None;
    }
    let start = index.saturating_add("AIza".len());
    let end = start.saturating_add(35);
    let body = text.get(start..end)?;
    let valid = body
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    if !valid || !is_word_boundary(text, end) {
        return None;
    }
    Some(MatchSpan::new(index, end, API_KEY_TOKEN))
}

fn match_stripe_key(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) {
        return None;
    }
    let prefix_len = matching_prefix(text, index, &["sk_", "rk_", "pk_"])?;
    let method_start = index.saturating_add(prefix_len);
    let method_len = matching_prefix(text, method_start, &["live_", "test_"])?;
    let token_start = method_start.saturating_add(method_len);
    let end = scan_while(text, token_start, |byte| byte.is_ascii_alphanumeric());
    if end < token_start.saturating_add(16) {
        return None;
    }
    Some(MatchSpan::new(index, end, API_KEY_TOKEN))
}

fn match_jwt(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) || !starts_with(text, index, "eyJ") {
        return None;
    }
    let first_start = index.saturating_add("eyJ".len());
    let first_end = scan_while(text, first_start, is_jwt_segment_byte);
    if first_end < first_start.saturating_add(8) || byte_at(text, first_end) != b'.' {
        return None;
    }
    let second_start = first_end.saturating_add(1);
    let second_end = scan_while(text, second_start, is_jwt_segment_byte);
    if second_end < second_start.saturating_add(8) || byte_at(text, second_end) != b'.' {
        return None;
    }
    let third_start = second_end.saturating_add(1);
    let third_end = scan_while(text, third_start, is_jwt_segment_byte);
    if third_end < third_start.saturating_add(8) {
        return None;
    }
    Some(MatchSpan::new(index, third_end, API_KEY_TOKEN))
}

const SIMPLE_SECRET_KEYS: [&str; 5] = ["password", "passwd", "pwd", "passcode", "secret"];

const SEPARATED_SECRET_KEYS: [(&str, &str); 7] = [
    ("client", "secret"),
    ("api", "key"),
    ("access", "key"),
    ("access", "token"),
    ("auth", "token"),
    ("refresh", "token"),
    ("private", "key"),
];

fn key_value_key_end(text: &str, index: usize) -> Option<usize> {
    for key in SIMPLE_SECRET_KEYS {
        if starts_with_ignore_ascii_case(text, index, key) {
            return Some(index.saturating_add(key.len()));
        }
    }
    for (head, tail) in SEPARATED_SECRET_KEYS {
        if !starts_with_ignore_ascii_case(text, index, head) {
            continue;
        }
        let head_end = index.saturating_add(head.len());
        let separator_len = match byte_at(text, head_end) {
            b'_' | b'-' => 1_usize,
            _ => 0_usize,
        };
        let tail_start = head_end.saturating_add(separator_len);
        if starts_with_ignore_ascii_case(text, tail_start, tail) {
            return Some(tail_start.saturating_add(tail.len()));
        }
    }
    if starts_with_ignore_ascii_case(text, index, "token") {
        return Some(index.saturating_add("token".len()));
    }
    None
}

fn quoted_value_end(text: &str, start: usize, quote: u8) -> Option<usize> {
    let mut index = start.saturating_add(1);
    loop {
        let byte = byte_at(text, index);
        if byte == quote {
            return Some(index.saturating_add(1));
        }
        if byte == b'\n' || byte == 0 {
            return None;
        }
        index = index.saturating_add(1);
    }
}

fn unquoted_value_end(text: &str, start: usize) -> Option<usize> {
    let mut index = start;
    let mut count = 0_usize;
    while let Some(ch) = char_at(text, index) {
        if ch.is_whitespace() || matches!(ch, ',' | ';' | '&' | '"' | '\'') {
            break;
        }
        index = index.saturating_add(ch.len_utf8());
        count = count.saturating_add(1);
    }
    (count > 0).then_some(index)
}

fn key_value_value_end(text: &str, start: usize) -> Option<usize> {
    match byte_at(text, start) {
        b'"' => quoted_value_end(text, start, b'"'),
        b'\'' => quoted_value_end(text, start, b'\''),
        0 => None,
        _ => unquoted_value_end(text, start),
    }
}

fn match_key_value(text: &str, index: usize) -> Option<MatchSpan> {
    if !is_word_boundary(text, index) {
        return None;
    }
    let key_end = key_value_key_end(text, index)?;
    let separator_start = scan_while(text, key_end, |byte| byte == b' ' || byte == b'\t');
    let separator = byte_at(text, separator_start);
    if separator != b':' && separator != b'=' {
        return None;
    }
    let value_start = scan_while(text, separator_start.saturating_add(1), |byte| {
        byte == b' ' || byte == b'\t'
    });
    let value_end = key_value_value_end(text, value_start)?;
    let prefix = text.get(index..value_start).unwrap_or("");
    let mut replacement = String::with_capacity(prefix.len() + SECRET_TOKEN.len());
    replacement.push_str(prefix);
    replacement.push_str(SECRET_TOKEN);
    Some(MatchSpan {
        start: index,
        end: value_end,
        replacement,
    })
}

fn match_national_id(text: &str, index: usize) -> RuleHit {
    if preceded_by_ascii_alnum(text, index) {
        return RuleHit::Miss;
    }
    let first = byte_at(text, index);
    if !(b'1'..=b'9').contains(&first) {
        return RuleHit::Miss;
    }
    let end = index.saturating_add(18);
    let Some(candidate) = text.get(index..end) else {
        return RuleHit::Miss;
    };
    let bytes = candidate.as_bytes();
    let digits_valid = bytes
        .get(1..17)
        .is_some_and(|digits| digits.iter().all(|byte| byte.is_ascii_digit()));
    let last_valid = bytes
        .get(17)
        .is_some_and(|byte| byte.is_ascii_digit() || matches!(byte, b'X' | b'x'));
    if !digits_valid || !last_valid || followed_by_ascii_alnum(text, end) {
        return RuleHit::Miss;
    }
    if is_valid_chinese_id(candidate) {
        RuleHit::Match(MatchSpan::new(index, end, ID_NUMBER_TOKEN))
    } else {
        RuleHit::Skip(end)
    }
}

fn skip_phone_separator(text: &str, index: usize) -> usize {
    match byte_at(text, index) {
        b' ' | b'-' => index.saturating_add(1),
        _ => index,
    }
}

fn phone_core_start(text: &str, index: usize) -> usize {
    if starts_with(text, index, "+86") {
        return skip_phone_separator(text, index.saturating_add(3));
    }
    if starts_with(text, index, "86") {
        return skip_phone_separator(text, index.saturating_add(2));
    }
    index
}

fn phone_core_end(text: &str, start: usize) -> Option<usize> {
    if byte_at(text, start) != b'1' {
        return None;
    }
    let second = byte_at(text, start.saturating_add(1));
    if !(b'3'..=b'9').contains(&second) {
        return None;
    }
    let end = start.saturating_add(11);
    let body = text.get(start..end)?;
    if !body.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(end)
}

fn match_phone(text: &str, index: usize) -> Option<MatchSpan> {
    if preceded_by_ascii_digit(text, index) {
        return None;
    }
    let core_start = phone_core_start(text, index);
    let end = phone_core_end(text, core_start)?;
    if followed_by_ascii_digit(text, end) {
        return None;
    }
    Some(MatchSpan::new(index, end, PHONE_TOKEN))
}

fn match_credit_card(text: &str, index: usize) -> RuleHit {
    if preceded_by_ascii_digit(text, index) {
        return RuleHit::Miss;
    }
    let first = byte_at(text, index);
    if !first.is_ascii_digit() {
        return RuleHit::Miss;
    }
    let mut ends = Vec::new();
    let mut cursor = index.saturating_add(1);
    let mut repetitions = 0_usize;
    while repetitions < 18 {
        let mut next = cursor;
        if matches!(byte_at(text, next), b' ' | b'-') {
            next = next.saturating_add(1);
        }
        let digit = byte_at(text, next);
        if !digit.is_ascii_digit() {
            break;
        }
        cursor = next.saturating_add(1);
        repetitions = repetitions.saturating_add(1);
        if repetitions >= 12 {
            ends.push(cursor);
        }
    }
    let Some(end) = ends
        .iter()
        .rev()
        .copied()
        .find(|end| !followed_by_ascii_digit(text, *end))
    else {
        return RuleHit::Miss;
    };
    let candidate = text.get(index..end).unwrap_or("");
    if passes_luhn(candidate) {
        RuleHit::Match(MatchSpan::new(index, end, CREDIT_CARD_TOKEN))
    } else {
        RuleHit::Skip(end)
    }
}

#[cfg(test)]
mod tests;
