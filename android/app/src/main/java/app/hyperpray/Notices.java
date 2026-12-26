package app.hyperpray;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import org.json.JSONObject;

/** Notifications. They make no sound of their own: {@link AdhanService} does. */
final class Notices {
    private static final String CHANNEL = "prayers";

    private Notices() {}

    static Notification.Builder build(Context context, JSONObject event) {
        NotificationChannel channel = new NotificationChannel(CHANNEL,
                context.getString(R.string.channel), NotificationManager.IMPORTANCE_HIGH);
        channel.setSound(null, null);
        channel.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
        context.getSystemService(NotificationManager.class).createNotificationChannel(channel);
        return new Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.notice)
                .setContentTitle(event.optString("title"))
                .setContentText(event.optString("text"))
                .setWhen(event.optLong("at"))
                .setShowWhen(true)
                .setCategory(Notification.CATEGORY_ALARM)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setAutoCancel(true)
                .setOnlyAlertOnce(true)
                .setContentIntent(PendingIntent.getActivity(context, 0,
                        new Intent(context, MainActivity.class), PendingIntent.FLAG_IMMUTABLE));
    }

    /** One notice for prayers and one for reminders: a new one replaces the last. */
    static int id(JSONObject event) {
        return event.optString("kind").equals("prayer") ? 1 : 2;
    }

    static void show(Context context, JSONObject event) {
        context.getSystemService(NotificationManager.class)
                .notify(id(event), build(context, event).build());
    }
}
