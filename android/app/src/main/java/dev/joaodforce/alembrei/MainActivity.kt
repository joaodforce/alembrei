package dev.joaodforce.alembrei

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.format.DateUtils
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import java.time.LocalTime
import uniffi.alembrei_core.PlannedAlert
import uniffi.alembrei_core.Reminder
import uniffi.alembrei_core.Repeat
import uniffi.alembrei_core.Report
import uniffi.alembrei_core.Strength
import uniffi.alembrei_core.Texts

/** Everything the screen shows, read again after each change. */
private data class ScreenState(
    val ready: Boolean,
    val reminders: List<Reminder>,
    val upcoming: List<PlannedAlert>,
    val report: Report,
)

class MainActivity : ComponentActivity() {
    private var state by mutableStateOf<ScreenState?>(null)

    private val askToNotify = registerForActivityResult(RequestPermission()) { granted ->
        if (!granted) openNotificationSettings()
        refresh()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            AlembreiTheme {
                Surface(Modifier.fillMaxSize()) {
                    state?.let { MainScreen(it) }
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        refresh()
    }

    private fun refresh() {
        AlertScheduler.sync(this)
        val now = System.currentTimeMillis()
        state = ScreenState(
            ready = AlertNotifier.canShow(this) && AlertScheduler.canBeExact(this),
            reminders = engine.reminders(),
            upcoming = engine.plan(now, 200u).take(UPCOMING),
            report = engine.report(now),
        )
    }

    /** Opens the first permission that is still missing. */
    private fun allowAlerts() {
        val packageUri = Uri.fromParts("package", packageName, null)
        when {
            !getSystemService(android.app.NotificationManager::class.java)
                .areNotificationsEnabled() ->
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    askToNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
                } else {
                    openNotificationSettings()
                }
            !AlertScheduler.canBeExact(this) && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
                startActivity(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, packageUri))
            !AlertNotifier.canFillScreen(this) &&
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE ->
                startActivity(
                    Intent(Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT, packageUri),
                )
        }
    }

    private fun openNotificationSettings() {
        startActivity(
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, packageName),
        )
    }

    private fun add(title: String, repeat: Repeat, critical: Boolean) {
        val strength = if (critical) Strength.CRITICAL else Strength.NORMAL
        engine.add(title, repeat, strength, System.currentTimeMillis())
        refresh()
    }

    @Composable
    private fun MainScreen(state: ScreenState) {
        val texts = LocalContext.current.texts
        LazyColumn(
            Modifier.fillMaxSize().padding(horizontal = 16.dp),
            contentPadding = WindowInsets.safeDrawing.asPaddingValues(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            item { Readiness(state.ready, texts) }
            item { NewReminder(texts) }
            items(state.reminders, key = { "reminder-${it.id}" }) { reminder ->
                ListItem(
                    headlineContent = { Text(reminder.title) },
                    trailingContent = {
                        TextButton(onClick = {
                            engine.remove(reminder.id)
                            AlertNotifier.clear(this@MainActivity, reminder.id.toInt())
                            refresh()
                        }) { Text(texts.remove) }
                    },
                )
            }
            item { Heading(texts.upcoming) }
            if (state.upcoming.isEmpty()) item { Text(texts.nothingUpcoming) }
            items(state.upcoming, key = { it.id }) { alert ->
                ListItem(
                    headlineContent = { Text(alert.title) },
                    supportingContent = { Text(formatTime(alert.fireAtMs)) },
                )
            }
            item { Heading(texts.report) }
            item { ReportRow(texts.delivered, state.report.delivered.toString()) }
            item { ReportRow(texts.missing, state.report.missing.toString()) }
            item { ReportRow(texts.worstDelay, (state.report.worstDelayMs / 1000).toString()) }
        }
    }

    @Composable
    private fun Readiness(ready: Boolean, texts: Texts) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(if (ready) texts.alertsReady else texts.alertsBlocked, Modifier.weight(1f))
            if (!ready) Button(onClick = ::allowAlerts) { Text(texts.allow) }
        }
    }

    @Composable
    private fun NewReminder(texts: Texts) {
        var title by remember { mutableStateOf("") }
        var critical by remember { mutableStateOf(false) }
        fun name() = title.ifBlank { texts.newReminder }

        Column(
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Heading(texts.newReminder)
            OutlinedTextField(
                title,
                onValueChange = { title = it },
                Modifier.fillMaxWidth(),
                label = { Text(texts.titleHint) },
                singleLine = true,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(texts.critical, Modifier.weight(1f))
                Switch(critical, onCheckedChange = { critical = it })
            }
            Button(
                onClick = {
                    add(name(), Repeat.Once(System.currentTimeMillis() + 120_000), critical)
                    title = ""
                },
                Modifier.fillMaxWidth(),
            ) { Text(texts.addOnce) }
            Button(
                onClick = {
                    val now = LocalTime.now()
                    val daily = Repeat.Daily(now.hour.toUByte(), now.minute.toUByte())
                    add(name(), daily, critical)
                    title = ""
                },
                Modifier.fillMaxWidth(),
            ) { Text(texts.addDaily) }
            OutlinedButton(
                onClick = {
                    engine.startWeekTest(texts.weekTestTitle, System.currentTimeMillis())
                    refresh()
                },
                Modifier.fillMaxWidth(),
            ) { Text(texts.startWeekTest) }
        }
    }

    private fun formatTime(ms: Long): String = DateUtils.formatDateTime(
        this,
        ms,
        DateUtils.FORMAT_SHOW_TIME or DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_SHOW_WEEKDAY,
    )

    private companion object {
        const val UPCOMING = 10
    }
}

@Composable
private fun Heading(text: String) {
    Text(text, Modifier.padding(top = 16.dp), style = MaterialTheme.typography.titleLarge)
}

@Composable
private fun ReportRow(label: String, value: String) {
    Row(Modifier.fillMaxWidth()) {
        Text(label, Modifier.weight(1f))
        Text(value)
    }
}

/** Follows the phone's own colors where Android offers them. */
@Composable
fun AlembreiTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val context = LocalContext.current
    val colors = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
            if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colors, content = content)
}
