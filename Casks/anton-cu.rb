# The release workflow rewrites `version` and `sha256` on every release.
# The package is Apple Silicon only and the release binaries target macOS 14
# (Sonoma) or newer, so that version is the supported floor.
cask "anton-cu" do
  version "1.0.2"
  sha256 "1c86d0afde5fb9f4368e36ce28c143d13442c0df3af7320161a9314e18af3932"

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
    The installer stops any running Anton-CU or legacy KimiCU processes, links
    the bundled CLI as /usr/local/bin/anton-cu and restarts the service. Removing
    the cask leaves that symlink; remove it with: sudo rm /usr/local/bin/anton-cu.
    The launch agent registers on first run. Grant Accessibility and Screen
    Recording permissions manually in System Settings. The app runs as your
    user; the permission grants need no sudo.
  EOS
end
