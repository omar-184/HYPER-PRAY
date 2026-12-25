package app.hyperpray;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

/** The phone restarted, its clock or a permission changed, or the app was updated. */
public final class SystemReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        Log.i(Core.TAG, "setting alarms again: " + intent.getAction());
        Alarms.refresh(context);
    }
}
