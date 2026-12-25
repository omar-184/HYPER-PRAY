package app.hyperpray;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.util.Log;
import android.view.View;
import android.view.WindowInsets;
import android.widget.CheckBox;
import android.widget.LinearLayout;
import android.widget.RemoteViews;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * A plain screen for trying the alarms, silence and compass on a phone. The
 * app's real screens, in the adhkar app's look, take its place.
 */
public final class MainActivity extends Activity {
    private Compass compass;
    private float qibla;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        setContentView(R.layout.trial);
        View root = findViewById(R.id.root);
        root.setOnApplyWindowInsetsListener((view, insets) -> {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                android.graphics.Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            }
            return insets;
        });
        findViewById(R.id.city).setOnClickListener(view -> chooseCity());
        findViewById(R.id.test).setOnClickListener(view -> test());
        findViewById(R.id.quiet).setOnClickListener(view -> quiet());
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        Alarms.refresh(this);
        show();
    }

    @Override
    protected void onPause() {
        if (compass != null) {
            compass.stop();
        }
        super.onPause();
    }

    private void show() {
        try {
            JSONObject home = Core.home(this);
            JSONArray rows = home.getJSONArray("rows");
            StringBuilder day = new StringBuilder();
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.getJSONObject(i);
                day.append(row.getString("name")).append("  ")
                        .append(row.getString("clock")).append('\n');
            }
            text(R.id.city, home.getString("city"));
            text(R.id.hijri, home.getString("hijri"));
            text(R.id.day, day.toString().trim());
            ((CheckBox) findViewById(R.id.quiet))
                    .setChecked(Core.settings(this).getBoolean("quiet_on"));
            LinearLayout widgets = findViewById(R.id.widgets);
            widgets.removeAllViews();
            for (RemoteViews widget : Widgets.preview(this, home)) {
                widgets.addView(widget.apply(this, widgets));
            }
            qibla = (float) home.getDouble("qibla");
            compass = new Compass(this, home.getDouble("lat"), home.getDouble("lng"), this::turned);
            if (!compass.start()) {
                text(R.id.compass, getString(R.string.no_compass, Math.round(qibla)));
            }
        } catch (JSONException e) {
            Log.e(Core.TAG, "the screen: " + e.getMessage());
        }
    }

    private void text(int id, String text) {
        ((TextView) findViewById(id)).setText(text);
    }

    private void turned(float degrees, boolean sure) {
        findViewById(R.id.needle).setRotation(qibla - degrees);
        text(R.id.compass, getString(
                sure ? R.string.qibla : R.string.calibrate, Math.round(qibla)));
    }

    private void test() {
        try {
            AdhanService.start(this, new JSONObject()
                    .put("kind", "prayer").put("call", "adhan")
                    .put("at", System.currentTimeMillis())
                    .put("title", getString(R.string.test)).put("text", ""));
        } catch (JSONException e) {
            Log.e(Core.TAG, "the test: " + e.getMessage());
        }
    }

    private void chooseCity() {
        try {
            JSONArray cities = Core.cities(this);
            String[] names = new String[cities.length()];
            for (int i = 0; i < names.length; i++) {
                names[i] = cities.getJSONObject(i).getString("name");
            }
            new AlertDialog.Builder(this).setItems(names, (dialog, which) -> {
                try {
                    Core.save(this, Core.settings(this)
                            .put("city", cities.getJSONObject(which).getString("id")));
                } catch (JSONException e) {
                    Log.e(Core.TAG, "saving: " + e.getMessage());
                }
                recreate();
            }).show();
        } catch (JSONException e) {
            Log.e(Core.TAG, "the cities: " + e.getMessage());
        }
    }

    private void quiet() {
        CheckBox box = findViewById(R.id.quiet);
        if (box.isChecked() && !Quiet.allowed(this)) {
            startActivity(new Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS));
        }
        try {
            Core.save(this, Core.settings(this).put("quiet_on", box.isChecked()));
        } catch (JSONException e) {
            Log.e(Core.TAG, "saving: " + e.getMessage());
            show();
        }
    }
}
