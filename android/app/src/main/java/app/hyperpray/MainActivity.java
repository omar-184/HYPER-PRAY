package app.hyperpray;

import android.Manifest;
import android.app.AlarmManager;
import android.app.NativeActivity;
import android.app.NotificationManager;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.util.Log;
import android.view.View;
import android.view.WindowInsetsController;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The window. Rust draws everything in it; this class only does what Android
 * lets Java alone do. Rust calls these methods from its own thread.
 */
public final class MainActivity extends NativeActivity {
    private static final int NOTICES = 1;
    private static final int ADHAN = 2;

    /** The person has the app before them. */
    static volatile boolean front;

    private Compass compass;
    /** They went to allow updates, and this goes on when they are back. */
    private boolean updating;
    private WifiManager.MulticastLock calls;

    static {
        // Java's side of the library; NativeActivity opens only its own.
        System.loadLibrary("hyperpray");
    }

    private native void onAdhan(String name);

    private native void onTurn(float degrees, boolean sure);

    private native void onFront(boolean front);

    private native void onUpdate(int how);

    @Override
    protected void onResume() {
        super.onResume();
        Alarms.refresh(this);
        // Some phones drop other devices' calls on the network without this.
        WifiManager wifi = getApplicationContext().getSystemService(WifiManager.class);
        if (wifi != null) {
            calls = wifi.createMulticastLock("hyperpray");
            calls.acquire();
        }
        front = true;
        onFront(true);
        if (updating && getPackageManager().canRequestPackageInstalls()) {
            update();
        }
        updating = false;
    }

    @Override
    protected void onPause() {
        front = false;
        onFront(false);
        if (calls != null) {
            calls.release();
            calls = null;
        }
        super.onPause();
    }

    String folder() {
        return Core.early(this).getFilesDir().getPath();
    }

    /** The settings changed. */
    void changed() {
        Alarms.refresh(getApplicationContext());
    }

    /** Vibrates: on, off, on, in milliseconds. */
    void buzz(String pattern) {
        Vibrator vibrator = getSystemService(Vibrator.class);
        if (vibrator == null || !vibrator.hasVibrator()) {
            return;
        }
        String[] parts = pattern.split(",");
        long[] times = new long[parts.length + 1];
        for (int i = 0; i < parts.length; i++) {
            times[i + 1] = Long.parseLong(parts[i]);
        }
        vibrator.vibrate(VibrationEffect.createWaveform(times, -1));
    }

    private boolean noticesAllowed() {
        return getSystemService(NotificationManager.class).areNotificationsEnabled();
    }

    private boolean alarmsAllowed() {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.S
                || getSystemService(AlarmManager.class).canScheduleExactAlarms();
    }

    private boolean quietAllowed() {
        try {
            return !Core.settings(this).getBoolean("quiet_on") || Quiet.allowed(this);
        } catch (JSONException e) {
            return true;
        }
    }

    /** What the person still has to allow; empty when nothing. */
    String missing() {
        if (!noticesAllowed()) {
            return "notices";
        }
        if (!alarmsAllowed()) {
            return "alarms";
        }
        return quietAllowed() ? "" : "quiet";
    }

    /** Asks for the first thing that is missing. */
    void allow() {
        runOnUiThread(() -> {
            if (!noticesAllowed()) {
                askForNotices();
            } else if (!alarmsAllowed() && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                open(new Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
                        Uri.fromParts("package", getPackageName(), null)));
            } else if (!quietAllowed()) {
                open(new Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS));
            }
        });
    }

    private void askForNotices() {
        SharedPreferences kept = Core.early(this).getSharedPreferences("asked", MODE_PRIVATE);
        boolean canAsk = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED
                // After two refusals Android shows no question any more.
                && (!kept.getBoolean("notices", false)
                        || shouldShowRequestPermissionRationale(
                                Manifest.permission.POST_NOTIFICATIONS));
        if (canAsk) {
            kept.edit().putBoolean("notices", true).apply();
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, NOTICES);
        } else {
            open(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
        }
    }

    private void open(Intent intent) {
        try {
            startActivity(intent);
        } catch (ActivityNotFoundException e) {
            Log.w(Core.TAG, "no such settings page: " + e.getMessage());
        }
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] names, int[] answers) {
        onFront(true);
    }

    void announce(String title) {
        try {
            AdhanService.start(this, new JSONObject()
                    .put("kind", "prayer").put("call", "adhan")
                    .put("at", System.currentTimeMillis())
                    .put("title", title).put("text", ""));
        } catch (JSONException e) {
            Log.e(Core.TAG, "the test: " + e.getMessage());
        }
    }

    void chooseAdhan() {
        runOnUiThread(() -> {
            try {
                startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE).setType("audio/*"), ADHAN);
            } catch (ActivityNotFoundException e) {
                Log.w(Core.TAG, "no file picker: " + e.getMessage());
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == ADHAN && result == RESULT_OK && data != null && data.getData() != null) {
            Uri sound = data.getData();
            new Thread(() -> keep(sound)).start();
        }
    }

    /**
     * Copies the recording: the original could be deleted, and cannot be
     * read before the phone is first unlocked.
     */
    private void keep(Uri sound) {
        File folder = Core.early(this).getFilesDir();
        File part = new File(folder, "adhan.part");
        try (InputStream in = getContentResolver().openInputStream(sound)) {
            Files.copy(in, part.toPath(), StandardCopyOption.REPLACE_EXISTING);
            Files.move(part.toPath(), new File(folder, AdhanService.OWN).toPath(),
                    StandardCopyOption.REPLACE_EXISTING);
            onAdhan(title(sound));
        } catch (IOException | RuntimeException e) {
            Log.w(Core.TAG, "the recording was not copied: " + e.getMessage());
            part.delete();
        }
    }

    private String title(Uri sound) {
        try (Cursor found = getContentResolver().query(
                sound, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (found != null && found.moveToFirst() && found.getString(0) != null) {
                return found.getString(0).replaceFirst("\\.[^.]*$", "");
            }
        }
        return "تسجيلي";
    }

    /** Starts the compass, or stops it. False when the phone has none. */
    boolean compass(boolean on, double lat, double lng) {
        if (compass != null) {
            compass.stop();
            compass = null;
        }
        if (on) {
            compass = new Compass(this, lat, lng, this::onTurn);
            return compass.start();
        }
        return false;
    }

    /** Dark signs at the top and bottom for a light screen. */
    // The replacement needs Android 11; the app starts at 10.
    @SuppressWarnings("deprecation")
    void bars(boolean dark) {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                WindowInsetsController bars = getWindow().getInsetsController();
                if (bars != null) {
                    int all = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                    bars.setSystemBarsAppearance(dark ? all : 0, all);
                }
            } else {
                int light = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                        | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                View window = getWindow().getDecorView();
                int now = window.getSystemUiVisibility();
                window.setSystemUiVisibility(dark ? now | light : now & ~light);
            }
        });
    }

    /** Looks for a new version, after the person allowed installing it. */
    void update() {
        if (!getPackageManager().canRequestPackageInstalls()) {
            updating = true;
            onUpdate(Update.ASK);
            runOnUiThread(() -> open(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.fromParts("package", getPackageName(), null))));
            return;
        }
        new Thread(() -> onUpdate(
                Update.run(getApplicationContext(), true, this::onUpdate))).start();
    }

    void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }
}
