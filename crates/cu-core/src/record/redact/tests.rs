// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording redactor (RT80).

use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{REPLACEMENT_TOKENS, RedactionRule, Redactor, is_valid_chinese_id, passes_luhn};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct FixtureRule {
    id: String,
    pattern: String,
    replacement: String,
    validator: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FixtureObserved {
    rules: Vec<FixtureRule>,
    replacement_tokens: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Fixture {
    observed: FixtureObserved,
}

fn fixture() -> Result<Fixture, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording/redactor.json");
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn rule_as_fixture(rule: &RedactionRule) -> FixtureRule {
    FixtureRule {
        id: rule.id.to_owned(),
        pattern: rule.pattern.to_owned(),
        replacement: rule.replacement.to_owned(),
        validator: rule.validator.map(str::to_owned),
    }
}

fn redact(input: &str) -> String {
    Redactor::new().redact(input)
}

fn assert_redacted(input: &str, expected: &str) {
    assert_eq!(redact(input), expected);
}

fn assert_unchanged(input: &str) {
    assert_eq!(redact(input), input);
}

fn assert_rules_match_fixture(fixture: &Fixture) {
    let actual: Vec<FixtureRule> = Redactor::rules().iter().map(rule_as_fixture).collect();
    assert_eq!(actual, fixture.observed.rules);
    assert_eq!(Redactor::rules().len(), 13);
}

fn assert_replacement_tokens_match_fixture(fixture: &Fixture) {
    let actual: Vec<String> = REPLACEMENT_TOKENS
        .iter()
        .map(|token| (*token).to_owned())
        .collect();
    assert_eq!(actual, fixture.observed.replacement_tokens);
    assert_eq!(REPLACEMENT_TOKENS.len(), 7);
}

fn assert_bearer_rule() {
    assert_redacted(
        "Authorization: Bearer abcdefgh12345678",
        "Authorization:  [REDACTED_BEARER_TOKEN]",
    );
    assert_redacted("bearer\tabcdefgh==", " [REDACTED_BEARER_TOKEN]");
    assert_redacted("Bearer a-b.c_d~e+f/g", " [REDACTED_BEARER_TOKEN]");
    assert_redacted("Bearer abcdefgh:tail", " [REDACTED_BEARER_TOKEN]:tail");
    assert_unchanged("bearerabcdefgh");
}

fn assert_aws_access_key_rule() {
    assert_redacted(
        "key AKIAIOSFODNN7EXAMPLE end",
        "key [REDACTED_AWS_ACCESS_KEY] end",
    );
    assert_redacted("ASIAIOSFODNN7EXAMPLE", "[REDACTED_AWS_ACCESS_KEY]");
    assert_unchanged("AKIA123");
    assert_unchanged("AKIAiosfodnn7example");
}

fn assert_api_key_prefix_rule() {
    let tokens = ["ant", "proj", "live", "test"]
        .map(|prefix| format!("sk-{prefix}-{}", "a".repeat(20)))
        .join(" ");
    assert_redacted(
        &tokens,
        "[REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY]",
    );
    assert_redacted(&format!("sk-{}", "1".repeat(20)), "[REDACTED_API_KEY]");
}

fn assert_github_token_rule() {
    let tokens = ["ghp", "gho", "ghu", "ghs", "ghr"]
        .map(|prefix| format!("{prefix}_{}", "a".repeat(30)))
        .join(" ");
    assert_redacted(
        &tokens,
        "[REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY]",
    );
}

fn assert_github_pat_rule() {
    assert_redacted(
        &format!("github_pat_{}", "a".repeat(22)),
        "[REDACTED_API_KEY]",
    );
}

fn assert_slack_token_rule() {
    let tokens = ["xoxa", "xoxb", "xoxp", "xoxr", "xoxs"]
        .map(|prefix| format!("{prefix}-{}", "a".repeat(10)))
        .join(" ");
    assert_redacted(
        &tokens,
        "[REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY]",
    );
    assert_unchanged(&format!("xoxz-{}", "a".repeat(10)));
    assert_unchanged(&format!("xoxb_{}", "a".repeat(10)));
}

fn assert_google_api_key_rule() {
    assert_redacted(&format!("AIza{}", "A".repeat(35)), "[REDACTED_API_KEY]");
    assert_unchanged("AIza123");
    assert_unchanged(&format!("AIza{}", "!".repeat(35)));
    assert_unchanged("xAIzaAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
}

fn assert_stripe_key_rule() {
    let tokens = ["sk_live", "rk_test", "pk_live"]
        .map(|prefix| format!("{prefix}_{}", "a".repeat(16)))
        .join(" ");
    assert_redacted(
        &tokens,
        "[REDACTED_API_KEY] [REDACTED_API_KEY] [REDACTED_API_KEY]",
    );
    assert_unchanged(&format!("sk_other_{}", "a".repeat(16)));
}

fn assert_jwt_rule() {
    assert_redacted(
        "jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefgh end",
        "jwt [REDACTED_API_KEY] end",
    );
    assert_redacted("eyJ_ab-cd12.eyJ_ef-gh34.ab_cd-ef12", "[REDACTED_API_KEY]");
    assert_unchanged("eyJabc.eyJabc.abc");
}

fn assert_key_value_rule() {
    assert_redacted(
        "password=hunter2\nPASSWORD = \"two words\"\napi-key: 'quoted value'\napi_key=alpha\napikey=beta\nclient_secret=gamma\nclient-secret=delta\nclientsecret=epsilon\npasswd=a\npwd=b\npasscode=c\nsecret=d\naccess_key=e\naccesskey=f\naccess-key=g\naccess_token=h\nauth_token=i\nauth-token=j\nrefresh_token=k\nprivate_key=l\nprivate-key=m\ntoken=n",
        "password=[REDACTED_SECRET]\nPASSWORD = [REDACTED_SECRET]\napi-key: [REDACTED_SECRET]\napi_key=[REDACTED_SECRET]\napikey=[REDACTED_SECRET]\nclient_secret=[REDACTED_SECRET]\nclient-secret=[REDACTED_SECRET]\nclientsecret=[REDACTED_SECRET]\npasswd=[REDACTED_SECRET]\npwd=[REDACTED_SECRET]\npasscode=[REDACTED_SECRET]\nsecret=[REDACTED_SECRET]\naccess_key=[REDACTED_SECRET]\naccesskey=[REDACTED_SECRET]\naccess-key=[REDACTED_SECRET]\naccess_token=[REDACTED_SECRET]\nauth_token=[REDACTED_SECRET]\nauth-token=[REDACTED_SECRET]\nrefresh_token=[REDACTED_SECRET]\nprivate_key=[REDACTED_SECRET]\nprivate-key=[REDACTED_SECRET]\ntoken=[REDACTED_SECRET]",
    );
    assert_redacted(
        "token=abc,def;ghi&jkl",
        "token=[REDACTED_SECRET],def;ghi&jkl",
    );
    assert_redacted("token=a;b", "token=[REDACTED_SECRET];b");
    assert_redacted("token=a&b", "token=[REDACTED_SECRET]&b");
    assert_redacted("token=a\"b", "token=[REDACTED_SECRET]\"b");
    assert_redacted("token=a'b", "token=[REDACTED_SECRET]'b");
    assert_redacted("token=a b", "token=[REDACTED_SECRET] b");
    assert_unchanged("password hunter2");
    assert_unchanged("password=");
    assert_unchanged("password=\"unterminated");
    assert_unchanged("password=\"unterminated\nnext line");
    assert_unchanged("password='unterminated");
}

fn assert_national_id_rule() {
    assert_redacted("ID 11010519491231002X.", "ID [REDACTED_ID_NUMBER].");
    assert_redacted("11010519491231002x", "[REDACTED_ID_NUMBER]");
    assert_unchanged("110105194912310021");
    assert_unchanged("x11010519491231002X");
    assert_unchanged("11010519491231002Xa");
    assert_unchanged("1101051949123100AB");
    assert_unchanged("11010519491231002Y");
    assert_unchanged("1234567890");
}

fn assert_phone_rule() {
    assert_redacted("call 13800138000 now", "call [REDACTED_PHONE] now");
    let tokens = [
        "+8613800138000",
        "+86 13800138000",
        "+86-13800138000",
        "8613800138000",
    ]
    .join(" ");
    assert_redacted(
        &tokens,
        "[REDACTED_PHONE] [REDACTED_PHONE] [REDACTED_PHONE] [REDACTED_PHONE]",
    );
    assert_unchanged("12800138000");
    assert_unchanged("1380013800");
    assert_unchanged("138001380001");
    assert_unchanged("1380013800x");
}

fn assert_credit_card_rule() {
    assert_redacted("pay 4111111111111111 now", "pay [REDACTED_CREDIT_CARD] now");
    assert_redacted("4111 1111 1111 1111", "[REDACTED_CREDIT_CARD]");
    assert_redacted("4111-1111-1111-1111", "[REDACTED_CREDIT_CARD]");
    assert_unchanged("4111111111111112");
    assert_unchanged("411111111111");
    assert_unchanged("41111111111111111111");
}

fn assert_ordered_application() {
    assert_redacted(
        "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefgh",
        " [REDACTED_BEARER_TOKEN]",
    );
    assert_redacted("token=13800138000", "token=[REDACTED_SECRET]");
    assert_redacted(
        &format!("token=ghp_{}", "a".repeat(30)),
        "token=[REDACTED_API_KEY]",
    );
}

fn assert_redact_methods() {
    let redactor = Redactor::new();
    assert_eq!(redactor.redact_opt(None), None);
    assert_eq!(
        redactor.redact_opt(Some("password=x".to_owned())),
        Some("password=[REDACTED_SECRET]".to_owned())
    );
    assert_eq!(
        redactor.redact_opt(Some("clean".to_owned())),
        Some("clean".to_owned())
    );
    assert_eq!(redactor.redact(""), "");
    assert_eq!(redactor.redact_lines(""), "");
    let input = "password=alpha\nclean line\nBearer abcdefgh12345678\n";
    let expected = "password=[REDACTED_SECRET]\nclean line\n [REDACTED_BEARER_TOKEN]\n";
    assert_eq!(redactor.redact_lines(input), expected);
    let lines = "password=a\nBearer abcdefgh12";
    let expected_lines = format!(
        "{}\n{}",
        redactor.redact("password=a"),
        redactor.redact("Bearer abcdefgh12")
    );
    assert_eq!(redactor.redact_lines(lines), expected_lines);
}

fn assert_no_plaintext_left() {
    let api_key = format!("sk-{}", "a".repeat(20));
    let github = format!("ghp_{}", "b".repeat(30));
    let pat = format!("github_pat_{}", "c".repeat(22));
    let slack = format!("xoxb-{}", "d".repeat(10));
    let google = format!("AIza{}", "E".repeat(35));
    let stripe = format!("sk_live_{}", "f".repeat(16));
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefgh".to_owned();
    let secret = "hunter2-secret".to_owned();
    let national = "11010519491231002X".to_owned();
    let phone = "13800138000".to_owned();
    let card = "4111111111111111".to_owned();
    let input = format!(
        "Bearer abcdefgh12345678 AKIAIOSFODNN7EXAMPLE {api_key} {github} {pat} {slack} {google} {stripe} {jwt} password={secret} {national} {phone} {card}"
    );
    let redacted = redact(&input);
    let samples = [
        "abcdefgh12345678",
        "AKIAIOSFODNN7EXAMPLE",
        api_key.as_str(),
        github.as_str(),
        pat.as_str(),
        slack.as_str(),
        google.as_str(),
        stripe.as_str(),
        jwt.as_str(),
        secret.as_str(),
        national.as_str(),
        phone.as_str(),
        card.as_str(),
    ];
    assert!(samples.iter().all(|sample| !redacted.contains(sample)));
    assert!(redacted.contains("[REDACTED_BEARER_TOKEN]"));
    assert!(redacted.contains("[REDACTED_AWS_ACCESS_KEY]"));
    assert!(redacted.contains("[REDACTED_API_KEY]"));
    assert!(redacted.contains("[REDACTED_SECRET]"));
    assert!(redacted.contains("[REDACTED_ID_NUMBER]"));
    assert!(redacted.contains("[REDACTED_PHONE]"));
    assert!(redacted.contains("[REDACTED_CREDIT_CARD]"));
}

#[test]
fn rec09_redactor_rules() -> TestResult {
    let fixture = fixture()?;
    assert_rules_match_fixture(&fixture);
    assert_replacement_tokens_match_fixture(&fixture);
    assert_bearer_rule();
    assert_aws_access_key_rule();
    assert_api_key_prefix_rule();
    assert_github_token_rule();
    assert_github_pat_rule();
    assert_slack_token_rule();
    assert_google_api_key_rule();
    assert_stripe_key_rule();
    assert_jwt_rule();
    assert_key_value_rule();
    assert_national_id_rule();
    assert_phone_rule();
    assert_credit_card_rule();
    assert_ordered_application();
    assert_redact_methods();
    assert_no_plaintext_left();
    Ok(())
}

#[test]
fn test_redact_bearer_requires_eight_token_chars() {
    assert_unchanged("Bearer abcdefg");
    assert_redacted("Bearer abcdefgh", " [REDACTED_BEARER_TOKEN]");
}

#[test]
fn test_redact_api_key_prefix_requires_twenty_chars() {
    assert_unchanged("sk-1234567890123456789");
    assert_redacted("sk-12345678901234567890", "[REDACTED_API_KEY]");
}

#[test]
fn test_redact_github_token_requires_thirty_chars() {
    assert_unchanged(&format!("ghp_{}", "a".repeat(29)));
    assert_redacted(&format!("ghp_{}", "a".repeat(30)), "[REDACTED_API_KEY]");
}

#[test]
fn test_redact_github_token_requires_trailing_word_boundary() {
    assert_unchanged(&format!("ghp_{}_", "a".repeat(30)));
}

#[test]
fn test_redact_github_pat_requires_twenty_two_chars() {
    assert_unchanged(&format!("github_pat_{}", "a".repeat(21)));
    assert_redacted(
        &format!("github_pat_{}", "a".repeat(22)),
        "[REDACTED_API_KEY]",
    );
}

#[test]
fn test_redact_slack_token_requires_ten_chars() {
    assert_unchanged(&format!("xoxb-{}", "a".repeat(9)));
    assert_redacted(&format!("xoxb-{}", "a".repeat(10)), "[REDACTED_API_KEY]");
}

#[test]
fn test_redact_google_api_key_requires_thirty_five_chars_and_boundary() {
    assert_unchanged(&format!("AIza{}", "A".repeat(34)));
    assert_unchanged(&format!("AIza{}", "A".repeat(36)));
    assert_redacted(&format!("AIza{}", "A".repeat(35)), "[REDACTED_API_KEY]");
}

#[test]
fn test_redact_stripe_key_requires_sixteen_chars() {
    assert_unchanged(&format!("sk_live_{}", "a".repeat(15)));
    assert_redacted(&format!("sk_live_{}", "a".repeat(16)), "[REDACTED_API_KEY]");
}

#[test]
fn test_redact_jwt_requires_eight_char_segments() {
    assert_unchanged("eyJhbGciOiJ.eyJzdWIiOi.abcdefg");
    assert_redacted("eyJhbGciOiJ.eyJzdWIiOi.abcdefgh", "[REDACTED_API_KEY]");
}

#[test]
fn test_redact_word_boundaries_block_embedded_token_literals() {
    assert_unchanged("xAKIAIOSFODNN7EXAMPLE");
    assert_unchanged("AKIAIOSFODNN7EXAMPLEa");
    assert_unchanged("xsk-12345678901234567890");
    assert_unchanged("xeyJhbGciOiJ.eyJzdWIiOi.abcdefgh");
}

#[test]
fn test_redact_validators_reject_and_accept_boundaries() {
    assert!(is_valid_chinese_id("11010519491231002X"));
    assert!(is_valid_chinese_id("11010519491231002x"));
    assert!(is_valid_chinese_id("110105194912310003"));
    assert!(!is_valid_chinese_id(""));
    assert!(!is_valid_chinese_id("1101051949123100"));
    assert!(!is_valid_chinese_id("A1010519491231002X"));
    assert!(!is_valid_chinese_id("11010519491231002Y"));
    assert!(!is_valid_chinese_id("110105194912310021"));
    assert!(passes_luhn("4111111111111111"));
    assert!(passes_luhn("4111 1111 1111 1111"));
    assert!(passes_luhn("5555555555554444"));
    assert!(!passes_luhn("4111111111111112"));
    assert!(!passes_luhn(""));
    assert!(!passes_luhn("4111a11111111111"));
}

#[test]
fn test_redact_multiple_matches_keep_order_and_plain_gaps() {
    assert_redacted(
        "a 4111111111111111 b 13800138000 c",
        "a [REDACTED_CREDIT_CARD] b [REDACTED_PHONE] c",
    );
}
