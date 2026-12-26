package app.hyperpray;

import android.app.ForegroundServiceStartNotAllowedException;
import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaPlayer;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;
import java.io.File;
import java.io.IOException;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Plays the adhan or a short sound, also with the screen locked. It uses the
 * alarm volume, which silent mode leaves alone.
 */
public final class AdhanService extends Service {
    private static final String STOP = "app.hyperpray.STOP";
    /** No sound goes on for longer. */
    private static final long LONGEST = 6 * 60_000;
    /** How long the app's own tone goes on where the adhan should be. */
    private static final long TONE = 26_000;
    /** The person's own recording, in the app's folder. */
    static final String OWN = "adhan.sound";

    private final Handler handler = new Handler(Looper.getMainLooper());
    private MediaPlayer player;
    private AudioFocusRequest focus;
    private JSONObject event;
    private Flip flip;

    static void start(Context context, JSONObject event) {
        Intent intent = new Intent(context, AdhanService.class)
                .putExtra("event", event.toString());
        try {
            context.startForegroundService(intent);
        } catch (IllegalStateException e) {
            // Alarms may start it; if Android still refuses, say it silently.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                    && !(e instanceof ForegroundServiceStartNotAllowedException)) {
                throw e;
            }
            Log.w(Core.TAG, "no sound allowed: " + e.getMessage());
            Notices.show(context, event);
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        if (intent == null || STOP.equals(intent.getAction())) {
            finish(false);
            return START_NOT_STICKY;
        }
        JSONObject next;
        try {
            next = new JSONObject(intent.getStringExtra("event"));
        } catch (JSONException e) {
            next = new JSONObject();
        }
        // A reminder does not cut the adhan short.
        if (player != null && isPrayer(event) && !isPrayer(next)) {
            Notices.show(this, next);
            return START_NOT_STICKY;
        }
        silence();
        if (event != null && Notices.id(event) != Notices.id(next)) {
            stopForeground(STOP_FOREGROUND_DETACH);
        }
        event = next;
        PendingIntent stop = PendingIntent.getService(this, 0,
                new Intent(this, AdhanService.class).setAction(STOP),
                PendingIntent.FLAG_IMMUTABLE);
        Notification notice = Notices.build(this, event)
                .addAction(new Notification.Action.Builder(null, getString(R.string.stop), stop)
                        .build())
                .setDeleteIntent(stop)
                .build();
        startForeground(Notices.id(event), notice,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        play();
        return START_NOT_STICKY;
    }

    private static boolean isPrayer(JSONObject event) {
        return event != null && event.optString("kind").equals("prayer");
    }

    private void play() {
        boolean adhan = event.optString("call").equals("adhan");
        File own = new File(Core.early(this).getFilesDir(), OWN);
        if (adhan && ((own.exists() && begin(Uri.fromFile(own), false))
                || begin(raw(R.raw.adhan), false))) {
            handler.postDelayed(() -> finish(true), LONGEST);
            return;
        }
        // The app's own tone needs nothing from the phone, so that a time is
        // never passed over in silence.
        if (begin(raw(R.raw.tone), adhan)) {
            handler.postDelayed(() -> finish(true), TONE);
        } else {
            Log.w(Core.TAG, "nothing to play");
            finish(true);
        }
    }

    private Uri raw(int sound) {
        return Uri.parse("android.resource://" + getPackageName() + "/" + sound);
    }

    private boolean begin(Uri sound, boolean again) {
        AudioAttributes alarm = new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_ALARM)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build();
        MediaPlayer next = new MediaPlayer();
        try {
            next.setAudioAttributes(alarm);
            next.setWakeMode(this, PowerManager.PARTIAL_WAKE_LOCK);
            next.setDataSource(this, sound);
            next.setLooping(again);
            next.prepare();
        } catch (IOException | RuntimeException e) {
            Log.w(Core.TAG, "cannot play " + sound + ": " + e.getMessage());
            next.release();
            return false;
        }
        AudioManager audio = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
                .setAudioAttributes(alarm)
                // A phone call, or another alarm.
                .setOnAudioFocusChangeListener(change -> {
                    if (change == AudioManager.AUDIOFOCUS_LOSS
                            || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                        finish(true);
                    }
                })
                .build();
        if (audio.getMode() != AudioManager.MODE_NORMAL) {
            Log.i(Core.TAG, "in a call: no sound");
            focus = null;
            next.release();
            // Handled: the notice is enough, and nothing goes on behind it.
            handler.post(() -> finish(true));
            return true;
        }
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            // Other sound may go on beside it, but the adhan is not lost.
            Log.w(Core.TAG, "other apps were not asked to be quiet");
            focus = null;
        }
        next.setOnCompletionListener(done -> finish(true));
        next.setOnErrorListener((p, what, extra) -> {
            finish(true);
            return true;
        });
        next.start();
        player = next;
        if (flips()) {
            // The notice stays: they stopped the sound, and know the time.
            flip = Flip.watch(this, () -> finish(true));
        }
        Log.i(Core.TAG, "playing " + event.optString("call") + ", "
                + next.getDuration() / 1000 + " s");
        return true;
    }

    private boolean flips() {
        try {
            return Core.settings(this).getBoolean("flip");
        } catch (JSONException e) {
            return false;
        }
    }

    private void silence() {
        if (flip != null) {
            flip.stop();
            flip = null;
        }
        handler.removeCallbacksAndMessages(null);
        if (player != null) {
            player.release();
            player = null;
        }
        if (focus != null) {
            getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
            focus = null;
        }
    }

    /** Ends the sound; the notice stays unless the person sent it away. */
    private void finish(boolean keep) {
        silence();
        stopForeground(STOP_FOREGROUND_REMOVE);
        if (event != null) {
            if (keep) {
                Notices.show(this, event);
            } else {
                getSystemService(NotificationManager.class).cancel(Notices.id(event));
            }
        }
        event = null;
        stopSelf();
    }

    @Override
    public void onDestroy() {
        silence();
        super.onDestroy();
    }
}
