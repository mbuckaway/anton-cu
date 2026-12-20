// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the per-user install paths and the token file.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{DATA_DIR_ENV, FILE_MODE, InstallPaths, PathsError, ROOT_MODE};
use crate::uds::approval::{APPROVAL_SECRET_LEN, ApprovalSecret, ApprovalSecretError};
use crate::uds::token::{TOKEN_LEN, Token, TokenError};

const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";
const APPROVAL_TEXT: &str = "fedcba98-7654-3210-fedc-ba9876543210";

fn temp_root(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "anton-cu-paths-{label}-{}-{serial}",
        std::process::id()
    ))
}

fn token() -> Result<Token, Box<dyn std::error::Error>> {
    Ok(Token::parse(TOKEN_TEXT.as_bytes())?)
}

fn approval() -> Result<ApprovalSecret, Box<dyn std::error::Error>> {
    Ok(ApprovalSecret::parse(APPROVAL_TEXT.as_bytes())?)
}

#[test]
fn uds32_state_paths_anton_cu() {
    // Arrange
    let home = Path::new("/Users/ada");
    let root = Path::new("/Users/ada/Library/Application Support/AntonCU");

    // Act
    let paths = InstallPaths::resolve(|_| None, home);

    // Assert
    assert_eq!(paths.state_root(), root);
    assert_eq!(paths.runtime_socket(), root.join("runtime.sock"));
    assert_eq!(paths.runtime_token(), root.join("runtime.token"));
    assert_eq!(paths.runtime_approval(), root.join("runtime.approval"));
    assert_eq!(paths.runtime_lock(), root.join("runtime.sock.lock"));
}

#[test]
fn test_paths_override_replaces_state_root() {
    // Arrange
    let home = Path::new("/Users/ada");

    // Act
    let paths = InstallPaths::resolve(
        |name| (name == DATA_DIR_ENV).then(|| "/tmp/anton-cu".to_owned()),
        home,
    );

    // Assert
    assert_eq!(paths.state_root(), Path::new("/tmp/anton-cu"));
}

#[test]
fn test_paths_empty_override_falls_back_to_home() {
    // Arrange
    let home = Path::new("/Users/ada");

    // Act
    let paths = InstallPaths::resolve(|_| Some(String::new()), home);

    // Assert
    assert_eq!(
        paths.state_root(),
        Path::new("/Users/ada/Library/Application Support/AntonCU")
    );
}

#[test]
fn test_paths_ensure_root_creates_0700() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("root");
    let paths = InstallPaths::new(&root);

    // Act
    paths.ensure_root()?;

    // Assert
    let mode = fs::metadata(paths.state_root())?.permissions().mode() & 0o777;
    assert_eq!(mode, ROOT_MODE);
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_write_token_creates_0600() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("token");
    let paths = InstallPaths::new(&root);

    // Act
    paths.write_token(&token()?)?;

    // Assert
    let mode = fs::metadata(paths.runtime_token())?.permissions().mode() & 0o777;
    assert_eq!(mode, FILE_MODE);
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_token_returns_written_token() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("read");
    let paths = InstallPaths::new(&root);
    paths.write_token(&token()?)?;

    // Act
    let read = paths.read_token()?;

    // Assert
    assert_eq!(read.as_bytes().as_slice(), TOKEN_TEXT.as_bytes());
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_token_refuses_trailing_data() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("trailing");
    let paths = InstallPaths::new(&root);
    paths.write_token(&token()?)?;
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(paths.runtime_token())?;
    file.write_all(b"x")?;

    // Act
    let result = paths.read_token();

    // Assert
    assert_eq!(
        result,
        Err(PathsError::Token(TokenError::TrailingData {
            found: TOKEN_LEN + 1
        }))
    );
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_token_refuses_wrong_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("mode");
    let paths = InstallPaths::new(&root);
    paths.write_token(&token()?)?;
    fs::set_permissions(paths.runtime_token(), fs::Permissions::from_mode(0o644))?;

    // Act
    let result = paths.read_token();

    // Assert
    assert_eq!(result, Err(PathsError::TokenMode { mode: 0o644 }));
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_token_missing_root_returns_typed_error() {
    // Arrange
    let paths = InstallPaths::new(temp_root("missing-root"));

    // Act
    let result = paths.read_token();

    // Assert
    assert_eq!(result, Err(PathsError::MissingRoot));
}

