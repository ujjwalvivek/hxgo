<#
.SYNOPSIS
  Build the tree-sitter grammars and sync the Helix queries into server/runtime.
  Grammar sources and query files come from the helide-rs commit pinned in Cargo.toml.

.EXAMPLE
  pwsh -File server/grammars.ps1            # default hxgo grammar set
  pwsh -File server/grammars.ps1 rust toml  # just these
#>
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo run --release -p hxgo-editor --bin hxgo-grammars -- "$PSScriptRoot\runtime" @args
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
