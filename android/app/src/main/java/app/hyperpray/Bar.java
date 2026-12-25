package app.hyperpray;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.Typeface;
import android.os.SystemClock;
import android.text.SpannableString;
import android.text.style.StyleSpan;
import android.util.Log;
import android.widget.RemoteViews;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The time left to the next prayer, always in the notifications. Android
 * itself counts it down, so nothing of the app has to run for it.
 */
final class Bar {
    static final int ID = 3;
    private static final String CHANNEL = "bar";
    private static final int[] NAMES = {
        R.id.name0, R.id.name1, R.id.name2, R.id.name3, R.id.name4
    };
    private static final int[] CLOCKS = {
        R.id.clock0, R.id.clock1, R.id.clock2, R.id.clock3, R.id.clock4
    };

    private Bar() {}

    static void refresh(Context context, boolean wanted) {
        NotificationManager notices = context.getSystemService(NotificationManager.class);
        if (!wanted) {
            notices.cancel(ID);
            return;
        }
        try {
            notices.notify(ID, build(context, Core.bar(context)));
        } catch (JSONException e) {
            Log.e(Core.TAG, "the bar: " + e.getMessage());
        }
    }

    private static Notification build(Context context, JSONObject bar) throws JSONException {
        NotificationChannel channel = new NotificationChannel(CHANNEL,
                context.getString(R.string.channel_bar), NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        channel.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
        context.getSystemService(NotificationManager.class).createNotificationChannel(channel);
        Log.i(Core.TAG, "the bar counts to " + bar.getLong("at"));
        return new Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.notice)
                .setStyle(new Notification.DecoratedCustomViewStyle())
                .setCustomContentView(line(context, bar, R.layout.bar))
                .setCustomBigContentView(table(context, bar))
                // For whatever reads notifications out, such as a watch.
                .setContentTitle(bar.getString("name") + " " + bar.getString("clock"))
                .setShowWhen(false)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setCategory(Notification.CATEGORY_STATUS)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                // Android 14 lets it be swiped away; the switch is in the app.
                .setDeleteIntent(Alarms.pending(context, Alarms.CHANGE, "bar"))
                .setContentIntent(PendingIntent.getActivity(context, 0,
                        new Intent(context, MainActivity.class), PendingIntent.FLAG_IMMUTABLE))
                .build();
    }

    private static RemoteViews line(Context context, JSONObject bar, int layout)
            throws JSONException {
        RemoteViews views = new RemoteViews(context.getPackageName(), layout);
        views.setTextViewText(R.id.name, bar.getString("name") + " " + bar.getString("clock"));
        views.setTextViewText(R.id.side, context.getString(R.string.left));
        views.setChronometer(R.id.counter,
                SystemClock.elapsedRealtime() + bar.getLong("at") - System.currentTimeMillis(),
                null, true);
        views.setChronometerCountDown(R.id.counter, true);
        return views;
    }

    private static RemoteViews table(Context context, JSONObject bar) throws JSONException {
        RemoteViews views = line(context, bar, R.layout.bar_day);
        views.setTextViewText(R.id.hijri, bar.getString("hijri"));
        JSONArray rows = bar.getJSONArray("rows");
        for (int i = 0; i < NAMES.length && i < rows.length(); i++) {
            JSONObject row = rows.getJSONObject(i);
            boolean next = row.getBoolean("current");
            views.setTextViewText(NAMES[i], strong(row.getString("name"), next));
            views.setTextViewText(CLOCKS[i], strong(row.getString("clock"), next));
        }
        return views;
    }

    private static CharSequence strong(String text, boolean strong) {
        SpannableString all = new SpannableString(text);
        if (strong) {
            all.setSpan(new StyleSpan(Typeface.BOLD), 0, text.length(), 0);
        }
        return all;
    }
}
