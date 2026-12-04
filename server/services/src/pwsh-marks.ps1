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

# A narrow listing for Get-ChildItem (ls, dir, gci): the stock table puts the name past column 50,
# so on a phone-width terminal every name wrapped a letter or two at a time.
# Mode, modified, size, name: 27 columns before the name.
$global:__hxgo_fmt = @'
<?xml version="1.0" encoding="utf-8"?>
<Configuration><ViewDefinitions><View>
  <Name>hxgo-children</Name>
  <ViewSelectedBy><TypeName>System.IO.DirectoryInfo</TypeName><TypeName>System.IO.FileInfo</TypeName></ViewSelectedBy>
  <TableControl>
    <TableHeaders>
      <TableColumnHeader><Label>Mode</Label><Width>6</Width><Alignment>Left</Alignment></TableColumnHeader>
      <TableColumnHeader><Label>Modified</Label><Width>12</Width><Alignment>Left</Alignment></TableColumnHeader>
      <TableColumnHeader><Label>Size</Label><Width>6</Width><Alignment>Right</Alignment></TableColumnHeader>
      <TableColumnHeader><Label>Name</Label><Alignment>Left</Alignment></TableColumnHeader>
    </TableHeaders>
    <TableRowEntries><TableRowEntry><Wrap/><TableColumnItems>
      <TableColumnItem><PropertyName>Mode</PropertyName></TableColumnItem>
      <TableColumnItem><ScriptBlock>$t = $_.LastWriteTime; if ($t.Year -eq (Get-Date).Year) { $t.ToString('MMM dd HH:mm') } else { $t.ToString('MMM dd  yyyy') }</ScriptBlock></TableColumnItem>
      <TableColumnItem><ScriptBlock>if ($_ -is [System.IO.FileInfo]) { $n = [double]$_.Length; $u = 'B'; foreach ($x in 'K','M','G','T') { if ($n -lt 1000) { break }; $n /= 1024; $u = $x }; if ($u -eq 'B') { "$n" } elseif ($n -lt 10) { '{0:0.0}{1}' -f $n, $u } else { '{0:0}{1}' -f $n, $u } }</ScriptBlock></TableColumnItem>
      <TableColumnItem><ScriptBlock>if ($_.PSObject.Properties['NameString']) { $_.NameString } else { $_.Name }</ScriptBlock></TableColumnItem>
    </TableColumnItems></TableRowEntry></TableRowEntries>
  </TableControl>
</View></ViewDefinitions></Configuration>
'@
try {
    $p = Join-Path ([System.IO.Path]::GetTempPath()) 'hxgo-children.format.ps1xml'
    Set-Content -LiteralPath $p -Value $global:__hxgo_fmt -Encoding utf8
    Update-FormatData -PrependPath $p -ErrorAction Stop
} catch {}
Remove-Variable __hxgo_fmt -Scope Global -ErrorAction SilentlyContinue
