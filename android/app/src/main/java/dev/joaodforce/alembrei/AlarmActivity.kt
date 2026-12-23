package dev.joaodforce.alembrei

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** Covers the lock screen while a critical alert rings. */
class AlarmActivity : ComponentActivity() {
    private var alert by mutableStateOf<Intent?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        alert = intent
        setContent {
            AlembreiTheme {
                Surface(Modifier.fillMaxSize()) {
                    Column(
                        Modifier.safeDrawingPadding().padding(32.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(
                            alert?.getStringExtra(AlertReceiver.TITLE).orEmpty(),
                            style = MaterialTheme.typography.displaySmall,
                        )
                        Button(onClick = { answer(false) }, Modifier.fillMaxWidth()) {
                            Text(texts.done)
                        }
                        OutlinedButton(onClick = { answer(true) }, Modifier.fillMaxWidth()) {
                            Text(texts.snooze)
                        }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        alert = intent
    }

    private fun answer(snooze: Boolean) {
        val current = alert
        val id = current?.data?.schemeSpecificPart
        if (id != null) {
            val reminder = current.getIntExtra(AlertReceiver.REMINDER, 0)
            AnswerReceiver.answer(this, id, reminder, snooze)
        }
        finish()
    }
}
