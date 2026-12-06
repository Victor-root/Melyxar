package app.melyxar.tv.inside

/* What Melyxar's own applications say of themselves in the line they sign in
   with: the telephone's page by its name, the television as the browser its
   page names. */
private val THE_PHONE_APPLICATION = Regex("""\bMelyxarApp/""")
private const val THE_TELEVISION_APPLICATION = "Melyxar"
private val TELEVISION_MODEL = Regex("""^MelyxarTV/\S+ \(Linux; Android [^;]*; ([^)]+)\)""")

/* Looked for in order: a browser built on another names that one too, so the
   one built on top is looked for first. */
private val BROWSERS = listOf(
    Regex("""\bEdgA?/""") to "Edge",
    Regex("""\b(OPR|Opera)/""") to "Opera",
    Regex("""\bSamsungBrowser/""") to "Samsung Internet",
    Regex("""\bVivaldi/""") to "Vivaldi",
    Regex("""\b(Firefox|FxiOS)/""") to "Firefox",
    Regex("""\b(Chrome|Chromium|CriOS)/""") to "Chrome",
    Regex("""\bVersion/[\d.]+.*\bSafari/""") to "Safari",
)

private val SYSTEMS = listOf(
    Regex("""\b(Tizen|Web0S|webOS|SmartTV|SMART-TV)\b""") to "TV",
    Regex("""\bAndroid\b""") to "Android",
    Regex("""\b(iPhone|iPad|iPod)\b""") to "iOS",
    Regex("""\bCrOS\b""") to "ChromeOS",
    Regex("""\bWindows\b""") to "Windows",
    Regex("""\bMac OS X\b|\bMacintosh\b""") to "macOS",
    Regex("""\bLinux\b""") to "Linux",
)

private fun firstOf(line: String, known: List<Pair<Regex, String>>): String? = known.firstOrNull { (pattern, _) -> pattern.containsMatchIn(line) }?.second

/**
 * The name a list shows for a device, as the web's lists do: the browser its
 * page [found] when it found one, otherwise the one its [line] names, and the
 * system it runs on, said by [on]; [unknown] when neither can be told.
 */
fun deviceNamed(line: String, found: String?, on: (browser: String, system: String) -> String, unknown: String): String {
    if (found == THE_TELEVISION_APPLICATION) {
        return on(found, TELEVISION_MODEL.find(line)?.groupValues?.get(1) ?: line)
    }
    val (browser, system) = if (THE_PHONE_APPLICATION.containsMatchIn(line)) {
        "Melyxar" to "Android"
    } else {
        (found ?: firstOf(line, BROWSERS)) to firstOf(line, SYSTEMS).let { if (it == "Android") "Android web" else it }
    }
    return if (browser != null && system != null) on(browser, system) else browser ?: system ?: unknown
}
