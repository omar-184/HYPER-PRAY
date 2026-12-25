package app.hyperpray;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.SystemClock;
import android.os.UserManager;
import android.util.Log;
import android.widget.RemoteViews;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Draws the home-screen widgets. */
final class Widgets {
    private static final int[] NAMES = {
        R.id.name0, R.id.name1, R.id.name2, R.id.name3, R.id.name4, R.id.name5
    };
    private static final int[] CLOCKS = {
        R.id.clock0, R.id.clock1, R.id.clock2, R.id.clock3, R.id.clock4, R.id.clock5
    };

    private Widgets() {}

    static void refresh(Context context) {
        // Before the first unlock there is no home screen to draw on.
        if (!context.getSystemService(UserManager.class).isUserUnlocked()) {
            return;
        }
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        ComponentName next = new ComponentName(context, NextWidget.class);
        ComponentName day = new ComponentName(context, DayWidget.class);
        boolean hasNext = manager.getAppWidgetIds(next).length > 0;
        boolean hasDay = manager.getAppWidgetIds(day).length > 0;
        if (!hasNext && !hasDay) {
            return;
        }
        try {
            JSONObject home = Core.home(context);
            if (hasNext) {
                manager.updateAppWidget(next, top(context, home, R.layout.widget_next));
            }
            if (hasDay) {
                manager.updateAppWidget(day, table(context, home));
            }
        } catch (JSONException e) {
            Log.e(Core.TAG, "widgets: " + e.getMessage());
        }
    }

    /** Both widgets, for showing inside the app. */
    static RemoteViews[] preview(Context context, JSONObject home) throws JSONException {
        return new RemoteViews[] {
            top(context, home, R.layout.widget_next), table(context, home)
        };
    }

    /** What both widgets have: the prayer, its counter and the date. */
    private static RemoteViews top(Context context, JSONObject home, int layout)
            throws JSONException {
        RemoteViews views = new RemoteViews(context.getPackageName(), layout);
        boolean since = home.getBoolean("since");
        views.setTextViewText(R.id.name, home.getString("name"));
        views.setTextViewText(R.id.side,
                context.getString(since ? R.string.since : R.string.until));
        views.setTextViewText(R.id.hijri, home.getString("hijri"));
        long base = SystemClock.elapsedRealtime()
                + home.getLong("at") - System.currentTimeMillis();
        views.setChronometer(R.id.counter, base, null, true);
        views.setChronometerCountDown(R.id.counter, !since);
        views.setOnClickPendingIntent(android.R.id.background, PendingIntent.getActivity(
                context, 0, new Intent(context, MainActivity.class),
                PendingIntent.FLAG_IMMUTABLE));
        return views;
    }

    private static RemoteViews table(Context context, JSONObject home) throws JSONException {
        RemoteViews views = top(context, home, R.layout.widget_day);
        JSONArray rows = home.getJSONArray("rows");
        for (int i = 0; i < NAMES.length && i < rows.length(); i++) {
            JSONObject row = rows.getJSONObject(i);
            int colour = context.getColor(
                    row.getBoolean("current") ? R.color.accent : R.color.text);
            views.setTextViewText(NAMES[i], row.getString("name"));
            views.setTextViewText(CLOCKS[i], row.getString("clock"));
            views.setTextColor(NAMES[i], colour);
            views.setTextColor(CLOCKS[i], colour);
        }
        return views;
    }
}
