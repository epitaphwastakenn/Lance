param(
    [Parameter(Mandatory = $true)][string]$out,
    [ValidateSet('en', 'pt')][string]$lang = 'en',
    [string]$voice = ''
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$culture = if ($lang -eq 'pt') { 'pt-BR' } else { 'en-US' }
$cases = Join-Path $PSScriptRoot "voice-cases-$lang.tsv"
New-Item -ItemType Directory -Force $out | Out-Null
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    if ($voice) { $synth.SelectVoice($voice) } else { $synth.SelectVoiceByHints('Female', 'Adult', 0, [Globalization.CultureInfo]$culture) }
    if ($synth.Voice.Culture.Name -ne $culture) { throw "no $culture voice installed (got $($synth.Voice.Name))" }
    $format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 16000, 'Sixteen', 'Mono'
    $lines = Get-Content -LiteralPath $cases -Encoding UTF8 | Where-Object { $_.Trim() }
    foreach ($line in $lines) {
        $f = $line -split "`t"
        $path = Join-Path $out "$($f[0]).wav"
        $synth.SetOutputToWaveFile($path, $format)
        $synth.Speak($f[2])
        $synth.SetOutputToNull()
    }
    Copy-Item -LiteralPath $cases (Join-Path $out 'cases.tsv') -Force
    "$($lines.Count) phrases by $($synth.Voice.Name) in $out"
} finally {
    $synth.Dispose()
}
