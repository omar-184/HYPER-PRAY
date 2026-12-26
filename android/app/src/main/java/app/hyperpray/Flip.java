package app.hyperpray;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.util.Log;

/**
 * Notices when the phone is turned face down. One that already lay so when
 * the sound began has to be picked up first: it was not turned to stop it.
 */
final class Flip implements SensorEventListener {
    /** Gravity on the axis through the screen: 9.8 face up, -9.8 face down. */
    private static final float DOWN = -7.5f;
    private static final float UP = -3f;
    /** It must lie so this long: a phone that swings in a hand does not. */
    private static final long STILL = 400_000_000L;

    private final SensorManager sensors;
    private final Runnable turned;
    private boolean wasUp;
    private long since;

    private Flip(SensorManager sensors, Runnable turned) {
        this.sensors = sensors;
        this.turned = turned;
    }

    /** Starts to watch; null on a phone that cannot tell. */
    static Flip watch(Context context, Runnable turned) {
        SensorManager sensors = context.getSystemService(SensorManager.class);
        Sensor sensor = sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        if (sensor == null) {
            return null;
        }
        Flip flip = new Flip(sensors, turned);
        return sensors.registerListener(flip, sensor, SensorManager.SENSOR_DELAY_UI)
                ? flip
                : null;
    }

    void stop() {
        sensors.unregisterListener(this);
    }

    @Override
    public void onSensorChanged(SensorEvent event) {
        float z = event.values[2];
        if (z > UP) {
            wasUp = true;
        }
        if (!wasUp || z > DOWN) {
            since = 0;
        } else if (since == 0) {
            since = event.timestamp;
        } else if (event.timestamp - since >= STILL) {
            Log.i(Core.TAG, "turned face down");
            stop();
            turned.run();
        }
    }

    @Override
    public void onAccuracyChanged(Sensor sensor, int accuracy) {}
}
