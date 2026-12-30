package app.melyxar.connect

import android.content.Context
import android.content.Intent
import androidx.annotation.DrawableRes
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat

/** One shortcut of the application's icon, and the door's intent it sends. */
class DoorShortcut(val id: String, val label: String, @param:DrawableRes val picture: Int, val intent: Intent)

/** What a long press on the application's icon offers from now on, in this
 *  order, in place of what it offered. */
fun offerShortcuts(context: Context, shortcuts: List<DoorShortcut>) {
    ShortcutManagerCompat.setDynamicShortcuts(
        context,
        shortcuts.mapIndexed { rank, shortcut ->
            ShortcutInfoCompat.Builder(context, shortcut.id)
                .setShortLabel(shortcut.label)
                .setIcon(IconCompat.createWithResource(context, shortcut.picture))
                .setIntent(shortcut.intent)
                .setRank(rank)
                .build()
        },
    )
}
