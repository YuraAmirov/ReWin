# Writes THIRD_PARTY_NOTICES.md from Cargo.lock. Needs cargo-about:
#   cargo install cargo-about --locked --features cli
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$output = Join-Path $root 'THIRD_PARTY_NOTICES.md'
Set-Location $root

cargo about generate --locked --fail about.hbs --output-file $output
if ($LASTEXITCODE -ne 0) { throw 'cargo about failed' }

# The font license files carry copyright lines that the license texts above do not.
$metadata = cargo metadata --format-version 1 --locked | ConvertFrom-Json
$fontCrate = $metadata.packages | Where-Object name -EQ 'epaint_default_fonts'
$fonts = Join-Path (Split-Path $fontCrate.manifest_path -Parent) 'fonts'

$text = [IO.File]::ReadAllText($output).TrimEnd()
$text += "`n`n## Bundled fonts`n`n"
$text += "Noto Emoji: Copyright 2013 Google Inc. All Rights Reserved. (SIL Open Font License 1.1)`n`n"
$text += "Ubuntu Light: Copyright 2011 Canonical Ltd. (Ubuntu Font Licence 1.0)`n"
foreach ($file in 'Hack-Regular.txt', 'emoji-icon-font-mit-license.txt', 'egui-icons.txt', 'OFL.txt', 'UFL.txt') {
    $body = [IO.File]::ReadAllText((Join-Path $fonts $file)).TrimEnd()
    $text += "`n### $file`n`n" + '```text' + "`n$body`n" + '```' + "`n"
}

# libm ships no copyright line of its own; dpi, which reuses libm code, includes the full notice.
$dpi = $metadata.packages | Where-Object name -EQ 'dpi'
$libm = [IO.File]::ReadAllText((Join-Path (Split-Path $dpi.manifest_path -Parent) 'LICENSE-LIBM-MIT')).TrimEnd()
$text += "`n## libm copyright notices`n`n" + '```text' + "`n$libm`n" + '```' + "`n"

$text = $text.Replace("`r`n", "`n")
[IO.File]::WriteAllText($output, $text, (New-Object Text.UTF8Encoding $false))
"Wrote $output"
