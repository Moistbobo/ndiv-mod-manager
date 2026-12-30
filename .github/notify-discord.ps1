# Posts the messages release.ps1 wrote, a JSON array of strings, to Discord in order. Needs the
# DISCORD_WEBHOOK_URL environment variable. The URL is a secret, so no error quotes it.
param(
    [Parameter(Mandatory)][string]$Path
)
$ErrorActionPreference = "Stop"

if (-not $env:DISCORD_WEBHOOK_URL) { throw "DISCORD_WEBHOOK_URL is not set" }
$url = $env:DISCORD_WEBHOOK_URL.Trim()
$url += if ($url.Contains("?")) { "&wait=true" } else { "?wait=true" }
$messages = @(Get-Content $Path -Raw -Encoding UTF8 | ConvertFrom-Json)

for ($number = 1; $number -le $messages.Count; $number++) {
    $post = @{
        Method             = "Post"
        ContentType        = "application/json; charset=utf-8"
        TimeoutSec         = 30
        SkipHttpErrorCheck = $true
        Body               = ConvertTo-Json @{
            content          = $messages[$number - 1]
            allowed_mentions = @{ parse = @() }  # ping nobody
            flags            = 4                 # no link previews
        }
    }
    for ($attempt = 1; ; $attempt++) {
        try {
            $response = Invoke-WebRequest -Uri $url @post
        } catch {
            # Only the type: the text of the exception can hold the URL.
            throw "Discord message $number of $($messages.Count): $($_.Exception.GetType().Name)"
        }
        if ($response.StatusCode -ne 429 -or $attempt -ge 5) { break }
        $wait = [Math]::Max(1, [double]($response.Headers["Retry-After"] | Select-Object -First 1))
        Write-Host "Rate limited, waiting $wait s"
        Start-Sleep -Seconds $wait
    }
    if ($response.StatusCode -ge 300) {
        throw "Discord message $number of $($messages.Count): HTTP $($response.StatusCode)"
    }
}
Write-Host "Posted $($messages.Count) message(s) to Discord."
