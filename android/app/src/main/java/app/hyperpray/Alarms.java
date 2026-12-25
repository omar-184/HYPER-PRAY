package app.hyperpray;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.util.Log;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Sets the next alarm of each kind. Whichever rings first sets them all
 * again, as do a restart, a change of the clock and opening the app, so one
 * that is lost does not end the rest.
 */
final class Alarms {
    static final String EVENT = "app.hyperpray.EVENT";
    static final String CHANGE = "app.hyperpray.CHANGE";

    /** Later than this, an adhan would only mislead: a silent notice instead. */
    private static final long LATE = 10 * 60_000;
    /** And later than this, nothing: the phone was off. */
    private static final long FORGET = 60 * 60_000;

    private Alarms() {}

    static void refresh(Context context) {
        JSONObject plan;
        try {
            plan = Core.plan(context);
        } catch (JSONException e) {
            Log.e(Core.TAG, "no plan: " + e.getMessage());
            return;
        }
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        try {
            long change = plan.getLong("change");
            for (String kind : new String[] {"prayer", "reminder"}) {
                announceDue(context, kind);
                setFirst(context, alarms, plan, kind);
            }
            Quiet.refresh(context, plan);
            long quiet = Quiet.nextChange(plan);
            Log.i(Core.TAG, "next change of silence: " + quiet);
            PendingIntent silence = pending(context, CHANGE, "quiet");
            if (quiet > 0) {
                exact(alarms, AlarmManager.RTC_WAKEUP, quiet, silence);
            } else {
                alarms.cancel(silence);
            }
            // The widgets' next change can wait until the screen is on.
            exact(alarms, AlarmManager.RTC, change, pending(context, CHANGE, "widgets"));
        } catch (JSONException e) {
            Log.e(Core.TAG, "a plan that cannot be read: " + e.getMessage());
        }
        Bar.refresh(context, plan.optBoolean("bar"));
        Widgets.refresh(context);
        Update.schedule(context);
    }

    private static SharedPreferences kept(Context context) {
        return Core.early(context).getSharedPreferences("alarms", Context.MODE_PRIVATE);
    }

    /**
     * Announces what was set before and is due now, once. It is written
     * down rather than carried by the alarm, so that whatever wakes the app
     * first at that moment cannot set the next alarm over it.
     */
    private static void announceDue(Context context, String kind) throws JSONException {
        JSONArray due = new JSONArray(kept(context).getString(kind, "[]"));
        if (due.length() == 0
                || due.getJSONObject(0).getLong("at") > System.currentTimeMillis()) {
            return;
        }
        kept(context).edit().remove(kind).commit();
        for (int i = 0; i < due.length(); i++) {
            announce(context, due.getJSONObject(i));
        }
    }

    private static void announce(Context context, JSONObject event) throws JSONException {
        long late = System.currentTimeMillis() - event.getLong("at");
        String call = event.getString("call");
        Log.i(Core.TAG, "due: " + event.getString("kind") + " " + call + ", " + late + " ms late");
        if (late > FORGET) {
            return;
        }
        if (call.equals("notice") || late > LATE) {
            Notices.show(context, event);
        } else {
            AdhanService.start(context, event);
        }
    }

    /** Sets everything due at the first moment something of this kind is. */
    private static void setFirst(
            Context context, AlarmManager alarms, JSONObject plan, String kind)
            throws JSONException {
        JSONArray events = plan.getJSONArray("events");
        JSONArray due = new JSONArray();
        long at = 0;
        for (int i = 0; i < events.length(); i++) {
            JSONObject event = events.getJSONObject(i);
            if (!event.getString("kind").equals(kind)) {
                continue;
            }
            if (due.length() > 0 && event.getLong("at") != at) {
                break;
            }
            at = event.getLong("at");
            due.put(event);
        }
        kept(context).edit().putString(kind, due.toString()).commit();
        PendingIntent intent = pending(context, EVENT, kind);
        if (due.length() == 0) {
            alarms.cancel(intent);
        } else if (kind.equals("prayer") && allowed(alarms)) {
            // An alarm clock's alarm: the kind phones hold back least.
            PendingIntent open = PendingIntent.getActivity(context, 0,
                    new Intent(context, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
            alarms.setAlarmClock(new AlarmManager.AlarmClockInfo(at, open), intent);
        } else {
            exact(alarms, AlarmManager.RTC_WAKEUP, at, intent);
        }
        Log.i(Core.TAG, "next " + kind + ": " + (due.length() == 0 ? "none" : at));
    }

    static boolean allowed(AlarmManager alarms) {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms();
    }

    private static void exact(AlarmManager alarms, int type, long at, PendingIntent intent) {
        if (allowed(alarms)) {
            alarms.setExactAndAllowWhileIdle(type, at, intent);
        } else {
            alarms.setAndAllowWhileIdle(type, at, intent);
        }
    }

    static PendingIntent pending(Context context, String action, String kind) {
        Intent intent = new Intent(context, AlarmReceiver.class)
                .setAction(action + "." + kind);
        return PendingIntent.getBroadcast(context, 0, intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }
}