#[test]
fn test_paths_read_token_missing_file_returns_typed_io_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("missing-file");
    let paths = InstallPaths::new(&root);
    paths.ensure_root()?;

    // Act
    let result = paths.read_token();

    // Assert
    assert_eq!(result, Err(PathsError::Io(std::io::ErrorKind::NotFound)));
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_diagnostics_never_contain_the_token() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("diagnostics");
    let paths = InstallPaths::new(&root);
    let token = token()?;
    paths.write_token(&token)?;

    // Act
    let paths_debug = format!("{paths:?}");
    let token_debug = format!("{token:?}");

    // Assert
    assert!(!paths_debug.contains(TOKEN_TEXT));
    assert!(!token_debug.contains(TOKEN_TEXT));
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_trait_returns_state_root_and_socket() {
    // Arrange
    let paths = InstallPaths::new("/tmp/anton-cu-trait");
    let as_trait: &dyn super::Paths = &paths;

    // Act
    let root = as_trait.state_root();
    let socket = as_trait.runtime_socket();

    // Assert
    assert_eq!(root, Path::new("/tmp/anton-cu-trait"));
    assert_eq!(socket, Path::new("/tmp/anton-cu-trait/runtime.sock"));
}

#[test]
fn test_paths_error_display_returns_each_message() {
    // Arrange
    let io = PathsError::Io(std::io::ErrorKind::NotFound);
    let missing = PathsError::MissingRoot;
    let mode = PathsError::TokenMode { mode: 0o644 };
    let token = PathsError::Token(TokenError::NotUuid);

    // Act
    let io_message = io.to_string();
    let missing_message = missing.to_string();
    let mode_message = mode.to_string();
    let token_message = token.to_string();

    // Assert
    assert_eq!(io_message, "a state file operation failed: NotFound");
    assert_eq!(missing_message, "the state root does not exist");
    assert_eq!(mode_message, "the token file mode is 644, not 600");
    assert_eq!(
        token_message,
        "the token file is invalid: the token is not a UUID in 8-4-4-4-12 form"
    );
}

#[test]
fn test_paths_ensure_lock_creates_0600() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("lock");
    let paths = InstallPaths::new(&root);

    // Act
    paths.ensure_lock()?;

    // Assert
    let mode = fs::metadata(paths.runtime_lock())?.permissions().mode() & 0o777;
    assert_eq!(mode, FILE_MODE);
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_ensure_lock_keeps_existing_contents() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("lock-existing");
    let paths = InstallPaths::new(&root);
    paths.ensure_lock()?;
    fs::write(paths.runtime_lock(), b"held")?;

    // Act
    paths.ensure_lock()?;

    // Assert
    assert_eq!(fs::read(paths.runtime_lock())?, b"held");
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_ensure_lock_returns_io_error_when_a_parent_is_a_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = temp_root("lock-parent");
    fs::create_dir_all(&base)?;
    let blocker = base.join("blocker");
    fs::write(&blocker, b"not a directory")?;
    let paths = InstallPaths::new(blocker.join("state"));

    // Act
    let result = paths.ensure_lock();

    // Assert
    assert_eq!(
        result,
        Err(PathsError::Io(std::io::ErrorKind::NotADirectory))
    );
    fs::remove_dir_all(&base)?;
    Ok(())
}

