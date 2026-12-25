package app.hyperpray;

import android.app.NotificationManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.media.AudioManager;
import android.util.Log;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Silence during prayers. What was there before is written down first, so
 * that it can be put back even after a restart. If the person changes the
 * sound mode meanwhile, theirs stays.
 */
final class Quiet {
    /** The mode to go back to; absent when the app has silenced nothing. */
    private static final String BEFORE = "before";
    /** The mode the app set. */
    private static final String OURS = "ours";
    /** The start of the last period acted on: each is acted on once. */
    private static final String DONE = "done";

    private Quiet() {}

    private static SharedPreferences kept(Context context) {
        return Core.early(context).getSharedPreferences("quiet", Context.MODE_PRIVATE);
    }

    static boolean allowed(Context context) {
        return context.getSystemService(NotificationManager.class)
                .isNotificationPolicyAccessGranted();
    }

    /** Makes the phone's sound what the plan says it should be now. */
    static void refresh(Context context, JSONObject plan) throws JSONException {
        long now = System.currentTimeMillis();
        JSONArray all = plan.getJSONArray("silences");
        JSONObject first = all.length() > 0 ? all.getJSONObject(0) : null;
        boolean wanted = first != null && first.getLong("from") <= now;
        SharedPreferences kept = kept(context);
        if (!allowed(context)) {
            return;
        }
        AudioManager audio = context.getSystemService(AudioManager.class);
        int mode = audio.getRingerMode();
        if (wanted && !kept.contains(BEFORE) && kept.getLong(DONE, 0) != first.getLong("from")) {
            int ours = plan.getBoolean("vibrate")
                    ? AudioManager.RINGER_MODE_VIBRATE
                    : AudioManager.RINGER_MODE_SILENT;
            SharedPreferences.Editor note = kept.edit().putLong(DONE, first.getLong("from"));
            // Already as quiet, by the person's own choice: nothing to undo.
            if (mode > ours) {
                note.putInt(BEFORE, mode).putInt(OURS, ours);
            }
            note.commit();
            if (mode > ours) {
                audio.setRingerMode(ours);
                Log.i(Core.TAG, "silent: " + mode + " to " + ours);
            }
        } else if (!wanted && kept.contains(BEFORE)) {
            int before = kept.getInt(BEFORE, AudioManager.RINGER_MODE_NORMAL);
            if (mode == kept.getInt(OURS, -1)) {
                audio.setRingerMode(before);
                Log.i(Core.TAG, "sound back: " + mode + " to " + before);
            } else {
                Log.i(Core.TAG, "sound left as the person set it: " + mode);
            }
            kept.edit().remove(BEFORE).remove(OURS).commit();
        }
    }

    /** When silence next begins or ends; 0 when it never does. */
    static long nextChange(JSONObject plan) throws JSONException {
        long now = System.currentTimeMillis();
        JSONArray all = plan.getJSONArray("silences");
        if (all.length() == 0) {
            return 0;
        }
        JSONObject first = all.getJSONObject(0);
        return first.getLong("from") > now ? first.getLong("from") : first.getLong("until");
    }
}
