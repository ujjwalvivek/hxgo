# hxgo pwsh integration: OSC 133 / 633 marks so the phone can cut output into command blocks.
# Loaded by hxgo for every shell it starts (pwsh -NoExit -Command . <this file>).
$global:__hxgo_ran = $false

function global:__hxgo_esc([string]$s) {
    $sb = [System.Text.StringBuilder]::new()
    foreach ($c in $s.ToCharArray()) {
        $n = [int]$c
        if ($c -eq '\') { [void]$sb.Append('\\') }
        elseif ($c -eq ';') { [void]$sb.Append('\x3b') }
        elseif ($n -lt 0x20 -or $n -eq 0x7f) { [void]$sb.Append(('\x{0:x2}' -f $n)) }
        else { [void]$sb.Append($c) }
    }
    $sb.ToString()
}

function global:prompt {
    $ok = $?
    $ec = $global:LASTEXITCODE
    $e = [char]27
    $st = "$e\"
    $out = ''
    if ($global:__hxgo_ran) {
        $code = if ($ok) { 0 } elseif ($ec) { $ec } else { 1 }
        $out += "$e]133;D;$code$st"
        $global:__hxgo_ran = $false
    }
    $loc = $executionContext.SessionState.Path.CurrentLocation
    $leaf = $loc.Path
    if ($loc.Provider.Name -eq 'FileSystem') {
        $p = $loc.ProviderPath
        try { $out += "$e]7;$(([uri]$p).AbsoluteUri)$st" } catch {}
        $leaf = Split-Path -Leaf $p
        if (-not $leaf) { $leaf = $p }
    }
    $out += "$e]133;A$st" + "PS $leaf> " + "$e]133;B$st"
    $global:LASTEXITCODE = $ec
    $out
}

if (Get-Module PSReadLine) {
    Set-PSReadLineOption -BellStyle None -ErrorAction SilentlyContinue
    try { Set-PSReadLineOption -PredictionSource None -ErrorAction Stop } catch {}
    $global:__hxgo_readline = $function:PSConsoleHostReadLine
    function global:PSConsoleHostReadLine {
        $line = & $global:__hxgo_readline
        if ($line -and $line.Trim()) {
            $global:__hxgo_ran = $true
            $global:LASTEXITCODE = 0
            $e = [char]27
            [Console]::Write("$e]633;E;$(__hxgo_esc $line)$e\$e]133;C$e\")
        }
        $line
    }
}
