# Load with: scoopup completion powershell | Out-String | Invoke-Expression
Register-ArgumentCompleter -Native -CommandName scoopup -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $elements = $commandAst.CommandElements
    $tool = $elements[0].Value
    $fields = @()
    $prefix = ''
    $suffix = ''
    foreach ($part in $elements | Select-Object -Skip 1) {
        if ($part.Extent.StartOffset -gt $cursorPosition) { break }
        $value = if ($part -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
            $part.Value
        } else { $part.Extent.Text }
        if ($part.Extent.EndOffset -eq $cursorPosition) {
            $prefix = $value
            break
        }
        if ($part.Extent.EndOffset -gt $cursorPosition) {
            $split = $cursorPosition - $part.Extent.StartOffset
            $prefix = $part.Extent.Text.Substring(0, $split).TrimStart("'`"")
            $suffix = $part.Extent.Text.Substring($split).TrimEnd("'`"")
            break
        }
        $fields += "w$value"
    }
    $rows = @(& $tool --_complete v1 "p$prefix" "s$suffix" @fields 2>$null)
    if ($LASTEXITCODE -ne 0 -or $rows[0] -ne 'v1') { return }
    foreach ($row in $rows | Select-Object -Skip 1) {
        $value, $help = $row -split "`t", 2
        if (!$help) { $help = $value }
        $insert = if ($value -match '[^\p{L}\p{N}_.:/\\=+-]') {
            "'" + $value.Replace("'", "''") + "'"
        } else { $value }
        [System.Management.Automation.CompletionResult]::new($insert, $value, 'ParameterValue', $help)
    }
}
