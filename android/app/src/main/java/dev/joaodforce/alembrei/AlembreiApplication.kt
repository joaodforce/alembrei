package dev.joaodforce.alembrei

import android.app.Application
import android.content.Context
import java.util.TimeZone
import uniffi.alembrei_core.Engine
import uniffi.alembrei_core.Texts
import uniffi.alembrei_core.texts

class AlembreiApplication : Application() {
    /** The Rust core. Kept in storage that is readable before the first unlock. */
    val engine: Engine by lazy {
        val directory = createDeviceProtectedStorageContext().filesDir
        Engine.open(directory.path, TimeZone.getDefault().id)
    }
}

val Context.engine: Engine
    get() = (applicationContext as AlembreiApplication).engine

val Context.texts: Texts
    get() = texts(resources.configuration.locales[0].toLanguageTag())
