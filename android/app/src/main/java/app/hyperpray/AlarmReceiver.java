package app.hyperpray;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** An alarm rang: {@link Alarms} announces what is due and sets the next ones. */
public final class AlarmReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        Alarms.refresh(context);
    }
}
