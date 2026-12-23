# The release workflow rewrites `version` and `sha256` on every release.
# The package is Apple Silicon only and the release binaries target macOS 14
# (Sonoma) or newer, so that version is the supported floor.
cask "anton-cu" do
  version "0.0.0"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"

  url "https://github.com/mbuckaway/anton-cu/releases/download/v#{version}/anton-cu-#{version}-arm64.pkg"
  name "Anton-CU"
  desc "Computer-use service for agent-driven desktop control"
  homepage "https://github.com/mbuckaway/anton-cu"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: :sonoma

  pkg "anton-cu-#{version}-arm64.pkg"

  uninstall pkgutil: "io.github.mbuckaway.anton-cu"

  caveats <<~EOS
    The launch agent registers on first run. Grant Accessibility and Screen
    Recording permissions manually in System Settings. The app runs as your
    user; the permission grants need no sudo.
  EOS
end
