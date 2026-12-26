package app.hyperpray;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Asks GitHub once a day for a newer version, fetches it over Wi-Fi and
 * installs it when no prayer is near. Android itself only takes a file with
 * this app's own signature.
 */
public final class Update extends JobService {
    /** How looking went; the numbers are Rust's. */
    static final int NEWEST = 0;
    static final int OFFLINE = 1;
    static final int FETCHING = 2;
    static final int WAITING = 3;
    static final int ASK = 4;
    static final int FAILED = 5;

    interface Told {
        void tell(int how);
    }

    private static final int DAILY = 1;
    private static final int LATER = 2;
    private static final int ID = 4;
    private static final String CHANNEL = "update";
    private static final String LATEST =
            "https://api.github.com/repos/omar-184/HYPER-PRAY/releases/latest";
    private static final String END = Build.SUPPORTED_ABIS[0].equals("x86_64")
            ? "-android-x64.apk"
            : "-android-arm64.apk";
    private static final long DAY = 24 * 60 * 60_000L;

    /** One at a time, whether the person asked or the day came. */
    private static final Object ONE = new Object();

    private Thread work;

    /** Sets the daily look, or ends it, as the settings say. */
    static void schedule(Context context) {
        JobScheduler jobs = context.getSystemService(JobScheduler.class);
        if (!wanted(context)) {
            jobs.cancel(DAILY);
            jobs.cancel(LATER);
        } else if (jobs.getPendingJob(DAILY) == null) {
            jobs.schedule(new JobInfo.Builder(DAILY, new ComponentName(context, Update.class))
                    .setPeriodic(DAY)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED)
                    .setPersisted(true)
                    .build());
        }
    }

    private static boolean wanted(Context context) {
        try {
            return Core.settings(context).getBoolean("update");
        } catch (JSONException e) {
            return false;
        }
    }

    @Override
    public boolean onStartJob(JobParameters job) {
        Context context = getApplicationContext();
        work = new Thread(() -> {
            int how = wanted(context) ? run(context, false, told -> {}) : NEWEST;
            Log.i(Core.TAG, "looked for an update: " + how);
            jobFinished(job, false);
        });
        work.start();
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters job) {
        if (work != null) {
            work.interrupt();
        }
        return true;
    }

    /** Looks, fetches and installs. Not on the main thread. */
    static int run(Context context, boolean asked, Told told) {
        synchronized (ONE) {
            File part = new File(context.getCacheDir(), "update.apk");
            try {
                JSONObject file = Core.release(context, read(LATEST), END);
                if (file == null) {
                    Files.deleteIfExists(part.toPath());
                    return NEWEST;
                }
                Log.i(Core.TAG, "a new version: " + file.getString("version"));
                if (!context.getPackageManager().canRequestPackageInstalls()) {
                    tell(context, new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                            Uri.fromParts("package", context.getPackageName(), null)));
                    return ASK;
                }
                told.tell(FETCHING);
                String sum = file.getString("sha256");
                if (!part.exists() || !sum.equals(sum(part))) {
                    fetch(file.getString("url"), part, file.getLong("size"));
                    if (!sum.equals(sum(part))) {
                        Files.deleteIfExists(part.toPath());
                        Log.w(Core.TAG, "the update arrived damaged");
                        return FAILED;
                    }
                }
                // Installing ends the app for a moment. When the person asks
                // for it they see that; otherwise not under their hands.
                if (!Core.calm(context) || (!asked && MainActivity.front)) {
                    later(context);
                    return WAITING;
                }
                install(context, part);
                return FETCHING;
            } catch (IOException e) {
                Log.w(Core.TAG, "no update: " + e.getMessage());
                return OFFLINE;
            } catch (JSONException | RuntimeException | NoSuchAlgorithmException e) {
                Log.w(Core.TAG, "the update failed: " + e.getMessage());
                return FAILED;
            }
        }
    }

    private static void later(Context context) {
        context.getSystemService(JobScheduler.class).schedule(
                new JobInfo.Builder(LATER, new ComponentName(context, Update.class))
                        .setMinimumLatency(30 * 60_000)
                        .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                        .setPersisted(true)
                        .build());
    }

    private static HttpURLConnection open(String url) throws IOException {
        HttpURLConnection web = (HttpURLConnection) new URL(url).openConnection();
        web.setConnectTimeout(20_000);
        web.setReadTimeout(30_000);
        // Nothing about the person or the phone.
        web.setRequestProperty("User-Agent", "HYPER-PRAY");
        if (web.getResponseCode() != HttpURLConnection.HTTP_OK) {
            int code = web.getResponseCode();
            web.disconnect();
            throw new IOException("answer " + code);
        }
        return web;
    }

    private static String read(String url) throws IOException {
        HttpURLConnection web = open(url);
        try (InputStream in = web.getInputStream()) {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            copy(in, all, 2 << 20);
            return new String(all.toByteArray(), StandardCharsets.UTF_8);
        } finally {
            web.disconnect();
        }
    }

    private static void fetch(String url, File to, long size) throws IOException {
        HttpURLConnection web = open(url);
        try (InputStream in = web.getInputStream(); OutputStream out = new FileOutputStream(to)) {
            copy(in, out, size);
        } finally {
            web.disconnect();
        }
    }

    private static void copy(InputStream in, OutputStream out, long most) throws IOException {
        byte[] some = new byte[1 << 16];
        long all = 0;
        for (int n = in.read(some); n > 0; n = in.read(some)) {
            all += n;
            if (all > most || Thread.interrupted()) {
                throw new IOException("stopped after " + all);
            }
            out.write(some, 0, n);
        }
    }

    private static String sum(File file) throws IOException, NoSuchAlgorithmException {
        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        try (InputStream in = Files.newInputStream(file.toPath())) {
            byte[] some = new byte[1 << 16];
            for (int n = in.read(some); n > 0; n = in.read(some)) {
                sha.update(some, 0, n);
            }
        }
        StringBuilder text = new StringBuilder();
        for (byte b : sha.digest()) {
            text.append(Character.forDigit(b >> 4 & 15, 16)).append(Character.forDigit(b & 15, 16));
        }
        return text.toString();
    }

    private static void install(Context context, File file) throws IOException {
        PackageInstaller installer = context.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        // Nothing but this app can be installed this way.
        params.setAppPackageName(context.getPackageName());
        params.setSize(file.length());
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        }
        int id = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (OutputStream out = session.openWrite("app", 0, file.length())) {
                Files.copy(file.toPath(), out);
                session.fsync(out);
            }
            int flags = PendingIntent.FLAG_UPDATE_CURRENT;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                // Android writes its answer into it.
                flags |= PendingIntent.FLAG_MUTABLE;
            }
            session.commit(PendingIntent.getBroadcast(context, id,
                    new Intent(context, Answer.class), flags).getIntentSender());
            Log.i(Core.TAG, "installing the update");
        } catch (IOException | RuntimeException e) {
            installer.abandonSession(id);
            throw e;
        }
    }

    /** A notice that opens what the person has to allow or confirm. */
    private static void tell(Context context, Intent open) {
        NotificationManager notices = context.getSystemService(NotificationManager.class);
        notices.createNotificationChannel(new NotificationChannel(CHANNEL,
                context.getString(R.string.channel_update), NotificationManager.IMPORTANCE_DEFAULT));
        notices.notify(ID, new Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.notice)
                .setContentTitle(context.getString(R.string.update_title))
                .setContentText(context.getString(R.string.update_text))
                .setAutoCancel(true)
                .setContentIntent(PendingIntent.getActivity(context, 1,
                        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE))
                .build());
    }

    /** Android's answer to an installation. */
    public static final class Answer extends BroadcastReceiver {
        @Override
        @SuppressWarnings("deprecation")
        public void onReceive(Context context, Intent intent) {
            int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS,
                    PackageInstaller.STATUS_FAILURE);
            Log.i(Core.TAG, "the update: " + status + " "
                    + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                if (confirm == null) {
                    return;
                }
                if (MainActivity.front) {
                    context.startActivity(confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                } else {
                    tell(context, confirm);
                }
            }
        }
    }
}
