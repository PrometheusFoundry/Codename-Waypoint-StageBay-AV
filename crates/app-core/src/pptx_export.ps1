# StageBay: export each visible slide as page-NNN.png with its notes beside it.
# Inputs: STAGEBAY_DECK, STAGEBAY_OUT, STAGEBAY_MAX. Exit: 0 done, 1 failed,
# 2 no PowerPoint, 3 too many slides.
$ErrorActionPreference = 'Stop'
try { $app = New-Object -ComObject PowerPoint.Application } catch { exit 2 }
$deck = $null
$code = 1
try {
    # Never run a macro from the deck.
    $app.AutomationSecurity = 3
    # Read-only, not untitled, no window.
    $deck = $app.Presentations.Open($env:STAGEBAY_DECK, -1, 0, 0)
    $wide = [double]$deck.PageSetup.SlideWidth
    $high = [double]$deck.PageSetup.SlideHeight
    $scale = [Math]::Min(1920 / $wide, 1080 / $high)
    $w = [int][Math]::Round($wide * $scale)
    $h = [int][Math]::Round($high * $scale)
    $visible = @($deck.Slides | Where-Object { $_.SlideShowTransition.Hidden -ne -1 })
    if ($visible.Count -gt [int]$env:STAGEBAY_MAX) {
        $code = 3
    } else {
        $n = 0
        foreach ($slide in $visible) {
            $n++
            $name = 'page-{0:d3}' -f $n
            $slide.Export((Join-Path $env:STAGEBAY_OUT ($name + '.png')), 'PNG', $w, $h)
            $text = ''
            if ($slide.HasNotesPage) {
                foreach ($shape in $slide.NotesPage.Shapes.Placeholders) {
                    # 2 is the body of the notes page.
                    if ($shape.PlaceholderFormat.Type -eq 2) { $text = $shape.TextFrame.TextRange.Text }
                }
            }
            [IO.File]::WriteAllText((Join-Path $env:STAGEBAY_OUT ($name + '.txt')), [string]$text)
        }
        $code = 0
    }
} catch {
    $code = 1
} finally {
    if ($deck) { $deck.Close() }
    # PowerPoint is shared: quit only when nothing else is open in it.
    if ($app.Presentations.Count -eq 0) { $app.Quit() }
}
exit $code
