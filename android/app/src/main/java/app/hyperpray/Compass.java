package app.hyperpray;

import android.app.Activity;
import android.hardware.GeomagneticField;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.view.Surface;

/** Which way the phone points, from true north. */
final class Compass implements SensorEventListener {
    /** Told the direction in degrees, and whether the sensor trusts itself. */
    interface Listener {
        void turned(float degrees, boolean sure);
    }

    private final SensorManager sensors;
    private final Activity activity;
    private final Listener listener;
    private final float declination;
    private final float[] turn = new float[9];
    private final float[] held = new float[9];
    private final float[] angles = new float[3];
    private boolean sure = true;

    Compass(Activity activity, double lat, double lng, Listener listener) {
        this.activity = activity;
        this.listener = listener;
        sensors = activity.getSystemService(SensorManager.class);
        // The needle points to magnetic north; the qibla is from true north.
        declination = new GeomagneticField(
                (float) lat, (float) lng, 0, System.currentTimeMillis()).getDeclination();
    }

    /** False when the phone has no compass. */
    boolean start() {
        Sensor sensor = sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR);
        // Without a magnetometer the rotation sensor has no north.
        return sensor != null
                && sensors.getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD) != null
                && sensors.registerListener(this, sensor, SensorManager.SENSOR_DELAY_UI);
    }

    void stop() {
        sensors.unregisterListener(this);
    }

    // The display's replacement needs Android 11; the app starts at 10.
    @SuppressWarnings("deprecation")
    @Override
    public void onSensorChanged(SensorEvent event) {
        SensorManager.getRotationMatrixFromVector(turn, event.values);
        int x = SensorManager.AXIS_X;
        int y = SensorManager.AXIS_Y;
        switch (activity.getWindowManager().getDefaultDisplay().getRotation()) {
            case Surface.ROTATION_90 -> {
                x = SensorManager.AXIS_Y;
                y = SensorManager.AXIS_MINUS_X;
            }
            case Surface.ROTATION_180 -> {
                x = SensorManager.AXIS_MINUS_X;
                y = SensorManager.AXIS_MINUS_Y;
            }
            case Surface.ROTATION_270 -> {
                x = SensorManager.AXIS_MINUS_Y;
                y = SensorManager.AXIS_X;
            }
            default -> { }
        }
        SensorManager.remapCoordinateSystem(turn, x, y, held);
        SensorManager.getOrientation(held, angles);
        double degrees = Math.toDegrees(angles[0]) + declination;
        listener.turned((float) ((degrees % 360 + 360) % 360), sure);
    }

    @Override
    public void onAccuracyChanged(Sensor sensor, int accuracy) {
        sure = accuracy >= SensorManager.SENSOR_STATUS_ACCURACY_MEDIUM;
    }
}