#[test]
fn test_paths_ensure_lock_returns_io_error_when_the_lock_path_is_a_directory()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("lock-directory");
    let paths = InstallPaths::new(&root);
    paths.ensure_root()?;
    fs::create_dir(paths.runtime_lock())?;

    // Act
    let result = paths.ensure_lock();

    // Assert
    assert_eq!(
        result,
        Err(PathsError::Io(std::io::ErrorKind::IsADirectory))
    );
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_write_approval_creates_0600() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("approval-write");
    let paths = InstallPaths::new(&root);

    // Act
    paths.write_approval(&approval()?)?;

    // Assert
    let mode = fs::metadata(paths.runtime_approval())?.permissions().mode() & 0o777;
    assert_eq!(mode, FILE_MODE);
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_approval_returns_written_secret() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("approval-read");
    let paths = InstallPaths::new(&root);
    paths.write_approval(&approval()?)?;

    // Act
    let read = paths.read_approval()?;

    // Assert
    assert_eq!(read.as_bytes().as_slice(), APPROVAL_TEXT.as_bytes());
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_write_approval_is_distinct_from_the_token() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("approval-distinct");
    let paths = InstallPaths::new(&root);
    paths.write_token(&token()?)?;
    paths.write_approval(&approval()?)?;

    // Act
    let token = paths.read_token()?;
    let approval = paths.read_approval()?;

    // Assert
    assert_ne!(paths.runtime_approval(), paths.runtime_token());
    assert_ne!(approval.as_bytes(), token.as_bytes());
    assert_ne!(approval.as_bytes().as_slice(), TOKEN_TEXT.as_bytes());
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_approval_refuses_wrong_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("approval-mode");
    let paths = InstallPaths::new(&root);
    paths.write_approval(&approval()?)?;
    fs::set_permissions(paths.runtime_approval(), fs::Permissions::from_mode(0o644))?;

    // Act
    let result = paths.read_approval();

    // Assert
    assert_eq!(result, Err(PathsError::ApprovalMode { mode: 0o644 }));
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_approval_missing_root_returns_typed_error() {
    // Arrange
    let paths = InstallPaths::new(temp_root("approval-missing-root"));

    // Act
    let result = paths.read_approval();

    // Assert
    assert_eq!(result, Err(PathsError::MissingRoot));
}

#[test]
fn test_paths_read_approval_missing_file_returns_typed_io_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("approval-missing-file");
    let paths = InstallPaths::new(&root);
    paths.ensure_root()?;

    // Act
    let result = paths.read_approval();

    // Assert
    assert_eq!(result, Err(PathsError::Io(std::io::ErrorKind::NotFound)));
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_approval_refuses_trailing_data() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("approval-trailing");
    let paths = InstallPaths::new(&root);
    paths.write_approval(&approval()?)?;
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(paths.runtime_approval())?;
    file.write_all(b"x")?;

    // Act
    let result = paths.read_approval();

    // Assert
    assert_eq!(
        result,
        Err(PathsError::Approval(ApprovalSecretError::TrailingData {
            found: APPROVAL_SECRET_LEN + 1
        }))
    );
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_read_approval_refuses_malformed_secret() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("approval-malformed");
    let paths = InstallPaths::new(&root);
    paths.ensure_root()?;
    fs::write(paths.runtime_approval(), [b'z'; APPROVAL_SECRET_LEN])?;
    fs::set_permissions(
        paths.runtime_approval(),
        fs::Permissions::from_mode(FILE_MODE),
    )?;

    // Act
    let result = paths.read_approval();

    // Assert
    assert_eq!(
        result,
        Err(PathsError::Approval(ApprovalSecretError::NotUuid))
    );
    fs::remove_dir_all(paths.state_root())?;
    Ok(())
}

#[test]
fn test_paths_approval_error_display_returns_its_messages() {
    // Arrange
    let mode = PathsError::ApprovalMode { mode: 0o644 };
    let secret = PathsError::Approval(ApprovalSecretError::NotUuid);

    // Act
    let mode_message = mode.to_string();
    let secret_message = secret.to_string();

    // Assert
    assert_eq!(mode_message, "the approval file mode is 644, not 600");
    assert_eq!(
        secret_message,
        "the approval file is invalid: the approval secret is not a UUID in 8-4-4-4-12 form"
    );
}

#[test]
fn test_paths_approval_diagnostics_never_contain_the_secret()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = approval()?;

    // Act
    let secret_debug = format!("{secret:?}");
    let error_debug = format!("{:?}", PathsError::Approval(ApprovalSecretError::NotUuid));

    // Assert
    assert!(!secret_debug.contains(APPROVAL_TEXT));
    assert!(!error_debug.contains(APPROVAL_TEXT));
    Ok(())
}

#[test]
fn test_paths_settings_and_desktop_access_resolve_under_root() {
    // Arrange
    let root = Path::new("/Users/ada/Library/Application Support/AntonCU");
    let paths = InstallPaths::new(root);

    // Act
    let settings = paths.settings();
    let desktop_access = paths.desktop_access();

    // Assert
    assert_eq!(settings, root.join("settings.json"));
    assert_eq!(desktop_access, root.join("desktop-access.json"));
}
