package app.melyxar.tv

/** Does [work] on the system's rows, which some televisions do not keep
 *  (Fire TV's) or do not let applications write in. */
internal inline fun unlessRefused(work: () -> Unit) {
    try {
        work()
    } catch (_: IllegalArgumentException) {
    } catch (_: SecurityException) {
    }
}
